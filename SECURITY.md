# 安全与隐私

- 仅在可信管理网使用 LuCI。优先使用设备已正确配置和验证的 HTTPS。普通 HTTP 无法保护传输中的管理员会话和节点凭据。不要向公网开放管理页面或控制套接字。
- 本项目用管理员权限管理网络。启用前备份配置并保留本地有线恢复方式。服务停止或失败时，流量可能直接通过上游网络。计量标记无法限制用量。
- 只导入可信节点和订阅。路由器直接向来源发送 HTTPS 请求，来源可能看到请求和出口信息。延迟测试会通过所选节点访问外部检测目标，可能产生流量费用。默认 DNS 行为见[架构说明](docs/ARCHITECTURE.md)。
- 默认启用中国大陆直连，命中的站点会看到上游出口。规则数据由路由器通过 HTTPS 直连 GitHub Raw 或 jsDelivr 获取。数据源可以判断请求时间和出口。请求只包含公共规则文件路径，不附带订阅、节点或浏览记录。使用本地摘要检查缓存完整性，无法证明上游每条分类都正确。对必须走代理或拦截的目标，请添加优先自定义规则并用实际连接核对。
- 启用地区规则后，默认在本机利用常见网页连接暴露的域名辅助匹配。保留原访问地址，不解密网页正文。无法识别域名时，可能按目标地址或兜底线路转发。关闭「国内直连」可停用默认地区匹配和随之生成的域名识别设置。
- 节点凭据、订阅地址、运行文件和备份属于敏感数据。运行目录和本地配置应仅允许管理员读取。已保存的凭据不会主动回填到编辑表单。请勿在节点名称中填写机密信息。
- 分享问题时只用虚构数据。不要上传真实地址、链接、二维码、浏览器导出文件、完整日志、备份或配置。需要截图时优先使用离线演示。

## 高级设置的外部请求与备份

点击「测试当前连接」或确认试用后，路由器向当前节点发起指定的 HTTPS 204 探测，浏览器也会访问 Google 的 `www.gstatic.com/generate_204`。浏览器探测不携带凭据、订阅、配置或来源页。目标可看到请求时间和相应出口。仅浏览或编辑不会触发这些检查。仅对标为非计量的当前节点开放检测，其他代理和浏览器拦截可能影响结果。

请只使用可信解析器。即使使用 DoH 或 DoT，解析服务仍可看到查询域名。只填写公网 IP 会使用明文 DNS。`advanced-backup.json` 保存上一次的三个设置及时间，不含节点凭据。把它与启动模板、订阅数据等一起加密备份。检测成功后也请用主网络打开常用站点再确认。

## 报告安全问题

在仓库的 Security 页面检查是否有私密报告入口。若没有，请先通过公开 Issue 请求建立私密联系，只写影响的模块和版本。不要在公开讨论中发布敏感信息、可复现攻击的细节或线上设备资料。

## Reporting a security issue

Use private vulnerability reporting in the repository's Security tab when available. Otherwise open a request for a private contact channel mentioning only the affected component and version. Do not post exploit details, credentials, unredacted logs, device addresses, links, backups or live screenshots in public issues. Maintain local recovery access and use trusted management networks. Stopping or losing the proxy may restore direct connectivity.
