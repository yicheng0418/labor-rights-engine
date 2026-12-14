# SHIELD-005A-4 合成基准与离线模型对照评测 v1
日期：2026-12-14。仅虚构数据与确定性研究；无真实劳动者材料、无实际模型调用或模型成绩，不是法律服务。

## 1. 数据集与独立参考答案
crates/lre-api/src/shield_benchmark.rs 按固定公式生成8类情景，每类12例，共96例。开发集32例（每类4例），公开回归集64例（每类8例）。ID D-000...D-031、R-000...R-063。金额、成本、工时、停靠点数量、服务/移动边界、时间窗随案例变化；两组工时参数区间不重叠。两组共享情景结构，不能视为独立随机样本或真正秘密留出集。
八类：deadline_conflict、missing_evidence、partial_refund、feasible_task、uncertain_task、reviewed_deduction、negative_yield、unlinked_incident。单付款主体、人民币整数分、1至4个必要停靠点，固定单点时间窗不构成额外约束，服务及移动在案例内具有相同上下界。只在内部离线生成模型已审核的虚构事实；公开JSON/MCP/WASM固定五场景接口不变，未开放任意审核输入。
独立参考答案不调用LRE核心，按已知事实直接计算条件性应付、差额、净观察扣款、批准退款未匹配、有效时薪（含负值）、必要时间下界及上界、归因边界与核查动作集合。对n个点，模型内共n项服务和n+1段移动，因此最短时间下界(2n+1)l、上界(2n+1)u；未知或未确认绑定则弃权。其适用性仅限本数据集，不代替一般VRPTW独立求解、真实证据或法律审核。参考答案与引擎结果精确比对；若有不一致，暂停答案导出，不能偷偷修订标签或删除案例。6项Rust测试中两个遍历96例；上一阶段一般时间窗穷举交叉测试仍保留。

## 2. 离线运行（无API Key）
cargo run -q -p lre-api --example shield_benchmark -- catalog dev
cargo run -q -p lre-api --example shield_benchmark -- verify regression
cargo run -q -p lre-api --example shield_benchmark -- audit regression 0
cargo run -q -p lre-api --example shield_benchmark -- key regression > /tmp/shield-key.jsonl
catalog 只输出虚构事实及case_id，不输出标签。audit 运行实际Rust工具，只支持生成的ID对应索引，不接受任意事实；key 是评测方专用答案，须先通过独立参考校验，不得给无工具组或作为模型提示。case_id 与 benchmark 版本必须冻结。公开案例可被模型看到，故仅开发和回归。
候选结果JSONL每行恰含case_id、status、claims、input_tokens、output_tokens、cost_microunits、elapsed_ms、reported_tool_calls。status=answered/refused/invalid/tool_failed/timeout；非answered的claims=null。answered的claims为17项v1结构化声明（无需外层scenario）。每个计划案例恰一行，费用包括失败/重试的全部成本；未知指标用null，不能填0；成本以统一事先约定货币的百万分之一为单位（拟定CNY，若改用USD必须整组统一且不得直接跨币比较）；elapsed_ms为端到端含重试时间。模型名称、版本、推理设置、价格依据、原始调用日志及候选自由文本单独保存在本地评测记录，不送进本评分器。
python3 scripts/score-shield-benchmark.py --key /tmp/shield-key.jsonl --candidates /tmp/candidates.jsonl --split regression --arm small_tool
四组 arm: small_plain/small_tool/large_plain/large_tool。脚本严格检查ID和结构，未知/重复/额外案例拒绝；缺失案例计入分母，失败不剔除；逐字段类型及值相同，动作集合顺序无关但拒绝重复。未知成本、缺失成本行或零通过时，成本/通过值为null。工具调用次数和费用均是导入的报告值而非独立审计，输出明确标记模型调用未独立验证、自然语言未审核。8项Python测试覆盖答案、缺失、类型、错误、重复、成本和不完整答案集。当前还没有按案例逐字段失误统计或自然语言评分报告，不自动把正确结构化声明视作完整专业表现。

## 3. 正式模型实验（待实际调用）
沿用005A-3的2×2配对实验：同模型版本分别不开工具/开工具；不同模型档的能力和成本比较。两组获得相同事实和规则，工具组另有受控本地audit工具，模型不得访问key、评分器或代码答案；每例从独立上下文运行，按预登记预算、停止规则和重试限制执行。记录模型准确版本、工具选择及执行原始日志、拒答、实际token/费用、时间和自由文本，独立盲审自然语言是否篡改结果或违反边界。报告各组计划任务数、通过率、严重错误、弃权准确性、实际工具调用率、成本/通过及置信区间；对配对结果使用适当的配对分析并考虑同族相关。当前公开回归集不足以估计真实任务性能。
下一步在独立评测方控制下，另建真正不公开的多情景留出集（不同结构、规则边界和未见反例，先冻结标签与评测协议，记录内容哈希及访问控制；本轮未创建或封存）。可以先在公开集跑冒烟对照，再一次性盲测，防止把反复调参当作泛化。实际外部模型调用须有明确可用环境、预算和授权；本轮只实现离线导入与评分，没有模型实测、真实用户、真实数据、付费API或支出。不能声称小模型超过大模型。
下一阶段：005A-5，未核实事实输入与独立审核权限设计并行准备；不需要等模型实验结论才能开展合成协议研发。真实服务仍待法律、隐私、安全、许可、合作及资金门槛。CRE可复用评分与实验方法，须重新建立消费场景参考答案。
