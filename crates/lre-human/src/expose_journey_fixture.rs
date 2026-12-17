//! Fixed EXPOSE-007 synthetic materials shared by native integration and browser fixtures.
//! These are invented attestations, not actual reviews or a general fact-ingest API.
use crate::{Check,expose_investigation as inv,expose_journey as j,review};
use lre_core::{cohort::Mode,expose::Fact,expose_graph as g,remedy as r,procedure::Date,shield::Confirmation};
fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
fn f<T>(v:T)->Fact<T>{Fact::Reviewed{value:v,source:"fictional-review".into()}}
fn ok()->Confirmation{Confirmation::Confirmed{source:"fictional-review".into()}}
fn event(id:&str,k:g::Kind,day:u8,from:&str,to:&str)->g::Event{
    g::Event{id:id.into(),kind:k,identity:f(format!("canonical-{id}")),date:f(d(day)),parties:f(g::Parties{from:from.into(),to:to.into()}),actual_cash_fen:Fact::Unknown,refund_of:Fact::Unknown}
}
fn link(id:&str)->g::Link{g::Link{from_event:id.into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:ok()}}
#[derive(Clone,Copy)]
pub enum Receipt{None,Reported,Reviewed}
pub fn snapshot(rev:u32,receipt:Receipt)->(r::Input,inv::Input){
    let mut fee=event("fee",g::Kind::Fee,2,"worker","agency");fee.actual_cash_fen=f(2_000_000);
    let mut first=event("first",g::Kind::Refund,12,"agency","worker");first.actual_cash_fen=f(300_000);first.refund_of=f("fee".into());
    let mut events=vec![fee,event("contract",g::Kind::Contract,3,"employer","worker"),
        event("submitted",g::Kind::Complaint,6,"worker","office"),event("decision",g::Kind::Decision,10,"office","worker"),
        event("closed",g::Kind::Decision,13,"office","worker"),first,event("promise",g::Kind::Promise,13,"agency","worker")];
    if !matches!(receipt,Receipt::None){
        let mut second=event("second",g::Kind::Refund,14,"agency","worker");second.refund_of=f("fee".into());
        second.actual_cash_fen=if matches!(receipt,Receipt::Reviewed){f(900_000)}else{Fact::Reported(900_000)};
        events.push(second);
    }
    let graph=g::Input{mode:Mode::Synthetic,case_id:"case-worker".into(),revision:rev,funding_party:"worker".into(),start:d(1),as_of:d(15),
        events,links:vec![link("contract"),link("submitted"),link("decision"),link("closed")],fee_inventory:ok(),refund_inventory:ok()};
    let track=r::Track{id:"track".into(),canonical_id:f("canonical-track".into()),channel:r::Channel::Civil,
        milestones:vec![r::Milestone{event_id:"submitted".into(),stage:r::Stage::Submitted,membership:ok()},
            r::Milestone{event_id:"decision".into(),stage:r::Stage::Decision,membership:ok()},
            r::Milestone{event_id:"closed".into(),stage:r::Stage::Closed,membership:ok()}],
        current:f(r::Stage::Closed),current_event_id:Some("closed".into())};
    let q=inv::Input{graph:graph.clone(),grant_case_id:graph.case_id.clone(),grant_revision:rev,graph_use:Check::Confirmed,fee_id:"fee".into(),contract_id:"contract".into(),
        grants:[inv::QuestionKind::ActualTransfer,inv::QuestionKind::RefundAllocation,inv::QuestionKind::FocusBalance,inv::QuestionKind::FocusRelationship].into_iter()
            .map(|kind|inv::Grant{kind,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes:10}).collect()};
    (r::Input{graph,fee_id:"fee".into(),tracks:vec![track],handoffs:vec![],track_inventory:ok(),
        target:f(r::Target{decision_event_id:"decision".into(),cumulative_refund_fen:1_200_000,current_effect:ok(),cumulative_same_basis:ok()})},q)
}
pub fn assessment(s:&j::Session)->review::Assessment{
    let a=s.agreement();let sub=s.submission();
    review::Assessment{review_id:"fixture-review".into(),task_id:a.task_id,agreement_revision:a.revision,artifact_revision:sub.artifact_revision,
        reviewer:review::Reviewer{id:"fixture-independent-reviewer".into(),human:Check::Confirmed,authorized:Check::Confirmed,conflict_free:Check::Confirmed},
        reviewed_on:d(15),items:a.criteria.iter().map(|c|review::Item{criterion_id:c.id.clone(),finding:review::Finding::Met,explanation:"合成材料的口径及未知状态处理符合约定".into(),evidence_ref:"fixture-evidence".into()}).collect()}
}
