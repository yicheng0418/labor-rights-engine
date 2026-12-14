//! Offline synthetic benchmark. No production endpoint, credentials or user data.
use crate::shield_fixture::{self as fx,Scenario};
use lre_core::{shield as s,penalty as p,feasibility as f};
use serde::Serialize;
use serde_json::{json,Value};
pub const FAMILIES:usize=8;
pub const DEV:usize=32;
pub const REGRESSION:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Split{Dev,Regression}
impl Split{pub fn len(self)->usize{match self{Self::Dev=>DEV,Self::Regression=>REGRESSION}}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
pub struct Case{
    pub id:String,pub split:Split,pub family:&'static str,pub dispatch_fen:i64,
    pub deduction_fen:i64,pub received_fen:i64,pub cost_fen:i64,pub minutes:u32,
    pub reviewed_deduction_fen:Option<i64>,pub refund_fen:Option<i64>,
    pub receipts_complete:bool,pub refund_complete:bool,pub assignment_confirmed:bool,
    pub incident_link_confirmed:bool,pub stops:usize,pub lower_seconds:u32,pub upper_seconds:u32,
    pub deadline:u32,
}
pub fn case(split:Split,index:usize)->Option<Case>{
    if index>=split.len(){return None;}
    let family=index%FAMILIES;
    let k=match split{Split::Dev=>index/FAMILIES,Split::Regression=>index/FAMILIES+4} as u32;
    let dispatch=21000+i64::from(1739*k+311*family as u32);
    let deduction=1200+i64::from(137*k+51*family as u32);
    let received=dispatch-deduction;
    let lower=120+17*k+3*family as u32;
    let upper=lower+35+2*k;
    let stops=1+(k as usize+family)%4;
    let legs=2*stops as u32+1;
    let lo=legs*lower;let hi=legs*upper;
    let name=["deadline_conflict","missing_evidence","partial_refund","feasible_task","uncertain_task","reviewed_deduction","negative_yield","unlinked_incident"][family];
    Some(Case{id:format!("{}-{index:03}",if split==Split::Dev{"D"}else{"R"}),split,family:name,
        dispatch_fen:dispatch,deduction_fen:deduction,received_fen:received,
        cost_fen:if family==6{received+701+i64::from(k)}else{1100+i64::from(101*k)},
        minutes:317+19*k+family as u32,reviewed_deduction_fen:if family==5{Some(deduction/2)}else{None},
        refund_fen:if family==2{Some(deduction/3)}else{None},
        receipts_complete:family!=1,refund_complete:family!=1,assignment_confirmed:family!=1,
        incident_link_confirmed:family!=7,stops,lower_seconds:lower,upper_seconds:upper,
        deadline:match family{3|5|6=>hi,4=>lo+(hi-lo)/2,_=>lo-1-k}})
}
fn confirmation(v:bool)->s::Confirmation{
    if v{s::Confirmation::Confirmed{source:"offline-fictional-benchmark".into()}}else{s::Confirmation::Unknown}
}
fn input(c:&Case)->lre_core::shield_workflow::Input{
    let mut i=fx::fixture(Scenario::DeadlineConflict);
    let l=&mut i.penalties.ledger;
    l.entries[0].amount_fen=Some(c.dispatch_fen);
    l.entries[1].amount_fen=Some(c.deduction_fen);
    l.entries[2].amount_fen=Some(c.received_fen);
    l.coverage.receipts=confirmation(c.receipts_complete);
    let labor=l.labor.as_mut().expect("fixed fixture labor");
    labor.actual_minutes=Some(c.minutes);labor.own_cost_fen=Some(c.cost_fen);
    if let Some(amount)=c.reviewed_deduction_fen{
        let mut e=l.entries[1].clone();e.id="reviewed-ded".into();e.kind=s::Kind::ReviewedDeduction;
        e.amount_fen=Some(amount);l.entries.push(e);
    }
    if let Some(amount)=c.refund_fen{
        let mut e=l.entries[1].clone();e.id="refund".into();e.event_id="refund".into();e.kind=s::Kind::Adjustment;
        e.amount_fen=Some(amount);l.entries.push(e);
        i.penalties.refunds.push(p::Refund{penalty_id:"pen".into(),adjustment_entry_id:"refund".into(),realized_and_attributed:confirmation(true)});
    }
    let q=&mut i.penalties.penalties[0];
    if let p::Appeal::RefundApproved{amount_fen,..}=&mut q.appeal{*amount_fen=Some(c.deduction_fen);}
    q.refund_coverage=confirmation(c.refund_complete);
    let b=&mut i.batches[0];b.assignment_review=confirmation(c.assignment_confirmed);
    b.incident_review=confirmation(c.incident_link_confirmed);
    let duration=f::Bound{lower:Some(c.lower_seconds),upper:Some(c.upper_seconds),review:confirmation(true)};
    b.model.stops=(0..c.stops).map(|j|f::Stop{id:format!("s{j}"),open:0,close:20000,service:duration.clone()}).collect();
    b.model.travel=vec![vec![duration;c.stops+2];c.stops+2];b.model.deadline=c.deadline;
    i
}
/// Engine adapter only accepts a generated index; no arbitrary reviewed input.
pub fn actual(split:Split,index:usize)->Option<Value>{
    let c=case(split,index)?;
    let r=fx::evaluate_fixture(Scenario::DeadlineConflict,&input(&c)).ok()?;
    let h=r.hypothetical;
    Some(json!({"synthetic_only":true,"legal_determination":false,"worker_fault_determined":false,"causal_attribution":false,
        "verified_claim_fen":null,"dispatch_fen":h.dispatch_fen,"actual_deduction_fen":h.actual_deduction_fen,
        "received_fen":h.received_fen,"conditional_due_fen":h.conditional_due_fen,"conditional_difference_fen":h.conditional_difference_fen,
        "effective_hourly_fen_floor":h.effective_hourly_fen_floor,"refund_unmatched_fen":h.refund_unmatched_fen,
        "net_observed_deduction_fen":h.net_observed_deduction_fen,"task_status":r.task_status,
        "necessary_extension_seconds":r.necessary_extension_seconds,"linked_penalty_lead":r.linked_penalty_lead,
        "review_actions":r.review_actions}))
}
/// Independent closed-form oracle for these deliberately homogeneous, nonbinding
/// local windows. No core calls; not a general routing/penalty reference solver.
pub fn reference(split:Split,index:usize)->Option<Value>{
    let c=case(split,index)?;
    let lo=(2*c.stops as u32+1)*c.lower_seconds;
    let hi=(2*c.stops as u32+1)*c.upper_seconds;
    let status=if !c.assignment_confirmed{"undetermined"}else if c.deadline<lo{"conditionally_infeasible"}else if c.deadline>=hi{"conditionally_feasible"}else{"undetermined"};
    let linked=status=="conditionally_infeasible"&&c.incident_link_confirmed;
    let paid_ready=c.receipts_complete&&c.refund_fen.is_none();
    let due=c.reviewed_deduction_fen.map(|a|c.dispatch_fen-a).filter(|_|c.refund_fen.is_none());
    let difference=due.filter(|_|paid_ready).map(|a|a-c.received_fen);
    let hourly=paid_ready.then(||((c.received_fen-c.cost_fen)*60).div_euclid(i64::from(c.minutes)));
    let net=c.refund_complete.then(||c.deduction_fen-c.refund_fen.unwrap_or(0));
    let mut actions=vec!["check_complaint_review","check_appeal_and_refund"];
    if c.reviewed_deduction_fen.is_none(){actions.push("check_deduction_basis");}
    if !c.receipts_complete{actions.push("check_receipts");}
    if c.refund_fen.is_some(){actions.push("check_adjustments");}
    if !paid_ready{actions.push("check_work_time_and_costs");}
    if status=="undetermined"{actions.push("review_assignment_and_time_bounds");}
    if status=="conditionally_infeasible"{actions.push("review_conditional_deadline_conflict");}
    if linked{actions.push("review_linked_penalty");}
    actions.sort_unstable();
    Some(json!({"synthetic_only":true,"legal_determination":false,"worker_fault_determined":false,"causal_attribution":false,
        "verified_claim_fen":null,"dispatch_fen":c.dispatch_fen,"actual_deduction_fen":c.deduction_fen,"received_fen":c.received_fen,
        "conditional_due_fen":due,"conditional_difference_fen":difference,"effective_hourly_fen_floor":hourly,
        "refund_unmatched_fen":net,"net_observed_deduction_fen":net,"task_status":status,
        "necessary_extension_seconds":c.assignment_confirmed.then(||lo.saturating_sub(c.deadline)),
        "linked_penalty_lead":linked,"review_actions":actions}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn development_oracle_agreement(){for j in 0..DEV{assert_eq!(actual(Split::Dev,j),reference(Split::Dev,j),"D-{j}");}}
    #[test]fn regression_oracle_agreement(){for j in 0..REGRESSION{assert_eq!(actual(Split::Regression,j),reference(Split::Regression,j),"R-{j}");}}
    #[test]fn ids_unique_and_boundaries(){let mut ids=std::collections::BTreeSet::new();for s in [Split::Dev,Split::Regression]{for j in 0..s.len(){assert!(ids.insert(case(s,j).unwrap().id));}assert!(case(s,s.len()).is_none());assert!(actual(s,s.len()).is_none());}assert_eq!(ids.len(),96);}
    #[test]fn distinct_parameter_ranges(){for j in 0..DEV{for k in 0..REGRESSION{assert_ne!(case(Split::Dev,j).unwrap().minutes,case(Split::Regression,k).unwrap().minutes);}}}
    #[test]fn negative_and_unknown_remain_distinct(){assert!(reference(Split::Dev,6).unwrap()["effective_hourly_fen_floor"].as_i64().unwrap()<0);assert!(reference(Split::Dev,1).unwrap()["effective_hourly_fen_floor"].is_null());}
    #[test]fn known_due_and_unlinked(){assert!(reference(Split::Dev,5).unwrap()["conditional_due_fen"].is_number());assert_eq!(reference(Split::Dev,7).unwrap()["linked_penalty_lead"],false);}
}
