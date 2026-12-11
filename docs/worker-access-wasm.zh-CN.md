# LRE 端侧计算及低负担使用路径（研究预览）

状态：代码原型，合成数据专用，未正式部署。当前不接受真实个人资料，不提供经独立审核的法律认定。

## 设计目标
劳动者不应该为了使用工具先学习劳动法、安装Rust、购买AI会员或填写完整个人档案。先问遭遇（工资少发/想咨询投诉/已经收到裁决），直接提供相关材料及官方入口。金额未知仍可查阅证据与救济提示；紧急程序提示不依赖计算。基本功能无登录、无模型推理、无专用计算后台。第三方网络和AI费用、维护审核成本并非零。

拟议受控试用指标：首次找到可执行下一步的时间、重复填报次数、核心任务独立完成比例、移动端访问与加载成功率、费用、错误提示与退出原因。建议首次获取一般信息不超过60秒、基础演示不超过3分钟；目标非实测，不保证纠纷处理时间。不得以减少步骤为理由跳过事实核对、隐私保护或程序期限提示。

## 实现
- 静态 index.html 提供三个中文情景入口与独立JS算术后备模式；WASM 研究页面 wasm-demo.html 复用同一个 Rust lre-api，不将用户陈述升级为已核验事实。
- lre-wasm 通过 wasm-bindgen 0.2.105 导出 assess_reported_json。库与CLI使用同一已存在版本，选定版本是构建实验，不代表最新或无漏洞。
- 本地页面固定使用虚构工资期间与参考日期，避免把演示当作真实案件；不要求身份资料。WASM加载失败可返回独立静态页；已收裁决提示不依赖模块。
- WASM 静态资源需要首次加载（同源）；程序不上传金额、不主动调用模型或保存记录。宿主、浏览器扩展及静态托管商的行为不受本项目完整控制。CSP 限制第三方资源，不构成隐私安全认证。

## 构建
在仓库根目录、已安装 Rust 和 Node 的开发环境执行：
```sh
rustup target add wasm32-unknown-unknown
cargo build -p lre-wasm --release --target wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
wasm-bindgen --target web --out-dir docs/public-preview/pkg target/wasm32-unknown-unknown/release/lre_wasm.wasm
cp docs/public-preview/pkg/lre_wasm.js docs/public-preview/pkg/lre_wasm.mjs
node scripts/test-wasm.mjs
```
参考 https://wasm-bindgen.github.io/wasm-bindgen/reference/cli.html 。通过本地静态 HTTP 服务查看，不要直接使用 file://。普通使用者不需要运行构建命令；未来仅需打开构建后的静态网站。

CI 增加编译后的 WASM Node 实际执行检查（不是浏览器UI实测）及短期静态预览构建产物；仅成功构建后才会有对应产物。新增5项Rust适配测试，既有116项测试曾通过；累计121项单元/集成测试已编写，另有一个 WASM 执行脚本，最新CI结果另核。完整移动端浏览器测试、国内访问与AI检索实测、依赖审计、独立法律与安全审核、许可及正式发布均待完成。未购买域名、服务器或AI额度。
