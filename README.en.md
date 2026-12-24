# HoshiLinks

A lightweight LuCI dashboard for Mihomo on the GL-MT3000. Paste a standalone node, manage multiple subscriptions, set routing rules and inspect live traffic. The interface is in Simplified Chinese.

[简体中文](README.md) · [Mobile view](docs/mobile.jpg) · [Installation](docs/INSTALL.md) · [Development](CONTRIBUTING.md) · [GPL-3.0-only](LICENSE)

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

The initial release candidate targets **GL-MT3000 with OpenWrt 21.02, classic Lua LuCI, firewall3 and IPv4/IPv6 iptables**. It is not a drop-in package for firewall4 or nftables. The installer checks compatibility and refuses to overwrite an existing installation. A clean hardware installation of this public candidate has not yet been verified.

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

- **节点** manages standalone nodes and subscriptions in one manual group. Common VLESS, Hysteria2, Trojan, Shadowsocks, VMess and TUIC links are supported. A metered label skips batch testing and asks for confirmation on individual tests and switches. It cannot enforce billing limits.
- **订阅** accepts trusted public HTTPS feeds containing Clash YAML, plain links or Base64 lists. Each source can refresh manually or on a 1, 3, 6, 12, 24 or 48 hour interval. The service checks for due sources approximately every five minutes. The per-feed size limit is 512 KiB. The local store is limited to 3 MiB.
- **分流规则** applies the first matching rule. Choose the selected route, direct access or rejection. Remaining public traffic from the main LAN uses the selected node. Subscription updates do not replace routing rules. No regional ruleset is downloaded.
- **实时连接** shows active connections and counters. Traffic samples arrive every two seconds. The browser draws a rolling 60-second graph about one sample behind real time.

**Stopping the service or a failure can restore direct upstream access.** Only the main LAN is covered. Local destinations, guest traffic and the router's own outbound connections follow their existing routes. See [security notes](SECURITY.md).

## License

Copyright © 2026 XKHoshizora and contributors. [GNU GPL version 3 only](LICENSE). Third-party dependencies and separately installed projects retain their respective licenses. This is an independent project, unaffiliated with GL.iNet, OpenWrt or MetaCubeX.
