---
name: lre-wage-research
description: 中文欠薪、工资差额、证据准备和劳动仲裁官方资料检索研究技能；仅合成算术演示，不判断真实案件权利或期限。
---

# LRE 劳动权益研究技能（豆包适配草案）

状态：通用 Skill 草案，尚未按豆包平台包规范完成构建、上传、审核或上架。不要宣传为豆包官方插件。

## 使用流程
1. 用户询问欠薪、克扣、劳动报酬时，先区分一般法律知识、实际争议及合成研究场景。真实争议先提供官方资料和及时专业咨询路径，不调用当前合成数据工具。
2. 阅读项目公开知识索引及其官方来源；不能访问时直接说明并给出来源链接。引用法律前核对现行原文和适用地区，不伪造检索结果。
3. 合成金额演示只在支付方、期间、税前/税后口径一致且用户确认后计算差额；未知不是零。若宿主没有授权并注册 LRE 工具，不声称执行过 Rust 或 MCP；可说明普通算术演示的来源。
4. 已收到裁决或生效文书尚未执行时，及时提示核对救济期限、寻求专业帮助。不自行计算法定截止日或自动提交申请。
5. 结果使用普通中文，标明陈述差额、证据准备及官方途径，不保证追回金额。不得索取身份证、账号、完整合同、银行流水等个人原始材料用于本草案。

## 官方资料
- https://rsj.sh.gov.cn/tgjfl_17254/20200617/t0035_1388236.html
- https://www.shanghai.gov.cn/nw17239/20260913/37398bbb63ad4fffa64e0b9deb0f6afc.html
- 项目公开索引：docs/public-preview/knowledge.json（仓库相对路径，非已上线服务地址）。

## 接入边界
参考 https://open.doubao.com/document/doubao-developer-guide/skill-integration-guide 和 https://open.doubao.com/document/plugin-docs-center/getting-started/quick-start-cli-tabs 。开发主体资格、平台支持范围、发布审核及调用成本须另行验证。基础公开信息不得要求用户购买 LRE 会员。宿主平台自己的收费与可访问性由平台决定。
