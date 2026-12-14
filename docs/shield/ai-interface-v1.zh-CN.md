# SHIELD-005A-2 合成场景 AI 调用协议 v1
日期：2026-12-14。仅固定虚构场景演示，不是实际快递员数据入口、法律服务、审核身份认证或公开部署。承接005A-1统一工作流。

## 1. 边界与调用
新增 lre-api::shield_fixture::evaluate_json，调用 lre-core::shield_workflow::audit 对代码中内置固定场景运行实际核算、处罚审计和可行性求解；不使用预填结果，不从用户输入生成已审核事实。JSON最多512字节，三个必填字段 schema_version="1"、mode="synthetic_fixture"、scenario（五种枚举之一）。未知字段、重复字段、未知场景、其他版本、非合成模式、超长请求拒绝。没有自由文本、金额、身份、证据、文件路径、授权标记、审核标记或任意任务矩阵入口；不要提交个人数据。固定工作量、无网络、无文件读写、无群体统计贡献接口。输入标签不能作为真实审核凭证。
本地 stdio MCP 新增只读工具 lre_demo_shield_audit，可经 tools/list 发现，经 tools/call 调用。旧工具 lre_assess_wages 不变。浏览器 WASM 新增 demo_shield_json(request) -> JSON字符串，返回 {ok,report} 或固定错误码；与 Rust API 同一实现。未修改 REST/HTTP MCP 网关、未发布网站、未向任何大众AI平台申请接入。协议不保证模型厂商或客户端兼容。
示例：interfaces/examples/shield-fixture-request-v1.json；请求和成功响应模式位于 interfaces/schemas/shield-fixture-*-v1.json。JSON Schema只是工具说明，实际严格校验由Rust实现。

## 2. 五个合成场景
固定派费300元、扣款50元、到账250元、工时10小时、成本30元，扣款合法性未核实；虚构批准退款50元；单点服务及两段移动各300至400秒。除特殊说明，假定其他输入在虚构情景内部已审核。
| scenario | 变化 | 预期 |
|---|---|---|
| deadline_conflict | 截止800秒 | 条件性不可行，必要延期100秒，处罚关联线索，经济时薪22元，退款未匹配50元 |
| missing_evidence | 任务归属、到账覆盖及退款覆盖未知 | 任务未知，时薪与退款差额未知，不输出处罚关联 |
| partial_refund | 核实退款20元的独立调整记录 | 退款未匹配30元，净观察扣款30元；不重复加到账；时薪弃权 |
| feasible_task | 截止1200秒 | 条件性可行，不推断劳动者有过错 |
| uncertain_task | 截止1000秒 | 下界900、上界1200秒之间，未知 |
输出固定 synthetic_only=true、status=synthetic_research_only、legal_determination=false、verified_claim_fen=null；全部金额放在 hypothetical 下，未核实最终应付与差额为null。退款未匹配不是法律债权；必要延期仅是模型条件下的下界，不是实际配送指令。review_actions为稳定、去重的英文原因码，尚无完整自然语言报告或来源逐项展示。数值仅虚构场景内部的计算结果。真实事实不得由模型自动升级。

## 3. 验证
新增API 12项、stdio MCP 4项、WASM原生2项，共18项Rust测试；编译后的WASM脚本新增5个场景/拒绝测试；CI另核。原有工资接口与前一阶段审计保留。未实际对接任何第三方大模型或评估普通用户可用性。无新增依赖或采购。

## 4. 后续
005A-3：固定合成案例的低负担中文报告及本地交互，验证模型解释是否保留未知状态、是否混淆退款/欠付、是否虚构法律结论；之后设计独立的未核实事实输入协议和有权限的审核通道，而非扩大这个演示工具的权限。可信身份、证据验证、数据治理、安全及专业审查、资金与合作仍需落实，005B真实试点继续暂停。CRE可复用固定合成场景契约、严格JSON边界、原因码与跨端一致性测试；待消费场景验证后提取共用模块。
