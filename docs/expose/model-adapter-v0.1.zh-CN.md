# EXPOSE-006G 模型适配器与本地成本基准 v0.1
日期：2026-12-15。仅建立模型调用边界、显式路由、统一验证及本地回放基准；不包含真实供应商SDK、网络请求、API密钥、模型推理或真实用户数据。

## 1. 目标
006F已经定义统一输入/输出协议和来源验证。006G将协议包装为可替换的Rust接口，使未来不同模型只需实现同一ModelAdapter，而不能绕开宿主验证、用户确认及006E分用途授权。

核心原则：
- 模型只负责提出结构化候选，不负责核实事实、计算债权、作出法律判断或派单。
- 模型层不拥有事实确认权、法律权限、用户身份或授权状态。
- 路由层只接受宿主显式指定的模型等级，不根据模型自己的结论提高权限。
- 输出必须经过lre-human的EXPOSE-006F校验；失败即拒绝，不进入事实确认。
- 当前只使用ReplayAdapter，不发生网络调用。

## 2. Rust接口
新增crates/lre-model，依赖lre-human及serde/serde_json：
- ModelAdapter：统一的provider-neutral trait。
- AdapterDescriptor：provider_id、model_id及模型等级。
- ModelRequest：宿主生成的结构化输入、固定版本提示词及输出上限。
- RawAdapterReply：原始输出和可选usage/latency元数据。
- ModelExecutor：输入边界检查、适配器调用、输出大小限制、EXPOSE-006F来源验证及指标计算。
- AdapterRegistry：按宿主指定adapter_id精确选择适配器；同一能力等级可以注册多个不同供应商/模型。ModelTier只是能力等级元数据，不是唯一键。
- ReplayAdapter：确定性本地回放，不访问任何模型或网络。

模型等级为LocalSmall、HostedSmall、HostedLarge。这只是宿主配置标签，不代表任何实际模型能力排名。注册表使用稳定adapter_id寻址，因此可以并存多个同等级、不同供应商的模型。注册表不自动升级、不自动降级、不自动故障转移；缺少指定adapter_id或适配器失败时明确返回错误。即使较小模型输出不合格，也不会自动把原始文本交给更大模型。若未来需要升级，必须由宿主重新评估任务并重新发起明确调用。

## 3. 输入与安全边界
调用前由宿主验证task_id及source segments：最多64段、每段最多2048字符，段落ID唯一且受限。输入只含schema_version、task_id、zh-CN语言标记、segment_id和原文。固定系统提示词版本为1，不拼接用户文本作为系统指令。输入序列化上限512KiB，输出上限复用006F的16KiB。
适配器不得持久化输入文本或原始模型输出；当前执行器也不写文件、不写数据库、不输出内容日志。错误类型不包含供应商原始异常文本，以减少密钥或用户文本泄露。
本轮trait为同步接口。它尚未提供可强制中断任意阻塞调用的通用超时机制；未来真实网络适配器必须在自身HTTP/SDK传输层实现连接、读取、总时限、取消及响应大小限制，并接受独立安全审查。AdapterError包含Timeout等统一错误类别，但这不代表当前已经具备硬超时能力。

## 4. 统一执行结果与成本口径
指标包括：
- adapter_wall_ms：本地调用适配器的实测墙钟时间；Replay场景下只是本地回放开销，不是模型推理延迟。
- validation_wall_ms：Rust输出验证耗时。
- provider_reported_latency_ms：适配器返回的未验证延迟元数据。
- input_bytes/output_bytes：本次序列化输入和模型输出字节数。
- token usage：必须标记Synthetic或ProviderReported。
- cost_estimate：仅当存在token用量和明确价格表时才计算。

价格使用整数微美元/百万token，分别计入输入与输出并向上取整，避免浮点误差。价格表必须带revision。该结果是基于调用方价格表和token用量的估算，不是供应商账单、合同价格或最终实际支出。用量缺失、价格表无效或溢出时不生成成本数字。Synthetic用量的成本永远保留Synthetic标签，不得与真实供应商账单混用。

## 5. 本地回放与基准
运行：
cargo test -p lre-model
cargo run -p lre-model --example replay_benchmark

回放基准以006F的人工reference output和一个合成叙述作为固定输入，分别模拟LocalSmall和HostedLarge两个等级，重复执行100次。输入/输出token、供应商延迟及假设价格均为合成数据。它验证：
1. 不同等级可通过相同接口调用；
2. 每次输出都经过同一Rust契约验证；
3. 路由不会擅自切换等级；
4. usage缺失时不编造成本；
5. 价格计算使用整数运算；
6. 无效JSON、伪造引文、超大输出和供应商错误均失败关闭。

该基准只测量本地执行/验证开销和指标计算，不测模型语言能力、真实推理延迟、真实吞吐、供应商价格、准确率或生产容量。人工reference output只用于接口冒烟，不是模型评测标签。

## 6. 当前明确未实现
- GPT、Claude、豆包、DeepSeek或任何第三方真实模型适配器；
- HTTP客户端、SDK、API key/secret存储、OAuth或供应商账户；
- 通用硬超时、并发限额、退避重试及断路器；
- 自动小模型/大模型级联或自动fallback；
- 真实模型准确率、红队胜率、单位有效任务真实成本；
- 对用户文本或模型响应的持久化、案件归档、自动派单；
- 真实服务、法律判断及用户事实确认。

## 7. 下一阶段 EXPOSE-006H
在本地回放基础上增加独立盲测集、错误分类和红队提示注入集；制定供应商适配器安全清单和超时/取消/重试规范。随后再选择一个真实供应商做隔离、可关闭的开发环境验证。真实用户数据、线上服务、自动升级及自动事实确认仍需单独审批，不能由本地回放通过自动获得权限。
