# LRE Gateway v0.1 安全预发布原型

状态：本地认证 REST 原型，合成数据专用。不是 Remote MCP、云端部署或生产环境安全认证。不得对公网代理或暴露。

## 架构
已授权的客户端 -> 本地 REST Gateway -> lre-api -> lre-core。
现有 lre-http、stdio MCP 保持独立。网关复用同一 API 信任边界及工具发现描述，不提供新的法律判断权限。

| 接口 | 功能 |
|---|---|
| GET /v1/health | 研发模式、版本及法律审核状态 |
| GET /v1/tools | 项目自定义工具发现 JSON，包含请求与响应 schema |
| POST /v1/assess | 未核验工资金额差额及程序提示 |

全部接口要求 Authorization: Bearer <token>，仅 IPv4 loopback 127.0.0.1:8766，Host 必须匹配，拒绝 Origin。Token 由部署者在环境变量 LRE_GATEWAY_TOKEN 提供，必须为64位十六进制字符。长度校验不代表实际随机熵；应使用操作系统密码学安全随机源生成，不可提交、分享或复用示例密钥。固定长度比较使用 subtle。单一共享密钥仅为本地测试授权，不代表身份、租户隔离或 OAuth。启动时没有合格密钥则失败。

## 本地运行（Windows PowerShell 7+，合成数据）
在仓库根目录：
```powershell
$env:LRE_GATEWAY_TOKEN = [Convert]::ToHexString([System.Security.Cryptography.RandomNumberGenerator]::GetBytes(32)).ToLowerInvariant()
cargo run -p lre-gateway
```
调用端在自己的受控环境变量中持有同一个密钥；不要将密钥粘贴到聊天、公开命令示例、日志或版本库。可在同一个 PowerShell 中后台启动本地进程做测试，结束后关闭进程并清除环境变量。下面假设调用端已安全配置同一密钥：
```powershell
$headers = @{ Authorization = "Bearer $env:LRE_GATEWAY_TOKEN" }
Invoke-RestMethod -Uri http://127.0.0.1:8766/v1/tools -Headers $headers
Invoke-RestMethod -Uri http://127.0.0.1:8766/v1/assess -Method Post -Headers $headers -ContentType application/json -InFile interfaces/examples/reported-wage-request.json
```
预期合成差额 300000 分，verified_claim_fen 为 null，legal_determination 为 false。

## 现有防护及限制
- 每进程共享60秒固定窗口60次已授权评估尝试（含无效输入），超限429；窗口在进程重启时重置，跨窗口突发仍可能发生。不是按用户分配的限额；健康与工具发现不计入此额度。
- 同时最多16个评估处理器；请求体8192字节；读取超时5秒；拒绝压缩体；固定错误，不回显输入；响应 no-store/nosniff。无应用请求日志及数据持久化。没有全面连接级限额、进程内存擦除或操作系统隔离。
- 认证失败401；非本地来源403；过大413；格式错误400/415；无效业务值422；繁忙503。所有自定义错误保留紧急救济提示。
- 目前12项网关合成测试；无真实生产负载、外部客户端及攻击测试认证。

## 公网发布前的硬性门槛
1. 正式许可证与权属、独立法律审核、隐私及安全审核。
2. 独立远程 MCP 适配层：确定维护中的 SDK 和协议版本，按正式规范测试生命周期、传输、授权和客户端兼容；当前 /v1/tools 不是 MCP Registry 或标准 MCP 远程端点。
3. HTTPS、真实用户/客户端授权与撤销、细粒度权限、分布式限流、连接及资源限额、密钥管理、审计与隐私策略、依赖锁定和漏洞审查、健康监测、可回滚发布。
4. 先运行合成数据预发布环境，验证真实 AI 模型选择准确性、实际工具调用、错误降级、延迟和成本；然后评估官方注册目录与各宿主连接方式。
5. 经审查后才开放真实劳动者数据处理。托管商、预算、域名、合规地域和运行责任人尚待决定。不得以发布计划冒充已上线地址。
