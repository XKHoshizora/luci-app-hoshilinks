# HoshiLinks

A lightweight LuCI dashboard for Mihomo on the GL-MT3000. Paste a standalone node, manage multiple subscriptions, set routing rules and inspect live traffic. The interface is in Simplified Chinese.

[简体中文](README.md) · [Mobile view](docs/mobile.jpg) · [Routing view](docs/rules.jpg) · [Advanced settings](docs/advanced.png) · [Installation](docs/INSTALL.md) · [Development](CONTRIBUTING.md) · [GPL-3.0-only](LICENSE)

![HoshiLinks desktop dashboard with simulated data](docs/desktop.jpg)

## Try it without a router

Use Python 3.11 or later on a local machine. The read-only preview uses synthetic data and needs no proxy core, administrator access or credentials.

```sh
git clone https://github.com/XKHoshizora/luci-app-hoshilinks.git
cd luci-app-hoshilinks
python3 tools/preview.py
```

Open [the preview](http://localhost:8765/). Pass `--empty` to explore first use. Do not enter real credentials. Press Ctrl+C to quit.

## Supported target

The current release candidate targets **GL-MT3000 with OpenWrt 21.02, classic Lua LuCI, firewall3 and IPv4/IPv6 iptables**. It is not a drop-in package for firewall4 or nftables. The installer checks compatibility and refuses to overwrite an existing installation. A clean hardware installation of this public candidate has not yet been verified.

The Rust helper runs on demand. Mihomo runs separately and exposes a local Unix socket. No network controller port or third-party subscription conversion service is required. The source archive contains no user nodes, credentials or Mihomo binary.

## Build

Use macOS or Linux with Rust 1.89+, Make, Python 3.11+ and Node.js 20+.

```sh
rustup target add aarch64-unknown-linux-musl
rustup component add rustfmt clippy
make package
```

The archive and checksum appear under `dist/`. Verify a separate [Mihomo release](https://github.com/MetaCubeX/mihomo/releases) and follow the [installation and recovery guide](docs/INSTALL.md#english-installation-checklist). Use trusted local management access and keep a backup. Installation leaves the service stopped.

## Controls

**开机自启** controls the next router boot. **启用 VPN** and **暂停 VPN** control the current session. For example, pausing with automatic startup enabled restores direct access until you start the service or reboot the router. A new installation starts with both settings off.

- **节点** manages standalone nodes and subscriptions in one manual group. Common VLESS, Hysteria2, Trojan, Shadowsocks, VMess and TUIC links are supported. A metered label skips batch testing and asks for confirmation on individual tests and switches. It cannot enforce billing limits.
- **订阅** accepts trusted public HTTPS feeds containing Clash YAML, plain links or Base64 lists. Each source can refresh manually or on a 1, 3, 6, 12, 24 or 48 hour interval. The service checks for due sources approximately every five minutes. The per-feed size limit is 512 KiB. The local store is limited to 3 MiB.
- **分流规则** evaluates enabled custom rules in order, then sends matching mainland China domains and address ranges directly. Other public traffic uses your selected node. Direct destinations see your upstream address. Switch off **国内直连** to keep only your custom rules and manual selection.
- **每日自动更新** checks [MetaCubeX regional data](https://github.com/MetaCubeX/meta-rules-dat) every 24 hours while running. **立即更新** checks immediately. Disabling automatic updates retains the last valid rules. A failed check keeps the cache and retries after about an hour. With no valid cache, unmatched traffic uses the selected node. Subscription updates only change nodes.
- The router uses visible HTTP, TLS and QUIC hostnames locally to match common web connections when DNS data is missing. It keeps the original destination. The rule source receives direct HTTPS requests from the router. See [security notes](SECURITY.md).
- **实时连接** shows active connections and counters. Traffic samples arrive every two seconds. Download and upload rates follow the tips of the 60-second graph, about one sample behind real time. Connection counts always use the latest sample. With reduced motion enabled, rates also show the latest sample directly.

### Advanced settings

Open **网络 → HoshiLinks → 高级设置** on the main LAN. **测试当前连接** tests the saved configuration without applying edits. Set the TUN MTU (1280–1500 bytes), choose a stack (gVisor, Mixed, System or Mips), or configure one to four public resolvers. The MTU suggestion uses interface values, with a fallback of 1400 when neither can be read. End-to-end path limits may differ. Use standard DoH (`https://host/dns-query`) or DoT (`tls://host`) for encrypted DNS. Bare public IP addresses use plaintext DNS. Local and proxy-server resolver policies stay intact.

**应用并检测 → 开始试用** temporarily reloads the configuration. Connections may briefly reconnect. The router checks the tunnel, routes, DNS and selected node. Both the node and the browser send small HTTPS probes to Google. A browser filter or a separate proxy may affect this check. Testing and trials require a running VPN with an unmetered selection.

Check your usual sites, then press **保留设置** within **60 seconds from the start of the trial**. Use **立即回退** to cancel. The router reverts failed or unconfirmed trials even when the browser closes. **载入备份** loads the last three-field restore point into the editor for another guarded trial. Keep a separate encrypted device backup.

**Stopping the service or a failure can restore direct upstream access.** Only the main LAN is covered. Local destinations, guest traffic and the router's own outbound connections follow their existing routes. See [security notes](SECURITY.md).

## License

Copyright © 2026 XKHoshizora and contributors. [GNU GPL version 3 only](LICENSE). Third-party dependencies and separately installed projects retain their respective licenses. This is an independent project, unaffiliated with GL.iNet, OpenWrt or MetaCubeX.
