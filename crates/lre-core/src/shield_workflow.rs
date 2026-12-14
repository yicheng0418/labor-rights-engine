//! SHIELD-005A: synthetic-only integrated audit and separate opt-in cohort adapter.
//! No authentication, legal conclusions, publication, external actions or real data.
use crate::{shield,penalty,feasibility,cohort};
use crate::shield::Confirmation;
use crate::procedure::Date;
use std::collections::BTreeSet;

pub const METRIC_VERSION:&str="shield-v0.1";
pub const MAX_BATCHES:usize=1000;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Batch {
    pub scope:shield::Scope,pub date:Date,pub model:feasibility::Input,
    /// Independent binding of this exact model to the worker, date and assignment.
    pub assignment_review:Confirmation,
    pub incident_id:Option<String>,pub incident_review:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input {
    pub mode:cohort::Mode,pub penalties:penalty::Input,pub batches:Vec<Batch>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{
    RealDataDisabled,Penalty(penalty::Error),TooManyBatches,
    InvalidBatchIdentity,DuplicateBatch(String),BatchScopeMismatch(String),
    InvalidBatchDate(String),InvalidIncident(String),CohortMismatch,Overflow,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum BatchResult {HeldUnconfirmedAssignment,Invalid(feasibility::Error),Audited(feasibility::Report)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct BatchAudit{pub batch_id:String,pub date:Date,pub result:BatchResult}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct IncidentLead{
    pub batch_id:String,pub penalty_id:String,
    /// Conditional model conflict only; no causal or legal attribution.
    pub necessary_extension_seconds:Option<u64>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Action{
    CheckEarningsAndBasis,CheckDeductionBasis,CheckReceipts,CheckRecordEvidence,
    CheckAdjustments,CheckWorkTimeAndCosts,RequestPenaltyRecords,
    CheckIncidentIdentity,CheckRuleAndNotice,CheckComplaintReview,
    CheckAppealAndRefund,ReviewAssignmentAndTimeBounds,
    ReviewConditionalDeadlineConflict,ReviewLinkedPenalty,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Request{pub action:Action,pub local_ids:Vec<String>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub scope:shield::Scope,pub as_of:Date,pub penalties:penalty::Report,
    pub batches:Vec<BatchAudit>,pub incident_leads:Vec<IncidentLead>,
    pub requests:Vec<Request>,
}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if !source.trim().is_empty())}
fn nonblank(s:&str)->bool{!s.trim().is_empty()}
fn push(v:&mut Vec<Request>,action:Action,mut local_ids:Vec<String>){
    local_ids.sort();local_ids.dedup();
    let r=Request{action,local_ids};if !v.contains(&r){v.push(r);}
}
pub fn audit(i:&Input)->Result<Report,Error>{
    if i.mode!=cohort::Mode::Synthetic{return Err(Error::RealDataDisabled);}
    if i.batches.len()>MAX_BATCHES{return Err(Error::TooManyBatches);}
    let s=&i.penalties.ledger.scope;
    let p=penalty::audit(&i.penalties).map_err(Error::Penalty)?;
    let mut requests=Vec::new();
    for x in &p.ledger.issues{
        use shield::Issue::*;
        let (action,ids)=match x{
            UnknownRuleVersion|UnknownBasis|CommonBasisUnconfirmed|EarningsIncomplete|MissingReviewedDispatch=>(Action::CheckEarningsAndBasis,vec![]),
            DeductionsIncomplete=>(Action::CheckDeductionBasis,vec![]),
            ReceiptsIncomplete|MissingReviewedReceipt=>(Action::CheckReceipts,vec![]),
            UnreviewedEntry(id)=>(Action::CheckRecordEvidence,vec![id.clone()]),
            DeductionNeedsReview(id)=>(Action::CheckDeductionBasis,vec![id.clone()]),
            PaymentNeedsReconciliation(id)=>(Action::CheckReceipts,vec![id.clone()]),
            AdjustmentNeedsReview(id)=>(Action::CheckAdjustments,vec![id.clone()]),
            LaborIncomplete|EconomicBasisUnsupported=>(Action::CheckWorkTimeAndCosts,vec![]),
        };push(&mut requests,action,ids);
    }
    for f in &p.findings{
        use penalty::Code::*;
        let action=match f.code{
            MissingPenaltyDetail|MissingDeductionRecord|DeductionUnreviewed|ReasonMissing=>Action::RequestPenaltyRecords,
            IncidentLinkUnconfirmed|MultipleDeductionsSameIncident|PossibleSharedIncident=>Action::CheckIncidentIdentity,
            RuleVersionUnconfirmed|RuleVersionMismatch|BasisNotDocumented|BasisUnknown|NoticeNotEstablished|NoticeUnknown=>Action::CheckRuleAndNotice,
            ComplaintTypeUnknown|ComplaintNotChecked|ComplaintCheckUnknown=>Action::CheckComplaintReview,
            AppealAccessAbsent|AppealAccessUnknown|AppealStatusUnknown|RefundApprovalUnconfirmed|RefundCoverageIncomplete|RefundUnverified|RefundExceedsDeduction|ApprovedRefundNotFullyRealized|ApprovedRefundExceedsDeduction|UnallocatedAdjustment|RefundBasisUnconfirmed=>Action::CheckAppealAndRefund,
        };
        let ids=f.penalty_ids.iter().chain(&f.ledger_entry_ids).cloned().collect();
        push(&mut requests,action,ids);
    }
    let mut seen=BTreeSet::new();let mut batches=Vec::new();let mut leads=Vec::new();
    for b in &i.batches{
        let id=&b.model.batch_id;
        if !nonblank(id){return Err(Error::InvalidBatchIdentity);}
        if !seen.insert(id.as_str()){return Err(Error::DuplicateBatch(id.clone()));}
        if &b.scope!=s{return Err(Error::BatchScopeMismatch(id.clone()));}
        if b.date<s.period_start||b.date>s.period_end{return Err(Error::InvalidBatchDate(id.clone()));}
        if b.incident_id.as_ref().is_some_and(|x|!nonblank(x))||(b.incident_id.is_none()&&confirmed(&b.incident_review)){
            return Err(Error::InvalidIncident(id.clone()));
        }
        let result=if !confirmed(&b.assignment_review){BatchResult::HeldUnconfirmedAssignment}
            else{match feasibility::audit(&b.model){Ok(r)=>BatchResult::Audited(r),Err(e)=>BatchResult::Invalid(e)}};
        match &result{
            BatchResult::Audited(r) if r.decision==feasibility::Decision::ConditionallyInfeasible=>{
                push(&mut requests,Action::ReviewConditionalDeadlineConflict,vec![id.clone()]);
                if confirmed(&b.incident_review){
                    for q in &i.penalties.penalties{
                        if confirmed(&q.incident_link)&&q.incident_on==b.date&&q.incident_id==b.incident_id{
                            leads.push(IncidentLead{batch_id:id.clone(),penalty_id:q.id.clone(),necessary_extension_seconds:r.necessary_deadline_extension});
                            push(&mut requests,Action::ReviewLinkedPenalty,vec![id.clone(),q.id.clone()]);
                        }
                    }
                }
            }
            BatchResult::Audited(r) if r.decision==feasibility::Decision::ConditionallyFeasible=>{},
            _=>push(&mut requests,Action::ReviewAssignmentAndTimeBounds,vec![id.clone()]),
        }
        batches.push(BatchAudit{batch_id:id.clone(),date:b.date,result});
    }
    Ok(Report{scope:s.clone(),as_of:p.as_of,penalties:p,batches,incident_leads:leads,requests})
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Contribution{
    pub cohort:cohort::Cohort,pub consent:Confirmation,pub withdrawn:bool,
    /// Attest entire worker-period is represented by this single-payer input.
    pub whole_worker_period:Confirmation,
    pub penalty_inventory:Confirmation,pub task_inventory:Confirmation,pub refund_inventory:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ContributionResult{Excluded,IncompleteWorkerPeriod,Row(cohort::WorkerPeriod)}
fn measure<T>(value:T,c:&Confirmation)->cohort::Measure<T>{
    match c{Confirmation::Confirmed{source} if nonblank(source)=>cohort::Measure::Reviewed{value,source:source.clone()},_=>cohort::Measure::Unknown}
}
fn inc(v:&mut u32)->Result<(),Error>{*v=v.checked_add(1).ok_or(Error::Overflow)?;Ok(())}
/// Recompute from inputs, never trust a caller-supplied report or independent totals.
pub fn contribution(i:&Input,c:&Contribution)->Result<ContributionResult,Error>{
    if i.mode!=cohort::Mode::Synthetic{return Err(Error::RealDataDisabled);}
    if c.withdrawn||!confirmed(&c.consent){return Ok(ContributionResult::Excluded);}
    if !confirmed(&c.whole_worker_period){return Ok(ContributionResult::IncompleteWorkerPeriod);}
    let s=&i.penalties.ledger.scope;let co=&c.cohort;
    if co.start!=s.period_start||co.end!=s.period_end||co.region!=s.jurisdiction
        ||co.work_model!="parcel"||co.metric_version!=METRIC_VERSION
        ||s.rule_version.as_deref()!=Some(co.rule_version.as_str())||!nonblank(&co.rule_version){
        return Err(Error::CohortMismatch);
    }
    let r=audit(i)?;
    let l=&i.penalties.ledger;
    let cash_time=match (&l.labor,&r.penalties.ledger.effective_hourly){
        (Some(t),Some(_))=>match (t.actual_minutes,t.own_cost_fen){
            (Some(minutes),Some(own_cost_fen))=>measure(cohort::CashTime{net_received_fen:r.penalties.ledger.receipts.reviewed_fen,own_cost_fen,minutes},&t.reviewed_complete),
            _=>cohort::Measure::Unknown,
        },_=>cohort::Measure::Unknown,
    };
    let mut pc=cohort::PenaltyCounts{positive_net:0,zero_net:0,unknown:0};
    let mut rc=cohort::RefundCounts{unmatched:0,matched:0,unknown:0};
    let mut tc=cohort::TaskCounts{infeasible:0,feasible:0,unknown:0};
    for (line,q) in r.penalties.lines.iter().zip(&i.penalties.penalties){
        match line.net_observed_deduction_fen{Some(x) if x>0=>inc(&mut pc.positive_net)?,Some(0)=>inc(&mut pc.zero_net)?,_=>inc(&mut pc.unknown)?}
        match &q.appeal{
            penalty::Appeal::RefundApproved{..}=>match line.approved_refund_unmatched_fen{
                Some(x) if x>0=>inc(&mut rc.unmatched)?,Some(0)=>inc(&mut rc.matched)?,_=>inc(&mut rc.unknown)?},
            penalty::Appeal::Unknown|penalty::Appeal::Pending=>inc(&mut rc.unknown)?,
            _=>{},
        }
    }
    for f in &r.penalties.findings{
        if f.code==penalty::Code::MissingPenaltyDetail{
            inc(&mut pc.unknown)?;inc(&mut rc.unknown)?;
        }
    }
    for b in &r.batches{
        match &b.result{
            BatchResult::Audited(x)=>match x.decision{
                feasibility::Decision::ConditionallyInfeasible=>inc(&mut tc.infeasible)?,
                feasibility::Decision::ConditionallyFeasible=>inc(&mut tc.feasible)?,
                feasibility::Decision::Undetermined=>inc(&mut tc.unknown)?,
            },_=>inc(&mut tc.unknown)?,
        }
    }
    Ok(ContributionResult::Row(cohort::WorkerPeriod{worker_key:s.worker_id.clone(),cohort:co.clone(),consent:c.consent.clone(),withdrawn:false,
        cash_time,penalties:measure(pc,&c.penalty_inventory),tasks:measure(tc,&c.task_inventory),
        refunds:measure(rc,&c.refund_inventory)}))
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::shield::{Scope,Entry,Kind,Status,Basis,Currency,Coverage,Labor};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic-reviewed".into()}}
    fn s()->Scope{Scope{ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),period_start:d(1),period_end:d(7),
        cycle_id:"week".into(),jurisdiction:"SYNTHETIC".into(),rule_version:Some("r1".into()),currency:Currency::Cny,basis:Basis::Net}}
    fn e(id:&str,kind:Kind,v:i64)->Entry{Entry{id:id.into(),event_id:id.into(),scope:s(),kind,amount_fen:Some(v),
        status:Status::Reviewed,source:"synthetic".into(),recorded_on:d(8)}}
    fn yes()->penalty::Fact{penalty::Fact::Yes{source:"synthetic".into()}}
    fn sample()->Input{
        let b=feasibility::Bound{lower:Some(300),upper:Some(300),review:c()};
        Input{mode:cohort::Mode::Synthetic,penalties:penalty::Input{ledger:shield::Input{scope:s(),as_of:d(14),
            coverage:Coverage{common_basis:c(),earnings:c(),deductions:c(),receipts:c()},
            entries:vec![e("due",Kind::Dispatch,30000),e("ded",Kind::ActualDeduction,5000),e("paid",Kind::Receipt,25000)],
            labor:Some(Labor{scope:s(),actual_minutes:Some(600),own_cost_fen:Some(3000),reviewed_complete:c()})},
            penalties:vec![penalty::Penalty{id:"pen".into(),incident_id:Some("event".into()),incident_link:c(),scope:s(),incident_on:d(3),
                decided_on:d(5),deduction_entry_id:Some("ded".into()),reason:Some("synthetic".into()),
                rule:penalty::Rule{applied_version:Some("p1".into()),applied_review:c(),applicable_version:Some("p1".into()),
                    applicability_review:c(),basis_documented:yes(),notice_before_event:yes()},
                complaint:penalty::Complaint::Complaint,complaint_checked_before_decision:penalty::Fact::Unknown,appeal_access:yes(),
                appeal:penalty::Appeal::RefundApproved{amount_fen:Some(5000),decided_on:d(6),review:c()},refund_coverage:c()}],refunds:vec![]},
            batches:vec![Batch{scope:s(),date:d(3),model:feasibility::Input{batch_id:"batch".into(),deadline:800,
                stops:vec![feasibility::Stop{id:"stop".into(),open:0,close:2000,service:b.clone()}],
                travel:vec![vec![b;3];3],lower_model_review:c(),upper_model_review:c()},
                assignment_review:c(),incident_id:Some("event".into()),incident_review:c()}]}
    }
    fn cfg()->Contribution{Contribution{cohort:cohort::Cohort{region:"SYNTHETIC".into(),work_model:"parcel".into(),
        metric_version:METRIC_VERSION.into(),rule_version:"r1".into(),start:d(1),end:d(7)},consent:c(),withdrawn:false,
        whole_worker_period:c(),penalty_inventory:c(),task_inventory:c(),refund_inventory:c()}}
    fn row(i:&Input,c:&Contribution)->cohort::WorkerPeriod{match contribution(i,c).unwrap(){ContributionResult::Row(r)=>r,_=>panic!("row held")}}
    fn has(r:&Report,a:Action)->bool{r.requests.iter().any(|x|x.action==a)}
    #[test]fn full_chain(){let r=audit(&sample()).unwrap();assert_eq!(r.penalties.ledger.receipts.reviewed_fen,25000);assert_eq!(r.penalties.ledger.reviewed_net_due_fen,None);
        assert_eq!(r.incident_leads[0].necessary_extension_seconds,Some(100));assert!(has(&r,Action::ReviewLinkedPenalty));assert!(has(&r,Action::CheckComplaintReview));assert!(has(&r,Action::CheckAppealAndRefund));}
    #[test]fn independent_cash_time_and_entitlement(){let r=row(&sample(),&cfg());assert!(matches!(r.cash_time,cohort::Measure::Reviewed{value:cohort::CashTime{net_received_fen:25000,own_cost_fen:3000,minutes:600},..}));}
    #[test]fn unconfirmed_link_never_associates(){let mut i=sample();i.batches[0].incident_review=Confirmation::Unknown;assert!(audit(&i).unwrap().incident_leads.is_empty());}
    #[test]fn different_day_no_link(){let mut i=sample();i.batches[0].date=d(4);assert!(audit(&i).unwrap().incident_leads.is_empty());}
    #[test]fn different_incident_no_link(){let mut i=sample();i.batches[0].incident_id=Some("other".into());assert!(audit(&i).unwrap().incident_leads.is_empty());}
    #[test]fn feasible_not_attributed(){let mut i=sample();i.batches[0].model.deadline=900;let r=audit(&i).unwrap();assert!(r.incident_leads.is_empty());assert!(!has(&r,Action::ReviewConditionalDeadlineConflict));}
    #[test]fn unknown_assignment_not_audited(){let mut i=sample();i.batches[0].assignment_review=Confirmation::Unknown;let r=audit(&i).unwrap();assert_eq!(r.batches[0].result,BatchResult::HeldUnconfirmedAssignment);assert!(r.incident_leads.is_empty());}
    #[test]fn malformed_batch_keeps_ledger_and_unknown(){let mut i=sample();i.batches[0].model.travel.clear();let r=audit(&i).unwrap();assert!(matches!(r.batches[0].result,BatchResult::Invalid(_)));assert_eq!(r.penalties.ledger.receipts.reviewed_fen,25000);assert!(matches!(row(&i,&cfg()).tasks,cohort::Measure::Reviewed{value:cohort::TaskCounts{unknown:1,..},..}));}
    #[test]fn duplicate_batch_rejected(){let mut i=sample();i.batches.push(i.batches[0].clone());assert_eq!(audit(&i),Err(Error::DuplicateBatch("batch".into())));}
    #[test]fn cross_scope_rejected(){let mut i=sample();i.batches[0].scope.worker_id="other".into();assert_eq!(audit(&i),Err(Error::BatchScopeMismatch("batch".into())));}
    #[test]fn cross_period_rejected(){let mut i=sample();i.batches[0].date=d(8);assert_eq!(audit(&i),Err(Error::InvalidBatchDate("batch".into())));}
    #[test]fn real_disabled(){let mut i=sample();i.mode=cohort::Mode::Real;assert_eq!(audit(&i),Err(Error::RealDataDisabled));assert_eq!(contribution(&i,&cfg()),Err(Error::RealDataDisabled));}
    #[test]fn local_report_not_conditional_on_research_consent(){let mut c=cfg();c.withdrawn=true;assert_eq!(contribution(&sample(),&c).unwrap(),ContributionResult::Excluded);assert!(audit(&sample()).is_ok());}
    #[test]fn no_consent_no_row(){let mut c=cfg();c.consent=Confirmation::Unknown;assert_eq!(contribution(&sample(),&c).unwrap(),ContributionResult::Excluded);}
    #[test]fn partial_worker_period_held(){let mut c=cfg();c.whole_worker_period=Confirmation::Unknown;assert_eq!(contribution(&sample(),&c).unwrap(),ContributionResult::IncompleteWorkerPeriod);}
    #[test]fn mismatched_cohort_rejected(){let mut c=cfg();c.cohort.rule_version="r2".into();assert_eq!(contribution(&sample(),&c),Err(Error::CohortMismatch));}
    #[test]fn incomplete_inventory_unknown(){let mut c=cfg();c.task_inventory=Confirmation::Unknown;assert_eq!(row(&sample(),&c).tasks,cohort::Measure::Unknown);}
    #[test]fn missing_penalty_detail_unknown(){let mut i=sample();i.penalties.penalties.clear();let r=row(&i,&cfg());assert!(matches!(r.penalties,cohort::Measure::Reviewed{value:cohort::PenaltyCounts{unknown:1,..},..}));assert!(matches!(r.refunds,cohort::Measure::Reviewed{value:cohort::RefundCounts{unknown:1,..},..}));}
    #[test]fn empty_tasks_only_if_complete(){let mut i=sample();i.batches.clear();let mut c=cfg();assert!(matches!(row(&i,&c).tasks,cohort::Measure::Reviewed{value:cohort::TaskCounts{infeasible:0,feasible:0,unknown:0},..}));c.task_inventory=Confirmation::Unknown;assert_eq!(row(&i,&c).tasks,cohort::Measure::Unknown);}
    #[test]fn refund_no_credit_and_no_hourly(){let mut i=sample();i.penalties.ledger.entries.push(e("refund",Kind::Adjustment,2000));i.penalties.refunds.push(penalty::Refund{penalty_id:"pen".into(),adjustment_entry_id:"refund".into(),realized_and_attributed:c()});let r=audit(&i).unwrap();assert_eq!(r.penalties.lines[0].net_observed_deduction_fen,Some(3000));assert_eq!(r.penalties.ledger.receipts.reviewed_fen,25000);assert_eq!(row(&i,&cfg()).cash_time,cohort::Measure::Unknown);}
    #[test]fn unreviewed_earnings_request_record_not_penalty(){let mut i=sample();i.penalties.ledger.entries[0].status=Status::Reported;let r=audit(&i).unwrap();assert!(r.requests.iter().any(|x|x.action==Action::CheckRecordEvidence&&x.local_ids==vec!["due".to_string()]));}
    #[test]fn aggregate_synthetic_adapter_end_to_end(){let mut rows=Vec::new();let c=cfg();for j in 0..20{let mut i=sample();let id=format!("w{j}");i.penalties.ledger.scope.worker_id=id.clone();for e in &mut i.penalties.ledger.entries{e.scope.worker_id=id.clone();}i.penalties.ledger.labor.as_mut().unwrap().scope.worker_id=id.clone();i.penalties.penalties[0].scope.worker_id=id.clone();i.batches[0].scope.worker_id=id;if j>=10{i.batches[0].model.deadline=900;}rows.push(row(&i,&c));}let out=cohort::summarize(&cohort::Input{mode:cohort::Mode::Synthetic,cohort:c.cohort,population_review:Confirmation::Confirmed{source:"synthetic".into()},rows}).unwrap();match out{cohort::Output::Available(a)=>match a.task_exposure{cohort::Output::Available(t)=>assert_eq!(t.known_only,(10,20)),_=>panic!("held metric")},_=>panic!("held cohort")}}
}
