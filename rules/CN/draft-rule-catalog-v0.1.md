# CN draft rule catalog v0.1 / 法律规则候选

Status: source-linked research draft, not executable legal rules; independent legal review required. Source sample: cases/CN/official-seed-v0.1.json. Rules are not votes or statistical predictions. Missing facts produce unknown, not false. Effective dates and applicability to a particular dispute must be reviewed independently.

| ID | Rule candidate | Required facts / exceptions | Development examples | Legal source |
|---|---|---|---|---|
| CN-OT-01 | Actual employer-arranged overtime may be payable despite missing internal approval | Applicable work-hour regime; actual arrangements, hours, evidence; voluntary presence alone insufficient | CN-0001 | Labor Law art.44; official 2021 batch case 3 |
| CN-OT-02 | Bundled wage must meet applicable statutory minimum and overtime requirements | Jurisdiction, period, wage basis, work-hour regime, hours, rest compensation and lawful exclusions; no generic divisor without validation | CN-0002 | Labor Law arts.44,48; official 2021 batch case 4 |
| CN-EV-01 | Identify evidence controlled by employer and potential adverse inference | Relevant evidence under employer control; worker's initial showing where applicable; nonproduction; adjudicator assessment, not automatic liability or exact amount | CN-0003 | Labor Dispute Mediation and Arbitration Law art.6; judicial interpretation I art.42 |
| CN-EV-02 | Signed settlement is not necessarily evidence of actual payment | Examine valid agreement, actual payment, contradictions, coercion or other defects; lawful genuine agreements may be valid | CN-0004 | judicial interpretation I art.35 |
| CN-REL-01 | Employment classification follows actual management and facts rather than document title | Worktime and order autonomy, rules, pay setting, organizational control, actual relationship; no fixed numeric threshold | CN-0005, CN-0006, CN-0007 | Labor Contract Law art.7; 2023 official batch cases 2,3; guiding case 238 |
| CN-LIA-01 | Wage-payment liability may exist without established employment relationship with the entity | Unqualified hirer, qualified affiliated entity, evidence of affiliation; confirm legal temporal applicability and responsibility form | CN-0008 | judicial interpretation II art.2, effective 2025-09-01 |
| CN-EX-01 | Award, execution, actual receipt are different states | Separate wage, social insurance, compensation; avoid counting advances twice; amounts unknown unless documented | CN-0009, CN-0010 | official execution cases; design invariant, not a new legal rule |

## Sources
- 2021 official batch: https://www.court.gov.cn/zixun/xiangqing/319151.html
- 2023 official batch: https://www.court.gov.cn/zixun/xiangqing/401172.html
- Guiding cases: https://www.court.gov.cn/zixun/xiangqing/450651.html
- Labor Dispute Mediation and Arbitration Law: https://rsj.sh.gov.cn/tgjfl_17254/20200617/t0035_1388236.html
- Judicial interpretation I: https://www.court.gov.cn/zixun/xiangqing/282121.html (effective 2021-01-01; check later amendments/repeals)
- Judicial interpretation II: https://www.court.gov.cn/zixun/xiangqing/472691.html (effective 2025-09-01)
- Wage recovery cases: https://www.court.gov.cn/zixun/xiangqing/518671.html
- Enforcement cases: https://www.court.gov.cn/zixun/xiangqing/498691.html

## Regression obligations
- Unknown and disputed facts remain distinct from established false facts.
- Relationship rejection cannot terminate all remuneration claim routes.
- A missing approval, a signed release, or a contract label cannot individually determine denial.
- A reported award is an outcome label, never a reconstructed wage input.
- All ten official summaries lack the complete inputs necessary for independent end-to-end arithmetic replay. No legal accuracy score is claimed.
- Keep the entire dispute history in one data split. These ten are development cases; obtain independent holdout cases later.
- Before coding these rules: verify full legal text, version, regional applicability, exception handling, qualified legal review and adversarial tests.
