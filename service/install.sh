#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# First install only. The default operation is read-only.
set -eu
umask 077
cd "$(dirname "$0")"
fail() { echo "HoshiLinks: $1" >&2; exit 1; }
mode=${1:-check}
case "$mode" in
    check|install) ;;
    *) fail 'Use check or install' ;;
esac
[ "$(id -u)" = 0 ] || fail 'Run as root on the target router'
[ "$(uname -m)" = aarch64 ] || fail 'Requires aarch64'
[ -r /tmp/sysinfo/board_name ] && grep -qi 'mt3000' /tmp/sysinfo/board_name ||
    fail 'Only GL-MT3000 is supported'
[ -f /etc/openwrt_release ] && grep -q '21\.02' /etc/openwrt_release ||
    fail 'This bundle targets OpenWrt 21.02 with firewall3'
for tool in lua uci sha256sum ip flock iptables ip6tables fw3; do
    command -v "$tool" >/dev/null || fail "Missing $tool"
done
for tool in /usr/bin/timeout /usr/bin/curl /usr/bin/mihomo /sbin/ip; do
    [ -x "$tool" ] || fail "Missing $tool"
done
[ -c /dev/net/tun ] || fail 'TUN is unavailable'
[ "$(uci -q get network.lan.device || true)" = br-lan ] || fail 'Expected br-lan'
[ -z "$(uci changes firewall)" ] || fail 'Resolve pending firewall edits first'
if uci -q get firewall.hoshilinks >/dev/null; then fail 'Firewall section already exists'; fi
dir=/etc/hoshilinks
ctl=/usr/lib/lua/luci/controller/hoshilinks.lua
page=/usr/lib/lua/luci/view/hoshilinks.htm
init=/etc/init.d/hoshilinks
for f in "$dir" "$ctl" "$page" "$init" /sys/class/net/hl-tun /var/run/hoshilinks; do
    if [ -e "$f" ] || [ -L "$f" ]; then fail 'Existing installation or interface detected'; fi
done
[ -d "${ctl%/*}" ] && [ -d "${page%/*}" ] || fail 'Classic Lua LuCI is required'
for af in 4 6; do
    list=$(ip -"$af" rule show) || fail 'Needs IPv4 and IPv6 policy routing'
    if echo "$list" | grep -q '^910:'; then fail 'Priority 910 is already in use'; fi
    [ -z "$(ip -"$af" route list table 19842 2>/dev/null || true)" ] ||
        fail 'Table 19842 is already in use'
done
for tool in iptables ip6tables; do
    "$tool" -w 4 -t filter -S forwarding_lan_rule >/dev/null 2>&1 ||
        fail 'Missing LAN forwarding chain'
    "$tool" -w 4 -t nat -S prerouting_lan_rule >/dev/null 2>&1 ||
        fail 'Missing LAN prerouting chain'
done
sha256sum -sc manifest || fail 'Invalid manifest or incomplete bundle'
for script in run policy fw-include hoshilinks.init; do sh -n "$script"; done
lua -e 'assert(loadfile("hoshilinks.lua")); assert(require("luci.template.parser").parse("hoshilinks.htm")); require("luci.jsonc"); require("nixio.fs")'
[ -x hlctl ] || fail 'Preserve file modes when extracting the bundle'
/usr/bin/mihomo -v 2>/dev/null | grep -qi mihomo || fail 'Mihomo did not report a version'
echo 'Preflight passed. Verify your backup and local recovery access before installation.'
[ "$mode" = install ] || exit 0

# All managed paths were absent before these writes. No traffic changes until the first start.
mkdir -m 700 "$dir"
cleanup() {
    trap - EXIT HUP INT TERM
    uci -q revert firewall.hoshilinks 2>/dev/null || true
    for path in "$page" "$ctl" "$init" "$dir"/run "$dir"/policy "$dir"/fw-include \
        "$dir"/hlctl "$dir"/router.json "$dir"/VERSION "$dir"/LICENSE; do
        if [ -f "$path" ]; then rm "$path"; fi
    done
    rmdir "$dir" 2>/dev/null || true
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
cp run policy fw-include hlctl router.json VERSION LICENSE "$dir/"
chmod 700 "$dir"/run "$dir"/policy "$dir"/fw-include "$dir"/hlctl
chmod 600 "$dir"/router.json
cp hoshilinks.init "$init"
chmod 755 "$init"
cp hoshilinks.lua "$ctl"
cp hoshilinks.htm "$page"
chmod 644 "$ctl" "$page"
uci set firewall.hoshilinks=include
uci set firewall.hoshilinks.path="$dir/fw-include"
uci set firewall.hoshilinks.reload='1'
uci commit firewall
trap - EXIT HUP INT TERM
# LuCI will rebuild its generated menu index on the next page load.
if [ -f /tmp/luci-indexcache ]; then rm /tmp/luci-indexcache; fi
echo 'Installed and stopped. Open LuCI > Network > HoshiLinks to add your own nodes.'
