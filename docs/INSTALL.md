# 安装与回退

[English installation checklist](#english-installation-checklist) · [返回项目首页](../README.md)

这是面向单一设备的候选版。请先在本地运行 `make demo`，确认功能适合自己的环境。安装会写入 LuCI 页面、一个系统服务和一个防火墙重载钩子。**VPN 服务运行时才会改变主网络的转发与 DNS 策略。**

## 目标设备

| 项目 | 条件 |
| --- | --- |
| 硬件 | GL.iNet GL-MT3000，AArch64，具备 TUN |
| 固件 | OpenWrt 21.02 系列，经典 Lua LuCI，含 luci.jsonc、nixio 和模板解析器 |
| 网络 | br-lan，双栈策略路由，firewall3，iptables 与 ip6tables 的 LAN 转发和 NAT 链 |
| 命令 | ip、flock、timeout、curl、sha256sum、lua、uci、fw3，以及可用的 CA 证书 |
| 核心 | 单独安装并校验的 Mihomo，须支持 MRS 与 `convert-ruleset`，位于 `/usr/bin/mihomo`，开发验证使用 v1.19.36 |
| 空闲资源 | 优先级 910、表 19842、hl-tun 设备和本应用的安装路径均未占用 |

先连接可信主网，准备本地有线恢复路径。备份现有 LuCI 系统配置、所有自定义文件和原有网络策略。确认有足够的可写存储和临时空间。不要在远程唯一管理通道上首次试用。其他接管 TUN、DNS 或防火墙的工具可能冲突。使用 firewall4、nftables 或其他机型时不要跳过预检。

## 在开发机上构建

检查项目来源，阅读安装脚本和将要启用的策略。工具链要求见[首页](../README.md#从源码构建)。

```sh
rustup target add aarch64-unknown-linux-musl
rustup component add rustfmt clippy
make package
cd dist
BUNDLE=luci-app-hoshilinks-2.2.0-rc.1-aarch64-unknown-linux-musl
shasum -a 256 -c "$BUNDLE.tar.gz.sha256"
```

Linux 也可使用 `sha256sum -c`。校验文件可检测传输损坏，仍需自己信任构建来源。构建只选择明确列出的文件，不使用设备上的订阅和配置。输出是 tar 归档，不能用 opkg 安装。

从 [MetaCubeX 官方发布页](https://github.com/MetaCubeX/mihomo/releases/tag/v1.19.36)取得与设备匹配的 Linux ARM64 核心。对照官方 SHA-256 校验下载文件，再解压并校验传输结果。若已有 Mihomo，先确认由谁管理以及是否已启用，避免覆盖或启动第二个会接管流量的实例。

## 在路由器上安装

通过可信通道核对 SSH 主机指纹，使用已授权的管理账号。将安装包和校验文件通过已核验的连接传到设备上新建的仅管理员可读写的临时目录。为 `/usr/bin/mihomo` 单独设置可执行权限。进入刚才的临时目录后依次执行以下命令，任何一项失败都应停止。

```sh
umask 077
BUNDLE=luci-app-hoshilinks-2.2.0-rc.1-aarch64-unknown-linux-musl
sha256sum -c "$BUNDLE.tar.gz.sha256" &&
  tar -xzf "$BUNDLE.tar.gz" &&
  cd "$BUNDLE" &&
  sh install.sh check
```

预检只检查设备与文件，不会启用代理。看见 `Preflight passed` 后，确认工作目录和备份正确，再手动执行 `sh install.sh install`。此安装器只接受空白目标。无需重刷固件，插件不会开启独立网页端口。

1. 重新打开 LuCI，在「网络 → HoshiLinks」查看空白管理页。若菜单未更新，先刷新或重新登录。
2. 点击「添加节点」粘贴自己有权使用的链接，也可以在「订阅」里添加可信的 HTTPS 直链。建议先添加一条非计量线路。
3. 在「节点」点「启用 VPN」，核对手选线路。新安装默认关闭开机自启，如需重启后也启用，请单独打开「开机自启」。没有节点或配置校验失败时不能启用。
4. 在「分流规则」核对默认开启的国内直连和每日自动更新，等首次检查完成。若不需要，启动前即可关闭。通过主网客户端检查国内和海外新连接的实际去向、管理入口、本地资源、双栈公网访问、普通 DNS 和切换结果。确认访客网络不受影响。测试延迟会实际访问外部检测目标。
5. 测试「暂停并直连」，核对上游恢复正常。需要时再启用，保留自己的加密备份，清理临时文件及不再需要的管理授权。

## 已有 2.1 版的管理组件更新

安装器只支持全新目标。已安装 2.1 的管理员如需手动更新，先确认分支、安装路径、数据结构、服务、策略和内核与本版匹配。其他版本或定制版本须先评估差异。保留本地管理通道。

1. 分别备份系统配置和本应用的全部文件，校验加密备份可读。记录运行和自启状态、当前节点、接口参数及分流。核对新包 SHA-256 和包内 `manifest`。在独立目录用副本验证配置，避免连接在线控制套接字。
2. 确认无人修改配置。只成套替换 `/etc/hoshilinks/hlctl`（0700）、`/usr/lib/lua/luci/controller/hoshilinks.lua` 和 `/usr/lib/lua/luci/view/hoshilinks.htm`（均为 0644）。使用安装包内完整页面，逐个在同目录暂存、比对摘要、原子替换。只清理匹配本控制器的 LuCI 模块缓存。保留原 `router.json`、`store.json`、规则文件和服务脚本。
3. 刷新并确认原设置，检查转发、主网与访客网络。服务已运行且为非计量线路时，可在「高级设置」中测试当前连接。失败时先恢复上述三个旧文件并重新验证，勿用空白模板覆盖数据。以后保存过高级设置时，优先使用「载入备份」回退参数。记录管理组件版本与原安装包版本，避免混淆。

## 暂停、恢复和卸载

「暂停 VPN」恢复上游直连，保留开机设置。要在断电重启后继续保持暂停，还需关闭「开机自启」。反过来，运行中关闭自启也会保留当前连接。如果管理页不可用，可从本地管理通道按需操作。第一条命令仅关闭自启，第二条仅停止当前服务。

```sh
/etc/init.d/hoshilinks disable
/etc/init.d/hoshilinks stop
```

检查原出口、DNS 和防火墙。遇到残留先确认表 19842 与优先级 910 仍专属于本应用。只有在确认后才运行 `/etc/hoshilinks/policy down`。不要清空共享路由表或重置整机。

- **保留数据**　备份 `/etc/hoshilinks/`，尤其是 `store.json`、`router.json` 及对应的 `cn-*.mrs` 缓存。文件含凭据，需单独加密。不要从不受信任的备份直接运行二进制或脚本。
- **卸载**　停用并核查后，确认 `firewall.hoshilinks` 的路径指向本项目、没有其他未提交的防火墙改动，再单独移除本项目的 UCI include。按[文件清单](ARCHITECTURE.md)逐项核对和移走本项目的服务、控制器、视图及专用目录。不要删除另行安装的 Mihomo 或用户已有配置。
- **恢复**　核验与设备对应的备份和源代码。在隔离环境验证旧配置后再重新安装，手动还原对应版本的数据。公开候选版没有覆盖式升级功能。

## English installation checklist

1. Use a local wired fallback. Back up the router, including custom configuration. Verify the GL-MT3000 target, Lua LuCI, OpenWrt 21.02, firewall3, IPv4 and IPv6 iptables, br-lan and TUN. Do not bypass the platform checks.
2. Build with `make package`. Independently verify an official Linux ARM64 Mihomo binary and provide it at `/usr/bin/mihomo`. Confirm no other service owns it. The archive does not contain the core.
3. Transfer the archive and its checksum through a trusted connection to a new, owner-only temporary directory on the router. Verify the checksum, extract the archive and run `sh install.sh check` inside its extracted directory. Inspect each result before running `sh install.sh install`.
4. Sign into LuCI and open Network → HoshiLinks. Add your own node or trusted HTTPS feed before enabling. Set automatic startup separately. Confirm the first regional rule download or disable the regional option before starting. Check local access, both address families, DNS, regional and other connections, the selected route and guest isolation.
5. Pause restores direct access. The startup preference stays unchanged. To keep the service off after a reboot, also disable automatic startup. The two service commands above control startup and the current session independently. Protect your local store, verify rollback and remove only the files and firewall include created by this installation. The separately supplied core is not owned by the installer.
