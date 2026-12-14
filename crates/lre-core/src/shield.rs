//! SHIELD-001: single-worker, single-payer express delivery research ledger.
//! Reviewed markers and coverage are external attestations, not authenticated proof.
//! No inference of employment, legality, due dates, or legal entitlement.
use crate::{reconcile, Entry as CoreEntry, Evidence, Kind as CoreKind, Ledger as CoreLedger};
use crate::procedure::Date;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Currency { Cny, Other, Unknown }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Basis { Gross, Net, Unknown }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Scope {
    pub ledger_id:String, pub worker_id:String, pub payer_id:String,
    pub period_start:Date, pub period_end:Date, pub cycle_id:String,
    pub jurisdiction:String, pub rule_version:Option<String>,
    pub currency:Currency, pub basis:Basis,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Confirmation { Confirmed{source:String}, Unknown, Refuted }
impl Confirmation {
    fn confirmed(&self)->bool {matches!(self,Self::Confirmed{source} if !source.trim().is_empty())}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status { Reviewed, Reported, Disputed, Unknown }
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Kind { Dispatch, Bonus, ActualDeduction, ReviewedDeduction, ClaimedPayment, Receipt, Adjustment }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Entry {
    pub id:String, pub event_id:String, pub scope:Scope, pub kind:Kind,
    pub amount_fen:Option<i64>, pub status:Status, pub source:String,
    /// Record/observation date, not a statutory payment deadline.
    pub recorded_on:Date,
}
impl Entry {
    fn reviewed(&self)->Option<i64> {
        if self.status==Status::Reviewed && !self.source.trim().is_empty(){self.amount_fen}else{None}
    }
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Coverage {
    pub common_basis:Confirmation, pub earnings:Confirmation,
    pub deductions:Confirmation, pub receipts:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Labor {
    pub scope:Scope, pub actual_minutes:Option<u32>, pub own_cost_fen:Option<i64>,
    /// Completeness and independent review of time, cost and their matching period.
    pub reviewed_complete:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input {
    pub scope:Scope,pub as_of:Date,pub coverage:Coverage,pub entries:Vec<Entry>,
    pub labor:Option<Labor>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {
    InvalidScope, UnsupportedCurrency, ScopeMismatch(String), InvalidEntry(String),
    DuplicateId(String), DuplicateEventKind(String,Kind),
    InvalidDeductionReview(String), InvalidLabor, Overflow, Core(crate::Error),
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Issue {
    UnknownRuleVersion, UnknownBasis, CommonBasisUnconfirmed,
    EarningsIncomplete, DeductionsIncomplete, ReceiptsIncomplete,
    MissingReviewedDispatch, MissingReviewedReceipt, UnreviewedEntry(String),
    DeductionNeedsReview(String), PaymentNeedsReconciliation(String),
    AdjustmentNeedsReview(String), LaborIncomplete, EconomicBasisUnsupported,
}
#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Subtotal {
    /// Verified partial subtotal; absence of records does not prove a zero obligation.
    pub reviewed_fen:i64, pub reviewed_count:usize,
    /// Reported/disputed amounts are separate and never added to reviewed_fen.
    pub unreviewed_known_fen:i64, pub unreviewed_count:usize, pub unknown_amount_count:usize,
}
impl Subtotal {
    fn add(&mut self,e:&Entry)->Result<(),Error>{
        if let Some(v)=e.reviewed(){
            self.reviewed_fen=self.reviewed_fen.checked_add(v).ok_or(Error::Overflow)?;
            self.reviewed_count+=1;
        }else{
            self.unreviewed_count+=1;
            if let Some(v)=e.amount_fen{
                self.unreviewed_known_fen=self.unreviewed_known_fen.checked_add(v).ok_or(Error::Overflow)?;
            }else{self.unknown_amount_count+=1;}
        }
        Ok(())
    }
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct EffectiveHourly {
    /// Exact rational amount in fen/hour: numerator / denominator.
    pub numerator:i128,pub denominator:u32,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report {
    pub dispatch:Subtotal,pub bonus:Subtotal,pub actual_deductions:Subtotal,
    pub reviewed_deductions:Subtotal,pub claims:Subtotal,pub receipts:Subtotal,pub adjustments:Subtotal,
    /// Claimed-payment amount with no matching reviewed receipt; partial only.
    pub unmatched_claim_known_fen:i64,
    pub unmatched_claim_ids:Vec<String>,
    /// Arithmetic conditional on reviewed inputs, not a legal judgment.
    pub reviewed_net_due_fen:Option<i64>,
    /// Due minus verified receipt subtotal. May include unsettled/unverified transfers.
    /// Not a finding of unpaid or overdue remuneration.
    pub difference_to_reviewed_receipts_fen:Option<i64>,
    /// Only when all relevant completeness and review gates pass; may be negative.
    pub reconciled_difference_fen:Option<i64>,
    pub effective_hourly:Option<EffectiveHourly>,
    pub issues:Vec<Issue>,pub trace:Vec<Entry>,
}
fn nonblank(s:&str)->bool{!s.trim().is_empty()}
pub fn assess(i:&Input)->Result<Report,Error>{
    let s=&i.scope;
    if ![&s.ledger_id,&s.worker_id,&s.payer_id,&s.cycle_id,&s.jurisdiction].iter().all(|v|nonblank(v))
        ||s.period_start>s.period_end||s.period_end>i.as_of{
        return Err(Error::InvalidScope);
    }
    if s.currency!=Currency::Cny{return Err(Error::UnsupportedCurrency);}
    let mut issues=Vec::new();
    let rule_known=s.rule_version.as_ref().is_some_and(|v|nonblank(v));
    let basis_known=s.basis!=Basis::Unknown;
    let common=i.coverage.common_basis.confirmed();
    if !rule_known{issues.push(Issue::UnknownRuleVersion);}
    if !basis_known{issues.push(Issue::UnknownBasis);}
    if !common{issues.push(Issue::CommonBasisUnconfirmed);}
    if !i.coverage.earnings.confirmed(){issues.push(Issue::EarningsIncomplete);}
    if !i.coverage.deductions.confirmed(){issues.push(Issue::DeductionsIncomplete);}
    if !i.coverage.receipts.confirmed(){issues.push(Issue::ReceiptsIncomplete);}
    let mut totals:BTreeMap<Kind,Subtotal>=BTreeMap::new();
    let mut ids=BTreeSet::new();
    let mut events:BTreeMap<(&str,Kind),&Entry>=BTreeMap::new();
    for e in &i.entries{
        if &e.scope!=s{return Err(Error::ScopeMismatch(e.id.clone()));}
        if !nonblank(&e.id)||!nonblank(&e.event_id)||e.recorded_on<s.period_start||e.recorded_on>i.as_of
            ||e.amount_fen.is_some_and(|v|v<0)
            ||(e.status==Status::Reviewed&&e.reviewed().is_none())
            ||(e.status==Status::Unknown&&e.amount_fen.is_some()){
            return Err(Error::InvalidEntry(e.id.clone()));
        }
        if !ids.insert(e.id.as_str()){return Err(Error::DuplicateId(e.id.clone()));}
        if events.insert((e.event_id.as_str(),e.kind),e).is_some(){
            return Err(Error::DuplicateEventKind(e.event_id.clone(),e.kind));
        }
        totals.entry(e.kind).or_default().add(e)?;
        if e.reviewed().is_none()&&e.kind!=Kind::ClaimedPayment{
            issues.push(Issue::UnreviewedEntry(e.id.clone()));
        }
    }
    let mut deduction_resolved=true;
    let mut adjustments_clear=true;
    let mut unmatched_claim_known_fen=0_i64;
    let mut unmatched_claim_ids=Vec::new();
    for e in &i.entries{
        let at=|kind|events.get(&(e.event_id.as_str(),kind)).copied();
        match e.kind {
            Kind::ActualDeduction=>{
                let resolved=match (e.reviewed(),at(Kind::ReviewedDeduction).and_then(Entry::reviewed)){
                    (Some(actual),Some(allowed)) if allowed<=actual=>true,_=>false
                };
                if !resolved{deduction_resolved=false;issues.push(Issue::DeductionNeedsReview(e.id.clone()));}
            }
            Kind::ReviewedDeduction=>{
                let actual=at(Kind::ActualDeduction).ok_or_else(||Error::InvalidDeductionReview(e.id.clone()))?;
                if let (Some(a),Some(b))=(actual.amount_fen,e.amount_fen){
                    if b>a{return Err(Error::InvalidDeductionReview(e.id.clone()));}
                }
            }
            Kind::ClaimedPayment=>{
                // Same event and amount, actual reviewed receipt. A disputed claim
                // requires separate reconciliation even if its amount matches.
                let matched=e.status!=Status::Disputed&&e.amount_fen.is_some()
                    &&e.amount_fen==at(Kind::Receipt).and_then(Entry::reviewed);
                if !matched{
                    unmatched_claim_ids.push(e.id.clone());
                    if let Some(v)=e.amount_fen{
                        unmatched_claim_known_fen=unmatched_claim_known_fen.checked_add(v).ok_or(Error::Overflow)?;
                    }
                    issues.push(Issue::PaymentNeedsReconciliation(e.id.clone()));
                }
            }
            Kind::Adjustment=>{
                // Refunds/reversals and other adjustments have no arithmetic
                // effect in v0.1; stop final calculation until normalized.
                adjustments_clear=false;issues.push(Issue::AdjustmentNeedsReview(e.id.clone()));
            }
            _=>{}
        }
    }
    let mut get=|k|totals.remove(&k).unwrap_or_default();
    let dispatch=get(Kind::Dispatch);let bonus=get(Kind::Bonus);
    let actual_deductions=get(Kind::ActualDeduction);let reviewed_deductions=get(Kind::ReviewedDeduction);
    let claims=get(Kind::ClaimedPayment);let receipts=get(Kind::Receipt);let adjustments=get(Kind::Adjustment);
    if dispatch.reviewed_count==0{issues.push(Issue::MissingReviewedDispatch);}
    if receipts.reviewed_count==0{issues.push(Issue::MissingReviewedReceipt);}
    let due_ready=rule_known&&basis_known&&common&&adjustments_clear
        &&i.coverage.earnings.confirmed()&&i.coverage.deductions.confirmed()
        &&dispatch.reviewed_count>0&&dispatch.unreviewed_count==0&&bonus.unreviewed_count==0
        &&actual_deductions.unreviewed_count==0&&reviewed_deductions.unreviewed_count==0&&deduction_resolved;
    let paid_ready=basis_known&&common&&adjustments_clear&&i.coverage.receipts.confirmed()
        &&receipts.reviewed_count>0&&receipts.unreviewed_count==0&&unmatched_claim_ids.is_empty();
    let mut reviewed_net_due_fen=None;
    let mut difference_to_reviewed_receipts_fen=None;
    let mut reconciled_difference_fen=None;
    if due_ready{
        let entries=i.entries.iter().filter_map(|e|{
            let kind=match e.kind{
                Kind::Dispatch|Kind::Bonus=>CoreKind::Due,
                Kind::ReviewedDeduction=>CoreKind::LawfulDeduction,
                Kind::Receipt=>CoreKind::Payment,_=>return None
            };
            let fen=e.reviewed()?;
            Some(CoreEntry{id:e.id.clone(),kind,fen,evidence:Evidence::Verified,source:e.source.clone()})
        }).collect();
        // Reuse the core's checked arithmetic and full-deduction invariant.
        let core=reconcile(&CoreLedger{scope:s.ledger_id.clone(),completeness_confirmed:true,entries}).map_err(Error::Core)?;
        let due=core.verified_due_fen.checked_sub(core.verified_deductions_fen).ok_or(Error::Overflow)?;
        reviewed_net_due_fen=Some(due);
        if receipts.reviewed_count>0{difference_to_reviewed_receipts_fen=Some(core.partial_difference_fen);}
        if paid_ready{reconciled_difference_fen=core.final_difference_fen;}
    }
    let mut effective_hourly=None;
    if let Some(l)=&i.labor{
        if &l.scope!=s{return Err(Error::ScopeMismatch("labor".into()));}
        if l.own_cost_fen.is_some_and(|c|c<0){return Err(Error::InvalidLabor);}
        // Economic cash yield requires net cash receipts, not gross payroll.
        if s.basis!=Basis::Net{issues.push(Issue::EconomicBasisUnsupported);}
        else if let (true,true,Some(m),Some(c))=(paid_ready,l.reviewed_complete.confirmed(),l.actual_minutes,l.own_cost_fen){
            if m>0{effective_hourly=Some(EffectiveHourly{
                numerator:(i128::from(receipts.reviewed_fen)-i128::from(c))*60,denominator:m});
            }else{issues.push(Issue::LaborIncomplete);}
        }else{issues.push(Issue::LaborIncomplete);}
    }
    Ok(Report{dispatch,bonus,actual_deductions,reviewed_deductions,claims,receipts,adjustments,
        unmatched_claim_known_fen,unmatched_claim_ids,reviewed_net_due_fen,difference_to_reviewed_receipts_fen,
        reconciled_difference_fen,effective_hourly,issues,trace:i.entries.clone()})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic-review".into()}}
    fn scope()->Scope{Scope{ledger_id:"ledger".into(),worker_id:"worker".into(),payer_id:"payer".into(),
        period_start:d(1),period_end:d(7),cycle_id:"weekly".into(),jurisdiction:"SYNTHETIC".into(),
        rule_version:Some("v1".into()),currency:Currency::Cny,basis:Basis::Net}}
    fn e(id:&str,event:&str,kind:Kind,amount:i64)->Entry{Entry{id:id.into(),event_id:event.into(),scope:scope(),
        kind,amount_fen:Some(amount),status:Status::Reviewed,source:"synthetic".into(),recorded_on:d(8)}}
    fn sample()->Input{Input{scope:scope(),as_of:d(14),coverage:Coverage{common_basis:c(),earnings:c(),deductions:c(),receipts:c()},
        entries:vec![e("w","w",Kind::Dispatch,30000),e("b","b",Kind::Bonus,2000),
            e("a","a",Kind::ActualDeduction,1000),e("v","a",Kind::ReviewedDeduction,1000),
            e("r","r",Kind::Receipt,28000)],labor:None}}
    #[test]fn reconciles_complete(){let r=assess(&sample()).unwrap();assert_eq!(r.reviewed_net_due_fen,Some(31000));assert_eq!(r.reconciled_difference_fen,Some(3000));}
    #[test]fn actual_deduction_not_legal(){let mut i=sample();i.entries.remove(3);let r=assess(&i).unwrap();assert_eq!(r.actual_deductions.reviewed_fen,1000);assert_eq!(r.reviewed_net_due_fen,None);assert!(r.issues.contains(&Issue::DeductionNeedsReview("a".into())));}
    #[test]fn externally_reviewed_zero_deduction(){let mut i=sample();i.entries[3].amount_fen=Some(0);assert_eq!(assess(&i).unwrap().reviewed_net_due_fen,Some(32000));}
    #[test]fn unreviewed_deduction_disposition(){let mut i=sample();i.entries[3].status=Status::Reported;assert_eq!(assess(&i).unwrap().reviewed_net_due_fen,None);}
    #[test]fn claimed_not_received(){let mut i=sample();let mut x=e("p","p",Kind::ClaimedPayment,3000);x.status=Status::Reported;i.entries.push(x);let r=assess(&i).unwrap();assert_eq!(r.unmatched_claim_known_fen,3000);assert_eq!(r.difference_to_reviewed_receipts_fen,Some(3000));assert_eq!(r.reconciled_difference_fen,None);}
    #[test]fn matching_claim_and_receipt_not_double_counted(){let mut i=sample();let mut x=e("p","r",Kind::ClaimedPayment,28000);x.status=Status::Reported;i.entries.push(x);let r=assess(&i).unwrap();assert_eq!(r.receipts.reviewed_fen,28000);assert_eq!(r.unmatched_claim_known_fen,0);assert_eq!(r.reconciled_difference_fen,Some(3000));}
    #[test]fn disputed_claim_not_resolved_by_matching_amount(){let mut i=sample();let mut x=e("p","r",Kind::ClaimedPayment,28000);x.status=Status::Disputed;i.entries.push(x);assert_eq!(assess(&i).unwrap().reconciled_difference_fen,None);}
    #[test]fn duplicate_id(){let mut i=sample();i.entries.push(i.entries[0].clone());assert_eq!(assess(&i),Err(Error::DuplicateId("w".into())));}
    #[test]fn duplicate_event_kind_new_id(){let mut i=sample();let mut x=i.entries[4].clone();x.id="another".into();i.entries.push(x);assert_eq!(assess(&i),Err(Error::DuplicateEventKind("r".into(),Kind::Receipt)));}
    #[test]fn different_payer_or_period_or_basis_rejected(){for j in 0..3{let mut i=sample();match j{0=>i.entries[0].scope.payer_id="other".into(),1=>i.entries[0].scope.period_end=d(6),_=>i.entries[0].scope.basis=Basis::Gross};assert_eq!(assess(&i),Err(Error::ScopeMismatch("w".into())));}}
    #[test]fn missing_rule_or_basis_abstains(){for j in 0..3{let mut i=sample();match j{0=>i.scope.rule_version=None,1=>i.scope.basis=Basis::Unknown,_=>i.coverage.common_basis=Confirmation::Unknown};for e in &mut i.entries{e.scope=i.scope.clone();}assert_eq!(assess(&i).unwrap().reviewed_net_due_fen,None);}}
    #[test]fn missing_receipt_is_not_zero(){let mut i=sample();i.entries.pop();let r=assess(&i).unwrap();assert_eq!(r.reviewed_net_due_fen,Some(31000));assert_eq!(r.difference_to_reviewed_receipts_fen,None);assert_eq!(r.reconciled_difference_fen,None);}
    #[test]fn explicit_zero_receipt(){let mut i=sample();i.entries[4].amount_fen=Some(0);assert_eq!(assess(&i).unwrap().reconciled_difference_fen,Some(31000));}
    #[test]fn empty_ledger_abstains(){let mut i=sample();i.entries.clear();let r=assess(&i).unwrap();assert_eq!(r.reviewed_net_due_fen,None);assert_eq!(r.reconciled_difference_fen,None);}
    #[test]fn incomplete_earnings_and_receipts(){let mut i=sample();i.coverage.earnings=Confirmation::Unknown;assert_eq!(assess(&i).unwrap().reviewed_net_due_fen,None);i.coverage.earnings=c();i.coverage.receipts=Confirmation::Unknown;let r=assess(&i).unwrap();assert_eq!(r.difference_to_reviewed_receipts_fen,Some(3000));assert_eq!(r.reconciled_difference_fen,None);}
    #[test]fn missing_amount_not_zero(){let mut i=sample();i.entries[1].status=Status::Unknown;i.entries[1].amount_fen=None;let r=assess(&i).unwrap();assert_eq!(r.bonus.unknown_amount_count,1);assert_eq!(r.reviewed_net_due_fen,None);}
    #[test]fn deduction_cannot_exceed_actual(){let mut i=sample();i.entries[3].amount_fen=Some(1001);assert_eq!(assess(&i),Err(Error::InvalidDeductionReview("v".into())));}
    #[test]fn orphan_deduction_review(){let mut i=sample();i.entries.remove(2);assert_eq!(assess(&i),Err(Error::InvalidDeductionReview("v".into())));}
    #[test]fn adjustment_abstains_without_double_counting(){let mut i=sample();i.entries.push(e("refund","a",Kind::Adjustment,1000));let r=assess(&i).unwrap();assert_eq!(r.adjustments.reviewed_fen,1000);assert_eq!(r.receipts.reviewed_fen,28000);assert_eq!(r.reconciled_difference_fen,None);}
    #[test]fn negative_and_unreviewed_evidence_rejected(){let mut i=sample();i.entries[0].amount_fen=Some(-1);assert_eq!(assess(&i),Err(Error::InvalidEntry("w".into())));i=sample();i.entries[0].source.clear();assert_eq!(assess(&i),Err(Error::InvalidEntry("w".into())));}
    #[test]fn currency_and_future_record_rejected(){let mut i=sample();i.scope.currency=Currency::Other;assert_eq!(assess(&i),Err(Error::UnsupportedCurrency));i=sample();i.entries[0].recorded_on=d(15);assert_eq!(assess(&i),Err(Error::InvalidEntry("w".into())));}
    #[test]fn overflow_rejected(){let mut i=sample();i.entries[0].amount_fen=Some(i64::MAX);i.entries.push(e("w2","w2",Kind::Dispatch,1));assert_eq!(assess(&i),Err(Error::Overflow));}
    #[test]fn negative_difference_retained(){let mut i=sample();i.entries[4].amount_fen=Some(32000);assert_eq!(assess(&i).unwrap().reconciled_difference_fen,Some(-1000));}
    #[test]fn hourly_exact_and_not_legal_wage(){let mut i=sample();i.entries[4].amount_fen=Some(24000);i.labor=Some(Labor{scope:scope(),actual_minutes:Some(600),own_cost_fen:Some(3000),reviewed_complete:c()});let r=assess(&i).unwrap().effective_hourly.unwrap();assert_eq!(r.numerator/i128::from(r.denominator),2100);}
    #[test]fn hourly_unknown_zero_or_gross_abstains(){let mut i=sample();i.labor=Some(Labor{scope:scope(),actual_minutes:None,own_cost_fen:Some(3000),reviewed_complete:c()});assert_eq!(assess(&i).unwrap().effective_hourly,None);i.labor.as_mut().unwrap().actual_minutes=Some(0);assert_eq!(assess(&i).unwrap().effective_hourly,None);i.labor.as_mut().unwrap().actual_minutes=Some(600);i.scope.basis=Basis::Gross;for e in &mut i.entries{e.scope=i.scope.clone();}i.labor.as_mut().unwrap().scope=i.scope.clone();assert_eq!(assess(&i).unwrap().effective_hourly,None);}
    #[test]fn reviewed_actual_deduction_never_double_counted(){let mut i=sample();i.entries[3].amount_fen=Some(500);assert_eq!(assess(&i).unwrap().reviewed_net_due_fen,Some(31500));}
    #[test]fn total_deductions_above_earnings_rejected(){let mut i=sample();i.entries[2].amount_fen=Some(33000);i.entries[3].amount_fen=Some(33000);assert_eq!(assess(&i),Err(Error::Core(crate::Error::DeductionsExceedDue)));}
}
