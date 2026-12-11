//! HN-002E scoped remuneration reconciliation, synthetic research only.
//! No payment execution, employment finding, deduction, or legal deadline calculation.
use crate::Check;
use lre_core::procedure::Date;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Scope {
    pub settlement_id:String,pub task_id:String,pub worker_id:String,pub payer_id:String,
    pub agreement_revision:String,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WorkKind { Research, Training, Rework, Other }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Terms {
    pub scope:Scope,pub hourly_rate_fen:u64,pub reserved_fen:u64,
    /// The amount basis (e.g. same net payable basis) must be independently confirmed.
    pub agreement:Check,pub same_amount_basis:Check,
    pub snapshot_complete:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Work {
    pub id:String,pub scope:Scope,pub kind:WorkKind,pub worked_on:Date,pub reported_minutes:u32,
    /// Both fields are externally reviewed; omitted minutes remain pending.
    pub confirmed_minutes:u32,pub disputed_minutes:u32,
    /// Externally determined amount owed; never inferred from acceptance or the budget.
    pub confirmed_due_fen:Option<u64>,pub disputed_claim_fen:Option<u64>,
    pub due_on:Option<Date>,pub evidence_ref:String,pub human_review:Check,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReceiptStatus { ReportedSent, ReceiptConfirmed, Disputed }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Payment {
    /// Unique allocation of one payment to one work line; split transfers need external allocation.
    pub id:String,pub scope:Scope,pub work_id:String,pub amount_fen:u64,pub recorded_on:Date,
    pub status:ReceiptStatus,pub evidence_ref:String,pub independent_verification:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {
    InvalidScope, ScopeMismatch, UnconfirmedTerms, DuplicateId, InvalidWork, InvalidPayment,
    UnknownWork, UnconfirmedWorkReview, UnconfirmedReceipt, InvalidDate, Overflow,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Timing { NotDue, DueToday, PastDue, DateUnknown, Reconciled, AmountUnknown }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Line {
    pub work_id:String,pub reported_minutes:u32,pub confirmed_minutes:u32,pub disputed_minutes:u32,pub pending_minutes:u32,
    /// An indicative arithmetic check only, rounded up per work line.
    pub confirmed_time_estimate_fen:u64,
    pub confirmed_due_fen:Option<u64>,pub disputed_claim_fen:Option<u64>,
    pub confirmed_receipt_fen:u64,pub unverified_payment_fen:u64,
    /// Remaining confirmed obligation not reconciled by verified receipts. Not a legal finding.
    pub unreconciled_fen:Option<u64>,pub excess_receipt_fen:Option<u64>,
    pub timing:Timing,pub amount_estimate_differs:bool,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report {
    pub scope:Scope,pub reserved_fen:u64,pub lines:Vec<Line>,
    pub known_confirmed_due_fen:u64,pub known_disputed_claim_fen:u64,
    pub known_confirmed_receipts_fen:u64,pub known_unverified_payment_fen:u64,
    pub known_unreconciled_fen:u64,pub known_past_due_unreconciled_fen:u64,
    pub known_due_today_unreconciled_fen:u64,pub known_excess_receipts_fen:u64,
    pub confirmed_due_above_reservation_fen:u64,
    pub pending_minutes:u64,pub disputed_minutes:u64,pub unknown_due_lines:u32,
    pub unknown_disputed_amount_lines:u32,pub unknown_due_date_lines:u32,
    pub snapshot_complete_confirmed:bool,
    pub needs_reconciliation:bool,pub stop_new_commitments:bool,
}
fn nonblank(s:&str)->bool{!s.trim().is_empty()}
fn add(a:&mut u64,b:u64)->Result<(),Error>{*a=a.checked_add(b).ok_or(Error::Overflow)?;Ok(())}
fn count(a:&mut u32)->Result<(),Error>{*a=a.checked_add(1).ok_or(Error::Overflow)?;Ok(())}

/// Pure reconciliation of one worker/task/payer/agreement snapshot. External records must
/// already be scoped, authenticated and allocated. No payment or review module is called.
pub fn reconcile(t:&Terms,work:&[Work],payments:&[Payment],as_of:Date)->Result<Report,Error>{
    let s=&t.scope;
    if [&s.settlement_id,&s.task_id,&s.worker_id,&s.payer_id,&s.agreement_revision].iter().any(|v|!nonblank(v))
        ||t.hourly_rate_fen==0{return Err(Error::InvalidScope);}
    if t.agreement!=Check::Confirmed||t.same_amount_basis!=Check::Confirmed{return Err(Error::UnconfirmedTerms);}
    let mut indexed=BTreeMap::new();
    for w in work{
        if &w.scope!=s{return Err(Error::ScopeMismatch);}
        if !nonblank(&w.id)||!nonblank(&w.evidence_ref)||w.reported_minutes==0{return Err(Error::InvalidWork);}
        let classified=w.confirmed_minutes.checked_add(w.disputed_minutes).ok_or(Error::InvalidWork)?;
        if classified>w.reported_minutes{return Err(Error::InvalidWork);}
        if w.worked_on>as_of{return Err(Error::InvalidDate);}
        if (classified>0||w.confirmed_due_fen.is_some()||w.disputed_claim_fen.is_some()||w.due_on.is_some())
            &&w.human_review!=Check::Confirmed{return Err(Error::UnconfirmedWorkReview);}
        if indexed.insert(w.id.as_str(),(0u64,0u64)).is_some(){return Err(Error::DuplicateId);}
    }
    let mut ids=BTreeSet::new();
    for p in payments{
        if &p.scope!=s{return Err(Error::ScopeMismatch);}
        if !nonblank(&p.id)||!nonblank(&p.evidence_ref)||p.amount_fen==0{return Err(Error::InvalidPayment);}
        if !ids.insert(p.id.as_str()){return Err(Error::DuplicateId);}
        if p.recorded_on>as_of{return Err(Error::InvalidDate);}
        let totals=indexed.get_mut(p.work_id.as_str()).ok_or(Error::UnknownWork)?;
        if p.status==ReceiptStatus::ReceiptConfirmed{
            if p.independent_verification!=Check::Confirmed{return Err(Error::UnconfirmedReceipt);}
            add(&mut totals.0,p.amount_fen)?;
        }else{add(&mut totals.1,p.amount_fen)?;}
    }
    let mut report=Report{scope:s.clone(),reserved_fen:t.reserved_fen,lines:vec![],
        known_confirmed_due_fen:0,known_disputed_claim_fen:0,known_confirmed_receipts_fen:0,known_unverified_payment_fen:0,
        known_unreconciled_fen:0,known_past_due_unreconciled_fen:0,known_due_today_unreconciled_fen:0,
        known_excess_receipts_fen:0,confirmed_due_above_reservation_fen:0,pending_minutes:0,disputed_minutes:0,
        unknown_due_lines:0,unknown_disputed_amount_lines:0,unknown_due_date_lines:0,
        snapshot_complete_confirmed:t.snapshot_complete==Check::Confirmed,
        needs_reconciliation:t.snapshot_complete!=Check::Confirmed||work.is_empty(),stop_new_commitments:false};
    for w in work{
        let (received,unverified)=indexed[w.id.as_str()];
        let pending=w.reported_minutes-w.confirmed_minutes-w.disputed_minutes;
        let estimate=if w.confirmed_minutes==0{0}else{crate::reservation_fen(w.confirmed_minutes,t.hourly_rate_fen).ok_or(Error::Overflow)?};
        let difference=w.confirmed_due_fen.is_some_and(|n|n!=estimate);
        add(&mut report.pending_minutes,u64::from(pending))?;
        add(&mut report.disputed_minutes,u64::from(w.disputed_minutes))?;
        add(&mut report.known_confirmed_receipts_fen,received)?;
        add(&mut report.known_unverified_payment_fen,unverified)?;
        match w.disputed_claim_fen{
            Some(n)=>add(&mut report.known_disputed_claim_fen,n)?,
            None if w.disputed_minutes>0=>count(&mut report.unknown_disputed_amount_lines)?,
            None=>{},
        }
        let (unreconciled,excess,timing)=match w.confirmed_due_fen{
            None=>{count(&mut report.unknown_due_lines)?;(None,None,Timing::AmountUnknown)},
            Some(due)=>{
                add(&mut report.known_confirmed_due_fen,due)?;
                let remaining=due.saturating_sub(received);
                let extra=received.saturating_sub(due);
                add(&mut report.known_unreconciled_fen,remaining)?;
                add(&mut report.known_excess_receipts_fen,extra)?;
                let timing=if remaining==0{Timing::Reconciled}else{match w.due_on{
                    None=>{count(&mut report.unknown_due_date_lines)?;Timing::DateUnknown},
                    Some(d) if d<as_of=>{add(&mut report.known_past_due_unreconciled_fen,remaining)?;Timing::PastDue},
                    Some(d) if d==as_of=>{add(&mut report.known_due_today_unreconciled_fen,remaining)?;Timing::DueToday},
                    Some(_)=>Timing::NotDue,
                }};
                (Some(remaining),Some(extra),timing)
            }
        };
        report.needs_reconciliation|=pending>0||w.disputed_minutes>0||w.disputed_claim_fen.is_some_and(|n|n>0)
            ||unverified>0||difference||unreconciled.is_none()||excess.is_some_and(|n|n>0)
            ||timing==Timing::DateUnknown||unreconciled.is_some_and(|n|n>0);
        report.lines.push(Line{work_id:w.id.clone(),reported_minutes:w.reported_minutes,confirmed_minutes:w.confirmed_minutes,
            disputed_minutes:w.disputed_minutes,pending_minutes:pending,confirmed_time_estimate_fen:estimate,
            confirmed_due_fen:w.confirmed_due_fen,disputed_claim_fen:w.disputed_claim_fen,
            confirmed_receipt_fen:received,unverified_payment_fen:unverified,unreconciled_fen:unreconciled,excess_receipt_fen:excess,
            timing,amount_estimate_differs:difference});
    }
    report.confirmed_due_above_reservation_fen=report.known_confirmed_due_fen.saturating_sub(t.reserved_fen);
    // Conservative operational warning, never a cap on accrued obligations or a payment hold.
    report.stop_new_commitments=!report.snapshot_complete_confirmed||work.is_empty()||report.confirmed_due_above_reservation_fen>0||report.known_past_due_unreconciled_fen>0
        ||report.known_due_today_unreconciled_fen>0||report.unknown_due_lines>0||report.unknown_due_date_lines>0;
    Ok(report)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn terms()->Terms{Terms{scope:Scope{settlement_id:"s".into(),task_id:"t".into(),worker_id:"w".into(),payer_id:"p".into(),agreement_revision:"1".into()},
        hourly_rate_fen:6000,reserved_fen:9000,agreement:Check::Confirmed,same_amount_basis:Check::Confirmed,snapshot_complete:Check::Confirmed}}
    fn work()->Work{Work{id:"w1".into(),scope:terms().scope,kind:WorkKind::Research,worked_on:d(1),reported_minutes:90,confirmed_minutes:60,disputed_minutes:30,
        confirmed_due_fen:Some(6000),disputed_claim_fen:Some(3000),due_on:Some(d(5)),evidence_ref:"synthetic-work".into(),human_review:Check::Confirmed}}
    fn payment()->Payment{Payment{id:"p1".into(),scope:terms().scope,work_id:"w1".into(),amount_fen:2000,recorded_on:d(4),status:ReceiptStatus::ReceiptConfirmed,
        evidence_ref:"synthetic-receipt".into(),independent_verification:Check::Confirmed}}
    fn run(w:&[Work],p:&[Payment])->Report{reconcile(&terms(),w,p,d(11)).unwrap()}
    #[test]fn partial_dispute_does_not_block_confirmed_amount(){let r=run(&[work()],&[payment()]);assert_eq!(r.known_unreconciled_fen,4000);assert_eq!(r.known_disputed_claim_fen,3000);assert_eq!(r.known_past_due_unreconciled_fen,4000);}
    #[test]fn disputed_amount_unknown(){let mut w=work();w.disputed_claim_fen=None;let r=run(&[w],&[]);assert_eq!(r.unknown_disputed_amount_lines,1);assert_eq!(r.known_unreconciled_fen,6000);}
    #[test]fn pending_minutes_are_not_zero_or_disputed(){let mut w=work();w.disputed_minutes=0;w.disputed_claim_fen=None;let r=run(&[w],&[]);assert_eq!(r.pending_minutes,30);assert_eq!(r.disputed_minutes,0);}
    #[test]fn reported_sent_is_not_received(){let mut p=payment();p.status=ReceiptStatus::ReportedSent;let r=run(&[work()],&[p]);assert_eq!(r.known_confirmed_receipts_fen,0);assert_eq!(r.known_unverified_payment_fen,2000);assert_eq!(r.known_unreconciled_fen,6000);}
    #[test]fn disputed_receipt_not_credited(){let mut p=payment();p.status=ReceiptStatus::Disputed;assert_eq!(run(&[work()],&[p]).known_unreconciled_fen,6000);}
    #[test]fn unknown_due_not_zero(){let mut w=work();w.confirmed_due_fen=None;let r=run(&[w],&[payment()]);assert_eq!(r.unknown_due_lines,1);assert_eq!(r.lines[0].unreconciled_fen,None);assert_eq!(r.lines[0].excess_receipt_fen,None);}
    #[test]fn explicit_zero_due_distinguished(){let mut w=work();w.confirmed_due_fen=Some(0);let r=run(&[w],&[]);assert_eq!(r.unknown_due_lines,0);assert_eq!(r.lines[0].unreconciled_fen,Some(0));assert!(r.lines[0].amount_estimate_differs);}
    #[test]fn reservation_never_caps_due(){let mut t=terms();t.reserved_fen=1000;let r=reconcile(&t,&[work()],&[],d(11)).unwrap();assert_eq!(r.known_confirmed_due_fen,6000);assert_eq!(r.confirmed_due_above_reservation_fen,5000);assert!(r.stop_new_commitments);}
    #[test]fn training_and_rework_independent(){let mut w=work();w.kind=WorkKind::Training;let mut z=w.clone();z.id="w2".into();z.kind=WorkKind::Rework;assert_eq!(run(&[w,z],&[]).known_confirmed_due_fen,12000);}
    #[test]fn excess_no_cross_line_offset(){let mut p=payment();p.amount_fen=8000;let mut w=work();w.id="w2".into();let r=run(&[work(),w],&[p]);assert_eq!(r.known_excess_receipts_fen,2000);assert_eq!(r.known_unreconciled_fen,6000);}
    #[test]fn due_today_not_past_due(){let mut w=work();w.due_on=Some(d(11));let r=run(&[w],&[]);assert_eq!(r.known_due_today_unreconciled_fen,6000);assert_eq!(r.known_past_due_unreconciled_fen,0);}
    #[test]fn not_due_and_unknown_due_date(){let mut w=work();w.due_on=Some(d(12));assert_eq!(run(&[w.clone()],&[]).lines[0].timing,Timing::NotDue);w.due_on=None;assert_eq!(run(&[w],&[]).unknown_due_date_lines,1);}
    #[test]fn full_receipt_not_dispute_resolution(){let mut p=payment();p.amount_fen=6000;let r=run(&[work()],&[p]);assert_eq!(r.lines[0].timing,Timing::Reconciled);assert_eq!(r.known_disputed_claim_fen,3000);assert!(r.needs_reconciliation);}
    #[test]fn duplicate_payment_and_work_rejected(){let p=payment();let w=work();assert_eq!(reconcile(&terms(),&[w.clone()],&[p.clone(),p],d(11)),Err(Error::DuplicateId));assert_eq!(reconcile(&terms(),&[w.clone(),w],&[],d(11)),Err(Error::DuplicateId));}
    #[test]fn unmatched_payment_rejected(){let mut p=payment();p.work_id="other".into();assert_eq!(reconcile(&terms(),&[work()],&[p],d(11)),Err(Error::UnknownWork));}
    #[test]fn unconfirmed_receipt_rejected(){let mut p=payment();p.independent_verification=Check::Unknown;assert_eq!(reconcile(&terms(),&[work()],&[p],d(11)),Err(Error::UnconfirmedReceipt));}
    #[test]fn unreviewed_due_rejected(){let mut w=work();w.human_review=Check::Unknown;assert_eq!(reconcile(&terms(),&[w],&[],d(11)),Err(Error::UnconfirmedWorkReview));}
    #[test]fn scope_and_basis(){let mut t=terms();t.same_amount_basis=Check::Unknown;assert_eq!(reconcile(&t,&[work()],&[],d(11)),Err(Error::UnconfirmedTerms));t=terms();t.scope.worker_id.clear();assert_eq!(reconcile(&t,&[work()],&[],d(11)),Err(Error::InvalidScope));}
    #[test]fn invalid_minutes_and_future(){let mut w=work();w.disputed_minutes=31;assert_eq!(reconcile(&terms(),&[w],&[],d(11)),Err(Error::InvalidWork));w=work();w.worked_on=d(12);assert_eq!(reconcile(&terms(),&[w],&[],d(11)),Err(Error::InvalidDate));}
    #[test]fn checked_overflow(){let mut w=work();w.confirmed_due_fen=Some(u64::MAX);let mut z=work();z.id="w2".into();assert_eq!(reconcile(&terms(),&[w,z],&[],d(11)),Err(Error::Overflow));}
    #[test]fn estimate_not_overwrite_external_due(){let mut w=work();w.confirmed_due_fen=Some(6500);let r=run(&[w],&[]);assert_eq!(r.lines[0].confirmed_time_estimate_fen,6000);assert_eq!(r.known_confirmed_due_fen,6500);assert!(r.lines[0].amount_estimate_differs);}
    #[test]fn empty_snapshot_not_full_payment_claim(){let r=run(&[],&[]);assert!(r.lines.is_empty());assert_eq!(r.known_confirmed_due_fen,0);assert!(r.needs_reconciliation);assert!(r.stop_new_commitments);}
    #[test]fn cross_scope_records_rejected(){let mut w=work();w.scope.worker_id="other".into();assert_eq!(reconcile(&terms(),&[w],&[],d(11)),Err(Error::ScopeMismatch));let mut p=payment();p.scope.payer_id="other".into();assert_eq!(reconcile(&terms(),&[work()],&[p],d(11)),Err(Error::ScopeMismatch));}
    #[test]fn incomplete_snapshot_keeps_known_amount(){let mut t=terms();t.snapshot_complete=Check::Unknown;let r=reconcile(&t,&[work()],&[payment()],d(11)).unwrap();assert_eq!(r.known_unreconciled_fen,4000);assert!(!r.snapshot_complete_confirmed);assert!(r.stop_new_commitments);}
}
