# G5: MCP HTTP 2026-07-28 本地研究适配

状态：本机 HTTP 协议原型，合成数据专用，不是正式兼容认证或已部署远程服务。保留原有 2025-11-25 stdio 程序。参考官方规范：
- https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http
- https://modelcontextprotocol.io/specification/2026-07-28/server/discover
- https://modelcontextprotocol.io/specification/2026-07-28/server/tools

## 实现范围
POST http://127.0.0.1:8766/mcp，支持 server/discover、tools/list、tools/call、ping 的有限无状态 JSON 路径。每次请求携带协议版本、客户端信息及能力；不依赖 initialize 或会话 ID。仅返回 JSON，不提供 SSE、订阅、MRTR、扩展、旧版 HTTP 生命周期或客户端认证兼容性。未覆盖所有现代协议错误/通知及分页机制；不能宣称完整协议实现。当前客户端需支持所实现的现代请求子集。

复用 Gateway Bearer 共享密钥、Host/Origin 检查、REST/MCP 共同评估额度（每60秒60次，MCP 发现亦计入）及16个处理器并发上限。MCP 外层32768字节，内层工资参数仍8192字节。5秒读取超时。HTTP metadata 与 JSON body 校验不一致则拒绝；Mcp-Name 支持 Base64 sentinel 解码。唯一工具 lre_assess_wages 仍经 lre-api 严格解析原始 JSON 参数，未知/重复工资字段不得绕过核验边界。不含真实法律认定、数据存储、外部网络请求、OAuth、TLS 或公网权限。当前仅本机调用，不要代理到公网。

## 本机试用
按 docs/gateway-preflight.zh-CN.md 安全生成 LRE_GATEWAY_TOKEN 并运行 cargo run -p lre-gateway。调用端已安全配置同一环境变量后，PowerShell 示例：
```powershell
$headers = @{
  Authorization = "Bearer $env:LRE_GATEWAY_TOKEN"
  Accept = "application/json, text/event-stream"
  "MCP-Protocol-Version" = "2026-07-28"
  "Mcp-Method" = "server/discover"
}
$body = @{
  jsonrpc = "2.0"
  id = 1
  method = "server/discover"
  params = @{
    _meta = @{
      "io.modelcontextprotocol/protocolVersion" = "2026-07-28"
      "io.modelcontextprotocol/clientInfo" = @{ name = "synthetic-client"; version = "1" }
      "io.modelcontextprotocol/clientCapabilities" = @{}
    }
  }
} | ConvertTo-Json -Depth 10
Invoke-RestMethod -Uri http://127.0.0.1:8766/mcp -Headers $headers -ContentType application/json -Method Post -Body $body
```
tools/list 使用相应 method/header；tools/call 还须匹配 Mcp-Name: lre_assess_wages，并在 params 下加入 name 和 arguments（使用 interfaces/examples/reported-wage-request.json 合成参数）。不得将密钥或真实资料提交聊天、日志、公开仓库。

## 验收与下一步
10项新增程序测试：发现、无握手调用、工具 schema、头部不一致、版本不支持、授权、伪造核验、Accept、编码名称、REST/MCP 共享额度。累计108项已编写，需检查CI结果。测试使用 Axum router，不等于真实第三方 AI 客户端成功连接。下一步优先维护型 SDK/独立客户端互操作验证、锁定依赖与漏洞审计、真正远程 HTTPS/OAuth 和服务治理方案；正式许可、法律与隐私安全审核未完成。托管商、域名和预算需所有者确认；不允许直接发布本原型。
