# 安全与隐私

- 仅在可信管理网使用 LuCI。优先使用设备已正确配置和验证的 HTTPS。普通 HTTP 无法保护传输中的管理员会话和节点凭据。不要向公网开放管理页面或控制套接字。
- 本项目用管理员权限管理网络。启用前备份配置并保留本地有线恢复方式。服务停止或失败时，流量可能直接通过上游网络。计量标记无法限制用量。
- 只导入可信节点和订阅。路由器直接向来源发送 HTTPS 请求，来源可能看到请求和出口信息。延迟测试会通过所选节点访问外部检测目标，可能产生流量费用。默认 DNS 行为见[架构说明](docs/ARCHITECTURE.md)。
- 节点凭据、订阅地址、运行文件和备份属于敏感数据。运行目录和本地配置应仅允许管理员读取。已保存的凭据不会主动回填到编辑表单。请勿在节点名称中填写机密信息。
- 分享问题时只用虚构数据。不要上传真实地址、链接、二维码、浏览器导出文件、完整日志、备份或配置。需要截图时优先使用离线演示。

## 报告安全问题

在仓库的 Security 页面检查是否有私密报告入口。若没有，请先通过公开 Issue 请求建立私密联系，只写影响的模块和版本。不要在公开讨论中发布敏感信息、可复现攻击的细节或线上设备资料。

## Reporting a security issue

Use private vulnerability reporting in the repository's Security tab when available. Otherwise open a request for a private contact channel mentioning only the affected component and version. Do not post exploit details, credentials, unredacted logs, device addresses, links, backups or live screenshots in public issues. Maintain local recovery access and use trusted management networks. Stopping or losing the proxy may restore direct connectivity.
