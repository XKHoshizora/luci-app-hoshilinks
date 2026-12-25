# 参与开发

欢迎提交问题和小范围改进。请说明目标硬件、固件大版本、预期行为、实际结果和最小复现步骤。复现材料只用虚构数据。发送前阅读[安全说明](SECURITY.md)。

## 本地环境

- macOS 或 Linux，Python 3.11+，Node.js 20+，Make，Rust 1.89+，rustfmt 和 Clippy。
- 交叉编译需要 `rustup target add aarch64-unknown-linux-musl`。安装 Lua 5.1 或 LuaJIT 后运行控制器测试，可用 `LUA51` 指定解释器路径。
- `make demo` 打开只读演示。预览不会连接设备。请勿在真实系统代理或日常使用的实例上实验。

## 提交前检查

```sh
make check
make check-controls
make check-advanced
make package
```

`make check-advanced` 通过本地 Unix 套接字模拟内核，启动实际的试用回退进程。会等待一次完整的 60 秒超时，并覆盖正常确认、恢复备份、断网、计量保护、暂停、并发操作、写入失败和服务意外重启。它不会接管设备网络。安装包构建会映射编译机路径，避免二进制里的诊断信息带上本机用户目录。

可选的 `make check-ui` 需要开发环境已安装 Playwright 和 Chromium。它从打包模板和 LuCI 读取正式页面及浏览器安全策略，在 13 种宽度下拦截全部网络请求，用模拟数据验证移动布局、输入、备份、确认、手动回退、浏览器断网和计量保护。可用 `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` 指定已有的 Chromium。

检查包括 Rust 单测、静态分析、图表插值、JavaScript 和 Shell 语法、模板渲染、空白配置与打包白名单。要在独立 Mihomo 进程中验证切换和配置重载，先单独取得已核验的**开发机原生**程序，使用其绝对路径运行以下命令。

```sh
HOSHILINKS_TEST_CORE=/absolute/path/to/verified/mihomo make smoke
```

此测试只使用独立临时目录、Unix 套接字和虚构节点。它不启用 TUN、DNS 或代理监听端口，不进行连通性或带宽测试。`make check` 不要求外部内核。缺少 Lua 5.1 时会提示跳过控制器测试，显式执行 `make check-controls` 时缺少解释器会失败。控制器测试使用模拟系统服务，覆盖 VPN 与开机自启四种组合。

分流回归测试读取两份本地 MRS 数据。先从 [MetaCubeX](https://github.com/MetaCubeX/meta-rules-dat/tree/meta/geo) 核对同一提交的 `geosite/cn.mrs` 和 `geoip/cn.mrs`，分别保存为仓库外的 `geosite.mrs` 和 `geoip.mrs`。测试本身无需联网。它会启动独立内核，验证空配置首次添加节点、优先级、切换、旧缓存恢复与缺失文件处理。

```sh
export HOSHILINKS_TEST_CORE=/absolute/path/to/verified/mihomo
export HOSHILINKS_TEST_RULES=/absolute/path/to/verified/fixtures
make smoke-rules
```

## 项目布局

- `src/` 管理程序、导入器、节点和规则数据模型、Mihomo 接口及测试。
- `ui/` 与 `luci/` 浏览器界面和 Lua 控制器。修改源文件后重新打包，避免编辑生成物。
- `service/` 服务生命周期、策略、重载钩子和首次安装预检。
- `tools/` 源码打包、模拟数据及离线演示。
- `tests/` 前端和打包回归测试。

Pull Request 请说明改动原因、可重复的验证方式和设备测试范围。涉及网络策略、数据格式或权限的改动还应包含失败时的恢复方式。维护锁文件，贡献代码需与 GPL-3.0-only 兼容。不要提交构建产物、密钥、真实订阅、连接日志、配置快照或含设备信息的截图。

## English

Please include a minimal reproduction with synthetic data and describe what you tested. Run `make check` and `make package`. Use Lua 5.1 for `make check-controls`. Set `HOSHILINKS_TEST_RULES` to a directory with the two verified local fixtures above for `make smoke-rules`. The optional `make smoke` command uses a verified native Mihomo executable in an isolated directory with no proxy listener, DNS or TUN. Include a rollback plan for networking or storage changes. Never submit personal data or live credentials. Contributions must be compatible with GPL-3.0-only.
