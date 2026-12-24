# 参与开发

欢迎提交问题和小范围改进。请说明目标硬件、固件大版本、预期行为、实际结果和最小复现步骤。复现材料只用虚构数据。发送前阅读[安全说明](SECURITY.md)。

## 本地环境

- macOS 或 Linux，Python 3.11+，Node.js 20+，Make，Rust 1.89+，rustfmt 和 Clippy。
- 交叉编译需要 `rustup target add aarch64-unknown-linux-musl`。如已安装 Lua 5.1 的 luac，测试也会检查控制器语法。
- `make demo` 打开只读演示。预览不会连接设备。请勿在真实系统代理或日常使用的实例上实验。

## 提交前检查

```sh
make check
make package
```

检查包括 Rust 单测、静态分析、图表插值、JavaScript 和 Shell 语法、模板渲染、空白配置与打包白名单。要在独立 Mihomo 进程中验证切换和配置重载，先单独取得已核验的**开发机原生**程序，使用其绝对路径运行以下命令。

```sh
HOSHILINKS_TEST_CORE=/absolute/path/to/verified/mihomo make smoke
```

此测试只使用独立临时目录、Unix 套接字和虚构节点。它不启用 TUN、DNS 或代理监听端口，不进行连通性或带宽测试。未设置该变量时 `make check` 会跳过此项。

## 项目布局

- `src/` 管理程序、导入器、节点和规则数据模型、Mihomo 接口及测试。
- `ui/` 与 `luci/` 浏览器界面和 Lua 控制器。修改源文件后重新打包，避免编辑生成物。
- `service/` 服务生命周期、策略、重载钩子和首次安装预检。
- `tools/` 源码打包、模拟数据及离线演示。
- `tests/` 前端和打包回归测试。

Pull Request 请说明改动原因、可重复的验证方式和设备测试范围。涉及网络策略、数据格式或权限的改动还应包含失败时的恢复方式。维护锁文件，贡献代码需与 GPL-3.0-only 兼容。不要提交构建产物、密钥、真实订阅、连接日志、配置快照或含设备信息的截图。

## English

Please include a minimal reproduction with synthetic data and describe what you tested. Run `make check` and `make package`. The optional `make smoke` command uses a verified native Mihomo executable in an isolated directory with no proxy listener, DNS or TUN. Include a rollback plan for networking or storage changes. Never submit personal data or live credentials. Contributions must be compatible with GPL-3.0-only.
