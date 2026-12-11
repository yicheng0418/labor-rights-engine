//! HN-002D delivery acceptance, independent of payment and legal publication.
//! Synthetic research only; no authenticated identity or durable event storage.
use crate::Check;
use lre_core::procedure::Date;
use std::collections::BTreeSet;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Criterion { pub id:String,pub requirement:String }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Agreement {
    pub task_id:String,pub revision:String,pub author_id:String,
    pub criteria:Vec<Criterion>,pub confirmed:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Submission {
    pub task_id:String,pub agreement_revision:String,pub artifact_revision:String,
    pub author_id:String,pub submitted_on:Date,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Finding { Met, Gap, Uncertain }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Item {
    pub criterion_id:String,pub finding:Finding,pub explanation:String,
    pub evidence_ref:String,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Reviewer {
    pub id:String,pub human:Check,pub authorized:Check,pub conflict_free:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Assessment {
    pub review_id:String,pub task_id:String,pub agreement_revision:String,
    pub artifact_revision:String,pub reviewer:Reviewer,pub reviewed_on:Date,pub items:Vec<Item>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {
    InvalidAgreement, ScopeMismatch, InvalidSubmission, InvalidReview,
    ReviewerNotIndependent, ReviewerUnconfirmed, InvalidDate,
    DuplicateCriterion, UnknownCriterion, IncompleteReview, MissingExplanation,
    InvalidAppeal, PriorReviewerCannotResolve, InvalidRework, ReworkUnauthorized,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Delivery { Accepted, RevisionProposed, NeedsClarification }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Outcome {
    pub task_id:String,pub agreement_revision:String,pub artifact_revision:String,
    pub review_id:String,pub reviewer_id:String,pub reviewed_on:Date,
    pub delivery:Delivery,pub gaps:Vec<String>,pub uncertain:Vec<String>,
}
fn nonblank(s:&str)->bool{!s.trim().is_empty()}
fn unique_nonblank<'a>(v:impl Iterator<Item=&'a str>)->bool{
    let mut seen=BTreeSet::new();v.into_iter().all(|s|nonblank(s)&&seen.insert(s))
}
/// Read-only review of a specific frozen agreement and submitted version.
/// No fields or methods for wage deductions, capability scores or publication.
pub fn assess(a:&Agreement,s:&Submission,r:&Assessment,as_of:Date)->Result<Outcome,Error>{
    if a.confirmed!=Check::Confirmed || !nonblank(&a.task_id)||!nonblank(&a.revision)
        ||!nonblank(&a.author_id)||a.criteria.is_empty()||a.criteria.iter().any(|c|!nonblank(&c.requirement)){
        return Err(Error::InvalidAgreement);
    }
    if !unique_nonblank(a.criteria.iter().map(|c|c.id.as_str())){return Err(Error::DuplicateCriterion);}
    if s.task_id!=a.task_id||s.agreement_revision!=a.revision||s.author_id!=a.author_id
        ||r.task_id!=a.task_id||r.agreement_revision!=a.revision||r.artifact_revision!=s.artifact_revision{
        return Err(Error::ScopeMismatch);
    }
    if !nonblank(&s.artifact_revision){return Err(Error::InvalidSubmission);}
    if !nonblank(&r.review_id)||!nonblank(&r.reviewer.id){return Err(Error::InvalidReview);}
    if r.reviewer.id==a.author_id{return Err(Error::ReviewerNotIndependent);}
    if [r.reviewer.human,r.reviewer.authorized,r.reviewer.conflict_free].iter().any(|c|*c!=Check::Confirmed){
        return Err(Error::ReviewerUnconfirmed);
    }
    if s.submitted_on>r.reviewed_on||r.reviewed_on>as_of{return Err(Error::InvalidDate);}
    let mut seen=BTreeSet::new();
    let mut gaps=Vec::new();let mut uncertain=Vec::new();
    for item in &r.items{
        if !a.criteria.iter().any(|c|c.id==item.criterion_id){return Err(Error::UnknownCriterion);}
        if !seen.insert(item.criterion_id.as_str()){return Err(Error::DuplicateCriterion);}
        if !nonblank(&item.explanation)||!nonblank(&item.evidence_ref){return Err(Error::MissingExplanation);}
        match item.finding{Finding::Met=>{},Finding::Gap=>gaps.push(item.criterion_id.clone()),Finding::Uncertain=>uncertain.push(item.criterion_id.clone())}
    }
    if seen.len()!=a.criteria.len(){return Err(Error::IncompleteReview);}
    // Unknowns require clarification; do not turn unknown into a defect.
    let delivery=if !uncertain.is_empty(){Delivery::NeedsClarification}
        else if !gaps.is_empty(){Delivery::RevisionProposed}else{Delivery::Accepted};
    Ok(Outcome{task_id:a.task_id.clone(),agreement_revision:a.revision.clone(),artifact_revision:s.artifact_revision.clone(),
        review_id:r.review_id.clone(),reviewer_id:r.reviewer.id.clone(),reviewed_on:r.reviewed_on,delivery,gaps,uncertain})
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Appeal {
    pub appeal_id:String,pub task_id:String,pub original_review_id:String,
    pub author_id:String,pub reason:String,pub filed_on:Date,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AppealOutcome {pub appeal_id:String,pub original:Outcome,pub reconsidered:Outcome}
/// Recompute both decisions against the same agreement and artifact; preserve history.
/// The second reviewer must differ from the first and the author.
pub fn reconsider(a:&Agreement,s:&Submission,prior:&Assessment,appeal:&Appeal,
    second:&Assessment,as_of:Date)->Result<AppealOutcome,Error>{
    let original=assess(a,s,prior,as_of)?;
    if !nonblank(&appeal.appeal_id)||!nonblank(&appeal.reason)||appeal.task_id!=a.task_id
        ||appeal.author_id!=a.author_id||appeal.original_review_id!=prior.review_id
        ||appeal.filed_on<prior.reviewed_on||second.reviewed_on<appeal.filed_on
        ||second.review_id==prior.review_id{return Err(Error::InvalidAppeal);}
    if second.reviewer.id==prior.reviewer.id{return Err(Error::PriorReviewerCannotResolve);}
    let reconsidered=assess(a,s,second,as_of)?;
    Ok(AppealOutcome{appeal_id:appeal.appeal_id.clone(),original,reconsidered})
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReworkRequest {
    pub request_id:String,pub review_id:String,pub task_id:String,pub artifact_revision:String,
    pub criterion_ids:Vec<String>,pub explanation:String,
    pub minutes:u32,pub hourly_rate_fen:u64,pub reserved_fen:u64,
    pub worker_agrees:Check,pub manager_authorizes:Check,pub funding:Check,pub time_available:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReworkProposal {pub request_id:String,pub reservation_fen:u64,pub minutes:u32}
/// A proposal for separately paid correction work, not authorization to compel work.
/// Even if rejected, this function cannot alter any accrued obligation.
pub fn propose_rework(a:&Agreement,s:&Submission,r:&Assessment,q:&ReworkRequest,as_of:Date)
    ->Result<ReworkProposal,Error>{
    let o=assess(a,s,r,as_of)?;
    if o.delivery!=Delivery::RevisionProposed||q.task_id!=o.task_id||q.review_id!=o.review_id
        ||q.artifact_revision!=o.artifact_revision||!nonblank(&q.request_id)||!nonblank(&q.explanation)
        ||q.criterion_ids.is_empty()||!unique_nonblank(q.criterion_ids.iter().map(String::as_str))
        ||q.criterion_ids.iter().any(|id|!o.gaps.contains(id)){return Err(Error::InvalidRework);}
    let reserve=crate::reservation_fen(q.minutes,q.hourly_rate_fen).ok_or(Error::InvalidRework)?;
    if q.reserved_fen<reserve||[q.worker_agrees,q.manager_authorizes,q.funding,q.time_available]
        .iter().any(|c|*c!=Check::Confirmed){return Err(Error::ReworkUnauthorized);}
    Ok(ReworkProposal{request_id:q.request_id.clone(),reservation_fen:q.reserved_fen,minutes:q.minutes})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn date(d:u8)->Date{Date::new(2026,12,d).unwrap()}
    fn agreement()->Agreement{Agreement{task_id:"synthetic-task".into(),revision:"1".into(),author_id:"student".into(),confirmed:Check::Confirmed,
        criteria:vec![Criterion{id:"source".into(),requirement:"Identify official source or document inability to access".into()},
                      Criterion{id:"unknown".into(),requirement:"Distinguish unknown actual receipt".into()}]}}
    fn submission()->Submission{Submission{task_id:"synthetic-task".into(),agreement_revision:"1".into(),artifact_revision:"v1".into(),author_id:"student".into(),submitted_on:date(8)}}
    fn review()->Assessment{Assessment{review_id:"r1".into(),task_id:"synthetic-task".into(),agreement_revision:"1".into(),artifact_revision:"v1".into(),
        reviewer:Reviewer{id:"reviewer".into(),human:Check::Confirmed,authorized:Check::Confirmed,conflict_free:Check::Confirmed},reviewed_on:date(9),
        items:["source","unknown"].into_iter().map(|id|Item{criterion_id:id.into(),finding:Finding::Met,explanation:"documented uncertainty satisfies agreed criterion".into(),evidence_ref:"synthetic-artifact#section".into()}).collect()}}
    fn evaluate(r:&Assessment)->Result<Outcome,Error>{assess(&agreement(),&submission(),r,date(11))}
    fn appeal()->Appeal{Appeal{appeal_id:"a1".into(),task_id:"synthetic-task".into(),original_review_id:"r1".into(),author_id:"student".into(),reason:"Criterion actually satisfied".into(),filed_on:date(10)}}
    fn second()->Assessment{let mut r=review();r.review_id="r2".into();r.reviewer.id="another".into();r.reviewed_on=date(11);r}
    fn gap()->Assessment{let mut r=review();r.items[0].finding=Finding::Gap;r}
    fn rework()->ReworkRequest{ReworkRequest{request_id:"rw1".into(),review_id:"r1".into(),task_id:"synthetic-task".into(),artifact_revision:"v1".into(),criterion_ids:vec!["source".into()],explanation:"check source again".into(),minutes:30,hourly_rate_fen:6000,reserved_fen:3000,worker_agrees:Check::Confirmed,manager_authorizes:Check::Confirmed,funding:Check::Confirmed,time_available:Check::Confirmed}}
    #[test]fn full_delivery_including_documented_unknown(){assert_eq!(evaluate(&review()).unwrap().delivery,Delivery::Accepted);}
    #[test]fn frozen_version(){let mut r=review();r.agreement_revision="2".into();assert_eq!(evaluate(&r),Err(Error::ScopeMismatch));}
    #[test]fn artifact_version(){let mut r=review();r.artifact_revision="v2".into();assert_eq!(evaluate(&r),Err(Error::ScopeMismatch));}
    #[test]fn missing_criterion(){let mut r=review();r.items.pop();assert_eq!(evaluate(&r),Err(Error::IncompleteReview));}
    #[test]fn added_criterion(){let mut r=review();r.items[0].criterion_id="new".into();assert_eq!(evaluate(&r),Err(Error::UnknownCriterion));}
    #[test]fn duplicate_item(){let mut r=review();r.items.push(r.items[0].clone());assert_eq!(evaluate(&r),Err(Error::DuplicateCriterion));}
    #[test]fn duplicate_agreement(){let mut a=agreement();a.criteria.push(a.criteria[0].clone());assert_eq!(assess(&a,&submission(),&review(),date(11)),Err(Error::DuplicateCriterion));}
    #[test]fn human_only(){let mut r=review();r.reviewer.human=Check::Unknown;assert_eq!(evaluate(&r),Err(Error::ReviewerUnconfirmed));}
    #[test]fn no_self_review(){let mut r=review();r.reviewer.id="student".into();assert_eq!(evaluate(&r),Err(Error::ReviewerNotIndependent));}
    #[test]fn conflict_and_authorization(){let mut r=review();r.reviewer.conflict_free=Check::Refuted;assert_eq!(evaluate(&r),Err(Error::ReviewerUnconfirmed));r.reviewer.conflict_free=Check::Confirmed;r.reviewer.authorized=Check::Unknown;assert_eq!(evaluate(&r),Err(Error::ReviewerUnconfirmed));}
    #[test]fn evidence_and_reasons(){let mut r=review();r.items[0].explanation.clear();assert_eq!(evaluate(&r),Err(Error::MissingExplanation));r=review();r.items[1].evidence_ref.clear();assert_eq!(evaluate(&r),Err(Error::MissingExplanation));}
    #[test]fn unknown_not_gap(){let mut r=gap();r.items[1].finding=Finding::Uncertain;assert_eq!(evaluate(&r).unwrap().delivery,Delivery::NeedsClarification);}
    #[test]fn concrete_gap(){let o=evaluate(&gap()).unwrap();assert_eq!(o.delivery,Delivery::RevisionProposed);assert_eq!(o.gaps,vec!["source"]);}
    #[test]fn chronology(){let mut r=review();r.reviewed_on=date(7);assert_eq!(evaluate(&r),Err(Error::InvalidDate));r.reviewed_on=date(12);assert_eq!(evaluate(&r),Err(Error::InvalidDate));}
    #[test]fn independent_appeal_preserves_both(){let o=reconsider(&agreement(),&submission(),&gap(),&appeal(),&second(),date(11)).unwrap();assert_eq!(o.original.delivery,Delivery::RevisionProposed);assert_eq!(o.reconsidered.delivery,Delivery::Accepted);}
    #[test]fn prior_reviewer_cannot_resolve(){let mut r=second();r.reviewer.id="reviewer".into();assert_eq!(reconsider(&agreement(),&submission(),&gap(),&appeal(),&r,date(11)),Err(Error::PriorReviewerCannotResolve));}
    #[test]fn appeal_must_reference_original(){let mut a=appeal();a.original_review_id="wrong".into();assert_eq!(reconsider(&agreement(),&submission(),&gap(),&a,&second(),date(11)),Err(Error::InvalidAppeal));}
    #[test]fn paid_rework_proposal(){let q=propose_rework(&agreement(),&submission(),&gap(),&rework(),date(11)).unwrap();assert_eq!(q.reservation_fen,3000);}
    #[test]fn rework_requires_consent_funding_and_time(){let mut q=rework();q.worker_agrees=Check::Refuted;assert_eq!(propose_rework(&agreement(),&submission(),&gap(),&q,date(11)),Err(Error::ReworkUnauthorized));q=rework();q.reserved_fen=2999;assert_eq!(propose_rework(&agreement(),&submission(),&gap(),&q,date(11)),Err(Error::ReworkUnauthorized));q=rework();q.time_available=Check::Unknown;assert_eq!(propose_rework(&agreement(),&submission(),&gap(),&q,date(11)),Err(Error::ReworkUnauthorized));}
    #[test]fn no_rework_for_new_criteria_or_accepted_work(){let mut q=rework();q.criterion_ids=vec!["new".into()];assert_eq!(propose_rework(&agreement(),&submission(),&gap(),&q,date(11)),Err(Error::InvalidRework));assert_eq!(propose_rework(&agreement(),&submission(),&review(),&rework(),date(11)),Err(Error::InvalidRework));}
}
