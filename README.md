# HoshiLinks

**在 LuCI 里管理 Mihomo，粘贴一条节点链接就可以开始。** 面向 GL-MT3000 的轻量管理页，独立节点与多个订阅可以一起使用。无需另外开放控制端口。

[English](README.en.md) · [安装和回退](docs/INSTALL.md) · [本地演示](#本地演示) · [开发与测试](CONTRIBUTING.md) · [GPL-3.0-only](LICENSE)

![HoshiLinks 桌面版。示例展示手动选择的节点、实时上下行和带有计量标记的备用线路](docs/desktop.jpg)

[手机布局](docs/mobile.jpg) · [分流规则页](docs/rules.jpg) · 截图来自只读演示。所有节点、连接、延迟与流量均为模拟数据。

> [!IMPORTANT]
> 当前公开候选版面向 **GL-MT3000、OpenWrt 21.02、传统 Lua LuCI、firewall3 和双栈 iptables**。安装包为源码构建的 tar 归档。请先核对兼容性和备份。尚未在空白设备上完成公开版的整机安装验证。

## 本地演示

在装有 Python 3.11 或更高版本的开发机运行以下命令。无需路由器、Rust、Mihomo 或订阅。

```sh
git clone https://github.com/XKHoshizora/luci-app-hoshilinks.git
cd luci-app-hoshilinks
python3 tools/preview.py
```

打开 [本地演示](http://localhost:8765/)。试试筛选「独立节点」、查看分流顺序，或切换到手机宽度。加上 `--empty` 可以查看首次安装的空白状态。演示不连接路由器，不保存修改，请勿输入真实凭据。按 Ctrl+C 退出。

## 日常使用

| 想做什么 | 操作 |
| --- | --- |
| 临时暂停或恢复 VPN | 「节点 → 暂停 VPN → 暂停并直连」，恢复时点「启用 VPN」。这两个操作都保留开机设置。 |
| 设置开机行为 | 点击节点页顶部的「开机自启」。开启后下次路由器重启会启动服务，关闭后需手动启用。切换时当前连接保持原状。 |
| 使用自己的节点 | 在「节点 → 添加节点」中粘贴链接，每行一条，或手动填写。独立节点不随订阅刷新而改变。 |
| 管理订阅 | 直接添加可信的公网 HTTPS 地址，支持 Clash YAML、逐行链接和 Base64。每个来源可独立更新。 |
| 切换与测试 | 手动切换，支持逐条和批量测延迟。通过「…」把按流量计费的线路标为「计量」，跳过批量测试。 |
| 设置分流 | 支持域名、后缀、关键词、IPv4 和 IPv6 地址段、目标端口、TCP 和 UDP。按顺序使用第一条匹配规则。 |
| 查看网络状态 | 节点页显示最近一分钟的上下行速率。实时连接页可按域名、规则或线路筛选。 |

**节点导入。** 支持常见 VLESS、Hysteria2、Trojan、Shadowsocks、VMess 和 TUIC 链接。手动表单提供 REALITY Vision、XHTTP TLS、Hysteria2、Trojan 和 SS。协议扩展参数并非全部支持，导入前请核对参数。一次订阅最多 512 KiB，本地库最多 3 MiB。列表每页 40 条。

### 默认分流

主网新连接先按顺序匹配**已启用的自定义规则**。其后，命中中国大陆域名或地址段的流量直连，其余公网流量走手选节点。局域网保持直连，访客网络和路由器自身流量沿用原有策略。直连网站会看到本地网络出口。

![分流规则页，显示自定义规则、国内直连开关和下次检查时间](docs/rules.jpg)

- 在「分流规则」中关闭「国内直连」，即可只使用自定义规则和手选节点。单独关闭「每日自动更新」会保留当前规则。
- 默认使用 [MetaCubeX 的中国大陆域名和地址库](https://github.com/MetaCubeX/meta-rules-dat)。VPN 运行期间约每 24 小时检查一次，失败后约一小时重试。也可点「立即更新」。更新订阅不会覆盖分流规则。
- 更新失败保留已验证的缓存。首次下载成功前，未命中自定义规则的公网连接走手选节点。修改规则后，已有连接可能需要重连。详见[匹配和缓存机制](docs/ARCHITECTURE.md#分流与缓存)。

### 订阅与流量图

可手动更新订阅，或每 1、3、6、12、24、48 小时更新。服务启动期间约每五分钟检查一次到期来源。页面每两秒取一次流量数据。下载和上传数字随曲线末端平滑变化，约落后一个采样周期。连接数显示最新实测值。切到后台时停止动画。开启系统的「减少动态效果」后，速率直接显示最新样本。

## 从源码构建

在 macOS 或 Linux 开发机准备 Rust 1.89+、rustfmt、Clippy、Python 3.11+、Node.js 20+ 和 Make。可另装 Lua 5.1 运行控制器测试。

```sh
rustup target add aarch64-unknown-linux-musl
rustup component add rustfmt clippy
make package
```

`dist/` 下会生成安装包和 SHA-256 校验文件。**Mihomo 需从[上游项目](https://github.com/MetaCubeX/mihomo)单独取得并验证**。安装包没有内置订阅、账号或节点。先看[设备检查、安装与回退](docs/INSTALL.md)，确认兼容后再动手。安装后默认停止，首次启用前需添加自己的节点或订阅。

## 工作方式

- LuCI 负责现有管理员登录和请求防伪。HTML、CSS 和 JavaScript 在本地加载。
- Rust 程序 `hlctl` 按需执行，通过本机 Unix 套接字访问 Mihomo。流量转发由独立的 Mihomo 进程承担。
- 额外订阅由路由器直接下载，解析过程不涉及第三方转换服务。编辑使用版本号检查和原子写入，重载失败会尝试恢复旧配置。
- 管理界面仅适合可信局域网。**暂停或异常退出时主网可能恢复直连**。计量标记只提供操作提示，没有账单上限或自动断流功能。

[安全注意事项](SECURITY.md) · [架构与数据边界](docs/ARCHITECTURE.md) · [贡献指南](CONTRIBUTING.md) · [版本说明](CHANGELOG.md)

## 许可证

Copyright © 2026 XKHoshizora and contributors. 本项目按 [GNU GPL 第 3 版](LICENSE)（`GPL-3.0-only`）发布。各外部项目和依赖保留自身的许可证。本项目由社区独立维护，与 GL.iNet、OpenWrt 和 MetaCubeX 无官方隶属关系。
