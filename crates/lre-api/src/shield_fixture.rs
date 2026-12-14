//! Fixed synthetic fixtures only: callers cannot create reviewed facts.
use lre_core::{shield as s, penalty as p, feasibility as f, shield_workflow as w, cohort, procedure::Date};
use serde::{Deserialize,Serialize};
pub const MAX_BYTES:usize=512;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Scenario{DeadlineConflict,MissingEvidence,PartialRefund,FeasibleTask,UncertainTask}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request{schema_version:String,mode:String,scenario:Scenario}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Error{RequestTooLarge,InvalidJsonOrShape,UnsupportedVersion,SyntheticModeRequired,FixtureFailure}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct Money{
    pub dispatch_fen:i64,pub actual_deduction_fen:i64,pub received_fen:i64,
    pub conditional_due_fen:Option<i64>,pub conditional_difference_fen:Option<i64>,
    pub effective_hourly_fen_floor:Option<i64>,pub refund_unmatched_fen:Option<i64>,
    pub net_observed_deduction_fen:Option<i64>,
}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct Response{
    pub schema_version:&'static str,pub engine_version:&'static str,
    pub status:&'static str,pub scenario:Scenario,pub currency:&'static str,
    pub synthetic_only:bool,pub legal_determination:bool,pub verified_claim_fen:Option<i64>,
    pub hypothetical:Money,pub task_status:&'static str,pub necessary_extension_seconds:Option<u64>,
    pub linked_penalty_lead:bool,pub review_actions:Vec<&'static str>,
}
fn d(day:u8)->Date{Date::new(2026,12,day).expect("fixed synthetic date")}
fn c()->s::Confirmation{s::Confirmation::Confirmed{source:"fixed-synthetic-fixture".into()}}
fn yes()->p::Fact{p::Fact::Yes{source:"fixed-synthetic-fixture".into()}}
pub(crate) fn fixture(scenario:Scenario)->w::Input{
    let scope=s::Scope{ledger_id:"fixture-ledger".into(),worker_id:"fixture-worker".into(),payer_id:"fixture-payer".into(),
        period_start:d(1),period_end:d(7),cycle_id:"fixture-week".into(),jurisdiction:"SYNTHETIC".into(),
        rule_version:Some("fixture-pay-v1".into()),currency:s::Currency::Cny,basis:s::Basis::Net};
    let e=|id:&str,kind:s::Kind,v:i64|s::Entry{id:id.into(),event_id:id.into(),scope:scope.clone(),kind,
        amount_fen:Some(v),status:s::Status::Reviewed,source:"fixed-synthetic-fixture".into(),recorded_on:d(8)};
    let mut entries=vec![e("due",s::Kind::Dispatch,30000),e("ded",s::Kind::ActualDeduction,5000),e("paid",s::Kind::Receipt,25000)];
    let mut refunds=vec![];
    if scenario==Scenario::PartialRefund{
        entries.push(e("refund",s::Kind::Adjustment,2000));
        refunds.push(p::Refund{penalty_id:"pen".into(),adjustment_entry_id:"refund".into(),realized_and_attributed:c()});
    }
    let missing=scenario==Scenario::MissingEvidence;
    let deadline=match scenario{Scenario::FeasibleTask=>1200,Scenario::UncertainTask=>1000,_=>800};
    let b=f::Bound{lower:Some(300),upper:Some(400),review:c()};
    w::Input{mode:cohort::Mode::Synthetic,penalties:p::Input{
        ledger:s::Input{scope:scope.clone(),as_of:d(14),entries,
            coverage:s::Coverage{common_basis:c(),earnings:c(),deductions:c(),receipts:if missing{s::Confirmation::Unknown}else{c()}},
            labor:Some(s::Labor{scope:scope.clone(),actual_minutes:Some(600),own_cost_fen:Some(3000),reviewed_complete:c()})},
        penalties:vec![p::Penalty{id:"pen".into(),scope:scope.clone(),incident_id:Some("event".into()),incident_link:c(),incident_on:d(3),
            decided_on:d(5),deduction_entry_id:Some("ded".into()),reason:Some("synthetic".into()),
            rule:p::Rule{applied_version:Some("fixture-pen-v1".into()),applied_review:c(),applicable_version:Some("fixture-pen-v1".into()),
                applicability_review:c(),basis_documented:yes(),notice_before_event:yes()},
            complaint:p::Complaint::Complaint,complaint_checked_before_decision:p::Fact::Unknown,appeal_access:yes(),
            appeal:p::Appeal::RefundApproved{amount_fen:Some(5000),decided_on:d(6),review:c()},
            refund_coverage:if missing{s::Confirmation::Unknown}else{c()}}],refunds},
        batches:vec![w::Batch{scope,date:d(3),model:f::Input{batch_id:"batch".into(),deadline,
            stops:vec![f::Stop{id:"stop".into(),open:0,close:2000,service:b.clone()}],travel:vec![vec![b;3];3],
            lower_model_review:c(),upper_model_review:c()},assignment_review:if missing{s::Confirmation::Unknown}else{c()},
            incident_id:Some("event".into()),incident_review:c()}]}
}
fn action(a:w::Action)->&'static str{
    use w::Action::*;
    match a{
        CheckEarningsAndBasis=>"check_earnings_and_basis",CheckDeductionBasis=>"check_deduction_basis",
        CheckReceipts=>"check_receipts",CheckRecordEvidence=>"check_record_evidence",CheckAdjustments=>"check_adjustments",
        CheckWorkTimeAndCosts=>"check_work_time_and_costs",RequestPenaltyRecords=>"request_penalty_records",
        CheckIncidentIdentity=>"check_incident_identity",CheckRuleAndNotice=>"check_rule_and_notice",
        CheckComplaintReview=>"check_complaint_review",CheckAppealAndRefund=>"check_appeal_and_refund",
        ReviewAssignmentAndTimeBounds=>"review_assignment_and_time_bounds",
        ReviewConditionalDeadlineConflict=>"review_conditional_deadline_conflict",ReviewLinkedPenalty=>"review_linked_penalty",
    }
}
pub fn evaluate_json(bytes:&[u8])->Result<Response,Error>{
    if bytes.len()>MAX_BYTES{return Err(Error::RequestTooLarge);}
    let r:Request=serde_json::from_slice(bytes).map_err(|_|Error::InvalidJsonOrShape)?;
    if r.schema_version!="1"{return Err(Error::UnsupportedVersion);}
    if r.mode!="synthetic_fixture"{return Err(Error::SyntheticModeRequired);}
    evaluate_fixture(r.scenario,&fixture(r.scenario))
}
/// Internal-only adapter for generated fictional research cases.
pub(crate) fn evaluate_fixture(scenario:Scenario,input:&w::Input)->Result<Response,Error>{
    let report=w::audit(input).map_err(|_|Error::FixtureFailure)?;
    let l=&report.penalties.ledger;
    let line=report.penalties.lines.first().ok_or(Error::FixtureFailure)?;
    let batch=report.batches.first().ok_or(Error::FixtureFailure)?;
    let (task_status,extension)=match &batch.result{
        w::BatchResult::Audited(t)=>(match t.decision{
            f::Decision::ConditionallyInfeasible=>"conditionally_infeasible",
            f::Decision::ConditionallyFeasible=>"conditionally_feasible",
            f::Decision::Undetermined=>"undetermined",
        },t.necessary_deadline_extension),
        w::BatchResult::HeldUnconfirmedAssignment=>("undetermined",None),
        w::BatchResult::Invalid(_)=>return Err(Error::FixtureFailure),
    };
    let hourly=l.effective_hourly.as_ref().map(|h|i64::try_from(h.numerator.div_euclid(i128::from(h.denominator)))).transpose().map_err(|_|Error::FixtureFailure)?;
    let mut review_actions:Vec<_>=report.requests.iter().map(|x|action(x.action)).collect();
    review_actions.sort_unstable();review_actions.dedup();
    Ok(Response{schema_version:"1",engine_version:env!("CARGO_PKG_VERSION"),status:"synthetic_research_only",scenario,
        currency:"CNY",synthetic_only:true,legal_determination:false,verified_claim_fen:None,
        hypothetical:Money{dispatch_fen:l.dispatch.reviewed_fen,actual_deduction_fen:l.actual_deductions.reviewed_fen,
            received_fen:l.receipts.reviewed_fen,conditional_due_fen:l.reviewed_net_due_fen,
            conditional_difference_fen:l.reconciled_difference_fen,effective_hourly_fen_floor:hourly,
            refund_unmatched_fen:line.approved_refund_unmatched_fen,net_observed_deduction_fen:line.net_observed_deduction_fen},
        task_status,necessary_extension_seconds:extension,linked_penalty_lead:!report.incident_leads.is_empty(),review_actions})
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    const SAMPLE:&str=include_str!("../../../interfaces/examples/shield-fixture-request-v1.json");
    fn run(s:&str)->Response{evaluate_json(json!({"schema_version":"1","mode":"synthetic_fixture","scenario":s}).to_string().as_bytes()).unwrap()}
    #[test]fn integrated_fixture(){let r=evaluate_json(SAMPLE.as_bytes()).unwrap();assert_eq!(r.hypothetical.received_fen,25000);
        assert_eq!(r.hypothetical.conditional_due_fen,None);assert_eq!(r.hypothetical.effective_hourly_fen_floor,Some(2200));
        assert_eq!(r.hypothetical.refund_unmatched_fen,Some(5000));assert_eq!(r.necessary_extension_seconds,Some(100));
        assert!(r.linked_penalty_lead);assert!(r.synthetic_only);assert!(!r.legal_determination);assert_eq!(r.verified_claim_fen,None);}
    #[test]fn missing_abstains(){let r=run("missing_evidence");assert_eq!(r.task_status,"undetermined");assert_eq!(r.necessary_extension_seconds,None);
        assert_eq!(r.hypothetical.refund_unmatched_fen,None);assert_eq!(r.hypothetical.effective_hourly_fen_floor,None);assert!(!r.linked_penalty_lead);}
    #[test]fn partial_refund_not_credited_twice(){let r=run("partial_refund");assert_eq!(r.hypothetical.received_fen,25000);
        assert_eq!(r.hypothetical.refund_unmatched_fen,Some(3000));assert_eq!(r.hypothetical.net_observed_deduction_fen,Some(3000));
        assert_eq!(r.hypothetical.effective_hourly_fen_floor,None);}
    #[test]fn feasible_witness_not_blame(){let r=run("feasible_task");assert_eq!(r.task_status,"conditionally_feasible");assert!(!r.linked_penalty_lead);assert!(!r.legal_determination);}
    #[test]fn uncertain_window(){let r=run("uncertain_task");assert_eq!(r.task_status,"undetermined");assert!(!r.linked_penalty_lead);}
    #[test]fn real_mode_denied(){assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"real","scenario":"deadline_conflict"}"#),Err(Error::SyntheticModeRequired));}
    #[test]fn forged_facts_denied(){assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"deadline_conflict","verified":true}"#),Err(Error::InvalidJsonOrShape));}
    #[test]fn duplicate_fields_denied(){assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"deadline_conflict","scenario":"missing_evidence"}"#),Err(Error::InvalidJsonOrShape));}
    #[test]fn unsupported_version(){assert_eq!(evaluate_json(br#"{"schema_version":"2","mode":"synthetic_fixture","scenario":"deadline_conflict"}"#),Err(Error::UnsupportedVersion));}
    #[test]fn unknown_fixture_denied(){assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"private_data"}"#),Err(Error::InvalidJsonOrShape));}
    #[test]fn bytes_bounded(){assert_eq!(evaluate_json(&vec![b' ';MAX_BYTES+1]),Err(Error::RequestTooLarge));}
    #[test]fn exact_actions(){let r=run("deadline_conflict");assert!(r.review_actions.contains(&"check_complaint_review"));assert!(r.review_actions.contains(&"review_linked_penalty"));}
}
