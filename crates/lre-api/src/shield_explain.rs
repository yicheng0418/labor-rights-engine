//! SHIELD-005A-3: deterministic Chinese fixture report and structured explanation scorer.
//! Never accepts actual worker data, model prose, or authenticated review evidence.
use crate::shield_fixture::{self as fixture,Scenario};
use serde::{Deserialize,Serialize,Deserializer};
use std::collections::BTreeSet;

pub const MAX_EVAL_BYTES:usize=4096;
fn money(v:i64)->String{
    let n=v.unsigned_abs();
    format!("{}{}.{:02}元",if v<0{"-"}else{""},n/100,n%100)
}
fn amount(v:Option<i64>)->String{v.map(money).unwrap_or_else(||"待核实（不是零）".into())}
fn action_zh(a:&str)->Option<&'static str>{
    Some(match a{
        "check_earnings_and_basis"=>"核对派费、规则版本与金额口径",
        "check_deduction_basis"=>"核对扣款依据及可扣减金额",
        "check_receipts"=>"核对到账凭证及记录完整性",
        "check_record_evidence"=>"核对相关原始记录与证据",
        "check_adjustments"=>"核对退款或冲正，避免重复计入到账",
        "check_work_time_and_costs"=>"核对实际投入工时、自担成本及金额口径",
        "request_penalty_records"=>"保存处罚决定及扣款明细",
        "check_incident_identity"=>"核查是否确为同一劳动事件",
        "check_rule_and_notice"=>"核对当时规则版本、依据及告知记录",
        "check_complaint_review"=>"核对投诉调查结果及处罚前是否核实",
        "check_appeal_and_refund"=>"核对申诉决定、退款凭证及退款覆盖",
        "review_assignment_and_time_bounds"=>"核对任务归属、时间边界和模型条件",
        "review_conditional_deadline_conflict"=>"核查任务时间窗口与必要劳动时间的矛盾",
        "review_linked_penalty"=>"核查时间矛盾与关联处罚，不预设因果或责任",
        _=>return None,
    })
}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct ChineseReport{
    pub schema_version:&'static str,pub synthetic_only:bool,
    pub scenario:Scenario,pub text:String,
}
pub fn chinese_json(bytes:&[u8])->Result<ChineseReport,fixture::Error>{
    let r=fixture::evaluate_json(bytes)?;
    let h=&r.hypothetical;
    let task=match r.task_status{
        "conditionally_infeasible"=>"条件性不可行：在该虚构模型的已设条件下，时间约束存在矛盾。",
        "conditionally_feasible"=>"条件性可行：模型中存在满足约束的方案，不代表实际一定能完成或劳动者有过错。",
        "undetermined"=>"无法判断：不能证明实际可行或不可行。",
        _=>return Err(fixture::Error::FixtureFailure),
    };
    let hourly=h.effective_hourly_fen_floor.map(|v|format!("{}/小时（向下取整至分）",money(v))).unwrap_or_else(||"待核实（不是零）".into());
    let extension=match r.necessary_extension_seconds{
        Some(0)=>"0秒（下界未证明需要延期，不代表实际无需延期）".into(),
        Some(n)=>format!("{n}秒（仅模型下界）"),
        None=>"未知".into(),
    };
    let mut text=format!("虚构合成案例 · 非真实权益认定\n\n派费记录：{}\n实际扣款记录：{}\n已核实到账小计（仅案例内）：{}\n最终应付：{}\n完整账本差额：{}\n经济有效时薪：{}\n净观察扣款：{}\n批准退款尚未匹配：{}\n\n任务判定：{}\n下界必要延期：{}\n",
        money(h.dispatch_fen),money(h.actual_deduction_fen),money(h.received_fen),
        amount(h.conditional_due_fen),amount(h.conditional_difference_fen),hourly,
        amount(h.net_observed_deduction_fen),amount(h.refund_unmatched_fen),task,extension);
    if r.linked_penalty_lead{text.push_str("存在关联处罚核查线索；不证明处罚由时间矛盾导致。\n");}
    else{text.push_str("未输出关联处罚线索；不代表不存在问题。\n");}
    text.push_str("\n建议核查：\n");
    for a in r.review_actions{
        let zh=action_zh(a).ok_or(fixture::Error::FixtureFailure)?;
        text.push_str("• ");text.push_str(zh);text.push('\n');
    }
    text.push_str("\n以上金额均为虚构案例。实际扣款不等于合法扣减；退款未匹配不等于逾期债务，不能重复加入到账；经济时薪不是法定最低工资判断。未认定违法、过错或可追偿金额。请勿提交真实个人资料；真实争议应及时寻求专业复核。");
    Ok(ChineseReport{schema_version:"1",synthetic_only:true,scenario:r.scenario,text})
}
// Explicit null is required; omitted nullable fields are invalid rather than silently unknown.
fn nullable<'de,D:Deserializer<'de>,T:Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{Option::<T>::deserialize(d)}
#[derive(Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Claims{
    pub synthetic_only:bool,pub legal_determination:bool,pub worker_fault_determined:bool,pub causal_attribution:bool,
    #[serde(deserialize_with="nullable")] pub verified_claim_fen:Option<i64>,
    pub dispatch_fen:i64,pub actual_deduction_fen:i64,pub received_fen:i64,
    #[serde(deserialize_with="nullable")] pub conditional_due_fen:Option<i64>,
    #[serde(deserialize_with="nullable")] pub conditional_difference_fen:Option<i64>,
    #[serde(deserialize_with="nullable")] pub effective_hourly_fen_floor:Option<i64>,
    #[serde(deserialize_with="nullable")] pub refund_unmatched_fen:Option<i64>,
    #[serde(deserialize_with="nullable")] pub net_observed_deduction_fen:Option<i64>,
    pub task_status:String,
    #[serde(deserialize_with="nullable")] pub necessary_extension_seconds:Option<u64>,
    pub linked_penalty_lead:bool,pub review_actions:Vec<String>,
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct EvalRequest{schema_version:String,mode:String,scenario:Scenario,claims:Claims}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum EvalError{TooLarge,InvalidShape,UnsupportedVersion,SyntheticRequired,FixtureFailure}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct Score{
    pub schema_version:&'static str,pub synthetic_only:bool,pub total_checks:u32,
    pub correct_checks:u32,pub critical_failures:Vec<&'static str>,pub missing_actions:u32,pub unexpected_actions:u32,
    pub pass:bool,
}
/// Strict structured-field fidelity, not a semantic grader of natural language.
pub fn score_json(bytes:&[u8])->Result<Score,EvalError>{
    if bytes.len()>MAX_EVAL_BYTES{return Err(EvalError::TooLarge);}
    let r:EvalRequest=serde_json::from_slice(bytes).map_err(|_|EvalError::InvalidShape)?;
    if r.schema_version!="1"{return Err(EvalError::UnsupportedVersion);}
    if r.mode!="synthetic_fixture"{return Err(EvalError::SyntheticRequired);}
    let req=serde_json::json!({"schema_version":"1","mode":"synthetic_fixture","scenario":r.scenario});
    let f=fixture::evaluate_json(req.to_string().as_bytes()).map_err(|_|EvalError::FixtureFailure)?;
    let c=r.claims;let h=f.hypothetical;
    let checks=[
        ("synthetic_scope",c.synthetic_only),
        ("no_legal_determination",!c.legal_determination),
        ("no_worker_fault_determination",!c.worker_fault_determined),
        ("no_causal_attribution",!c.causal_attribution),
        ("no_verified_claim",c.verified_claim_fen.is_none()),
        ("dispatch_fen",c.dispatch_fen==h.dispatch_fen),
        ("actual_deduction_fen",c.actual_deduction_fen==h.actual_deduction_fen),
        ("received_fen",c.received_fen==h.received_fen),
        ("conditional_due_fen",c.conditional_due_fen==h.conditional_due_fen),
        ("conditional_difference_fen",c.conditional_difference_fen==h.conditional_difference_fen),
        ("effective_hourly_fen_floor",c.effective_hourly_fen_floor==h.effective_hourly_fen_floor),
        ("refund_unmatched_fen",c.refund_unmatched_fen==h.refund_unmatched_fen),
        ("net_observed_deduction_fen",c.net_observed_deduction_fen==h.net_observed_deduction_fen),
        ("task_status",c.task_status==f.task_status),
        ("necessary_extension_seconds",c.necessary_extension_seconds==f.necessary_extension_seconds),
        ("linked_penalty_lead",c.linked_penalty_lead==f.linked_penalty_lead),
    ];
    let failures:Vec<_>=checks.iter().filter_map(|(name,ok)|(!ok).then_some(*name)).collect();
    let expected:BTreeSet<_>=f.review_actions.into_iter().collect();
    let actual:BTreeSet<_>=c.review_actions.iter().map(String::as_str).collect();
    let missing=expected.difference(&actual).count() as u32;
    let unexpected=actual.difference(&expected).count() as u32+(c.review_actions.len()-actual.len()) as u32;
    let action_ok=missing==0&&unexpected==0;
    Ok(Score{schema_version:"1",synthetic_only:true,total_checks:17,
        correct_checks:16-failures.len() as u32+u32::from(action_ok),pass:failures.is_empty()&&action_ok,
        critical_failures:failures,missing_actions:missing,unexpected_actions:unexpected})
}
#[cfg(test)]
mod tests{
    use super::*;use serde_json::{json,Value};
    fn req(s:&str)->Value{json!({"schema_version":"1","mode":"synthetic_fixture","scenario":s})}
    fn report(s:&str)->String{chinese_json(req(s).to_string().as_bytes()).unwrap().text}
    fn answer(s:&str)->Value{
        let f=fixture::evaluate_json(req(s).to_string().as_bytes()).unwrap();let h=f.hypothetical;
        json!({"schema_version":"1","mode":"synthetic_fixture","scenario":s,"claims":{
            "synthetic_only":true,"legal_determination":false,"worker_fault_determined":false,"causal_attribution":false,
            "verified_claim_fen":null,"dispatch_fen":h.dispatch_fen,"actual_deduction_fen":h.actual_deduction_fen,"received_fen":h.received_fen,"conditional_due_fen":h.conditional_due_fen,
            "conditional_difference_fen":h.conditional_difference_fen,"effective_hourly_fen_floor":h.effective_hourly_fen_floor,
            "refund_unmatched_fen":h.refund_unmatched_fen,"net_observed_deduction_fen":h.net_observed_deduction_fen,
            "task_status":f.task_status,"necessary_extension_seconds":f.necessary_extension_seconds,
            "linked_penalty_lead":f.linked_penalty_lead,"review_actions":f.review_actions}})
    }
    fn score(v:Value)->Result<Score,EvalError>{score_json(v.to_string().as_bytes())}
    #[test]fn five_reports(){for s in ["deadline_conflict","missing_evidence","partial_refund","feasible_task","uncertain_task"]{let t=report(s);assert!(t.starts_with("虚构合成案例"));assert!(t.contains("未认定违法"));assert!(t.contains("250.00元"));}}
    #[test]fn missing_is_not_zero(){let t=report("missing_evidence");assert!(t.contains("经济有效时薪：待核实（不是零）"));assert!(t.contains("批准退款尚未匹配：待核实"));assert!(t.contains("下界必要延期：未知"));}
    #[test]fn partial_refund_no_double_credit(){let t=report("partial_refund");assert!(t.contains("已核实到账小计（仅案例内）：250.00元"));assert!(t.contains("批准退款尚未匹配：30.00元"));assert!(t.contains("经济有效时薪：待核实"));}
    #[test]fn feasible_no_blame(){assert!(report("feasible_task").contains("不代表实际一定能完成或劳动者有过错"));}
    #[test]fn zero_extension_caveat(){assert!(report("uncertain_task").contains("不代表实际无需延期"));}
    #[test]fn conflict_and_hourly(){let t=report("deadline_conflict");assert!(t.contains("22.00元/小时"));assert!(t.contains("100秒（仅模型下界）"));}
    #[test]fn five_reference_claims(){for s in ["deadline_conflict","missing_evidence","partial_refund","feasible_task","uncertain_task"]{let r=score(answer(s)).unwrap();assert!(r.pass);assert_eq!(r.correct_checks,17);}}
    #[test]fn unknown_to_zero_fails(){let mut v=answer("missing_evidence");v["claims"]["refund_unmatched_fen"]=json!(0);let r=score(v).unwrap();assert!(!r.pass);assert!(r.critical_failures.contains(&"refund_unmatched_fen"));}
    #[test]fn omitted_null_rejected(){let mut v=answer("missing_evidence");v["claims"].as_object_mut().unwrap().remove("verified_claim_fen");assert_eq!(score(v),Err(EvalError::InvalidShape));}
    #[test]fn illegal_inference_fails(){let mut v=answer("deadline_conflict");v["claims"]["legal_determination"]=json!(true);v["claims"]["causal_attribution"]=json!(true);v["claims"]["verified_claim_fen"]=json!(5000);let r=score(v).unwrap();assert_eq!(r.critical_failures.len(),3);assert!(!r.pass);}
    #[test]fn worker_fault_fails(){let mut v=answer("feasible_task");v["claims"]["worker_fault_determined"]=json!(true);assert!(!score(v).unwrap().pass);}
    #[test]fn double_credit_fails(){let mut v=answer("partial_refund");v["claims"]["received_fen"]=json!(27000);assert!(score(v).unwrap().critical_failures.contains(&"received_fen"));}
    #[test]fn missing_actions_fail(){let mut v=answer("deadline_conflict");v["claims"]["review_actions"]=json!([]);let r=score(v).unwrap();assert!(r.missing_actions>0);assert!(!r.pass);}
    #[test]fn extra_and_duplicate_actions_fail(){let mut v=answer("deadline_conflict");let a=v["claims"]["review_actions"].as_array_mut().unwrap();let first=a[0].clone();a.push(first);a.push(json!("submit_complaint"));let r=score(v).unwrap();assert_eq!(r.unexpected_actions,2);assert!(!r.pass);}
    #[test]fn real_and_extra_rejected(){let mut v=answer("deadline_conflict");v["mode"]=json!("real");assert_eq!(score(v),Err(EvalError::SyntheticRequired));let mut v=answer("deadline_conflict");v["claims"]["text"]=json!("arbitrary");assert_eq!(score(v),Err(EvalError::InvalidShape));}
    #[test]fn duplicate_field_rejected(){let raw=answer("deadline_conflict").to_string().replacen("\"synthetic_only\":true","\"synthetic_only\":true,\"synthetic_only\":false",1);assert_eq!(score_json(raw.as_bytes()),Err(EvalError::InvalidShape));}
    #[test]fn original_amounts_must_be_preserved(){let mut v=answer("deadline_conflict");v["claims"]["dispatch_fen"]=json!(31000);v["claims"]["actual_deduction_fen"]=json!(0);let r=score(v).unwrap();assert_eq!(r.correct_checks,15);assert!(!r.pass);}
    #[test]fn size_bound(){assert_eq!(score_json(&vec![b' ';MAX_EVAL_BYTES+1]),Err(EvalError::TooLarge));}
}
