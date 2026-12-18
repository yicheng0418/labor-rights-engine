# LRE 劳动权益计算引擎

目标：让劳动者能够独立核算报酬、识别证据缺口、准备依法追偿所需材料。

技术原则：Rust 确定性计算；AI 仅辅助事实提取；法律规则由专业人员审查、版本化；证据不足时弃权；本地优先、数据最小化。

## 当前原型
`lre-core` 仅对经外部核验的应付、实付、合法扣款进行对账，使用整数分，检查重复标识和溢出，保留证据引用。缺失或争议证据不自动归零。不自动认定劳动关系、扣款合法性、应付工资、责任或胜诉。

运行（需 Rust 工具链）：`cargo test --workspace`。

## 研发计划
1. 工资对账核心及合成边界测试。
2. 中国劳动报酬法律规则和官方案例索引；先上海、再跨地区。
3. 证据控制方、时效及责任图谱。
4. 算法派单与计价审计；真实数据使用须具备授权。
5. 经专业复核的案例回归与独立留出测试，量化弃权和误判。

不要在公开仓库上传劳动者身份、工资流水、原始劳动合同、受限数据或未获授权的文书集合。项目尚处研究阶段，不构成法律意见。

## 公益方向与算法防护
[LRE-Shield](docs/shield/README.zh-CN.md) 面向劳动者侧的独立派费核算、处罚风险核查与证据整理；先合成研发，按可用资金与专业审核逐步落地。基础服务免费、不按追回报酬抽成、不出售个人数据。当前仅框架和[拟议事实输入/验收契约](docs/shield/facts-contract-v0.1.zh-CN.md)，未上线、未招募或发起募捐。详见[战略路线图](docs/ROADMAP.zh-CN.md)。


## 权益调查主线
[LRE-Expose](docs/expose/README.zh-CN.md) 研究收费招聘、承诺偏离、多主体责任核查与救济兑现；与Shield并行，复用[权益调查Skill](skills/rights-investigation/SKILL.md)。首个合成Rust原型已提交，未开放真实数据或发布曝光名单；具体法律判断、真实调查与资金授权尚待独立审核。


## AI模型适配边界（EXPOSE-006G）
[LRE-Expose模型适配器协议](docs/expose/model-adapter-v0.1.zh-CN.md)及[Rust crate](crates/lre-model/src/lib.rs)已建立provider-neutral接口、宿主按adapter_id显式路由（多个模型可共享同一等级）、统一输出校验和本地合成回放。当前没有真实模型SDK、API密钥、网络调用或真实用户数据；不自动升级模型、不自动确认事实。真实模型适配、盲测、隐私安全审查和法律专业审核均未完成。


## 劳动者优先交互预览（EXPOSE-007B）
[三步退款导览](docs/public-preview/worker-journey.html)使用固定虚构材料，展示已核实到账、待核实转账、退款目标与实际未返还余额之间的区别。无需登录、填写或上传资料；本地Rust/WASM计算，不调用模型。仅研究预览，不是法律服务。详见[交互协议](docs/expose/worker-journey-ux-v0.1.zh-CN.md)。

## 理解成本验证（EXPOSE-007C）
[形成性研究方案](docs/expose/worker-usability-study-v0.1.zh-CN.md)与[虚构任务契约](interfaces/examples/worker-usability-tasks-v1.json)已提交；尚未招募、未进行真实用户测试，独立研究伦理、法律、隐私审查及预算仍未落实。
