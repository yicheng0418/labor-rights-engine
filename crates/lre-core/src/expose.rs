//! EXPOSE-001: synthetic recruitment transaction audit, not legal findings.
//! Scope: one fictional job seeker, one recruitment transaction, one fee payment.
use crate::{cohort::Mode,procedure::Date,shield::Confirmation};
use std::collections::BTreeSet;

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Fact<T>{Unknown,Reported(T),Disputed,Reviewed{value:T,source:String}}
impl<T> Fact<T>{
    fn reviewed(&self)->Option<&T>{match self{Self::Reviewed{value,source} if token(source)=>Some(value),_=>None}}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Subjects{
    pub recruiter:Fact<String>,pub fee_recipient:Fact<String>,pub contract_party:Fact<String>,pub actual_employer:Fact<String>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Basis{Gross,Net}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct MonthlyBase{pub fen:i64,pub basis:Basis,pub standard_minutes:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Payment{pub id:String,pub recipient:String,pub amount_fen:i64,pub date:Date}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Refund{pub id:String,pub original_payment_id:String,pub amount_fen:i64,pub date:Date,pub attribution:Confirmation,pub receipt:Confirmation}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{
    pub mode:Mode,pub case_id:String,pub start:Date,pub as_of:Date,
    pub subjects:Subjects,pub fee:Fact<Payment>,pub refunds:Vec<Refund>,pub refund_inventory:Confirmation,
    pub promised_base:Fact<MonthlyBase>,pub contract_base:Fact<MonthlyBase>,
    /// Same job, currency CNY, period convention, fixed base and standard hours, independently checked.
    pub comparable_terms:Confirmation,
    /// Evidence of an actual service delivered is separate from the fee and employment contract.
    pub service_delivered:Fact<bool>,pub recruitment_authorized:Fact<bool>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Issue{
    RecruiterRecipientDifferent,RecruiterContractDifferent,ContractEmployerDifferent,SubjectUnknown,
    FeeRecipientMismatch,FeeUnconfirmed,RefundCoverageUnknown,RefundUnverified,RefundExceedsFee,
    PayTermsUnknown,PayTermsIncomparable,ContractBaseBelowPromise,
    ServiceNotEstablished,ServiceUnconfirmed,RecruitmentAuthorizationNotEstablished,RecruitmentAuthorizationUnknown,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,InvalidInput,DuplicateRefund,InvalidRefundLink,InvalidDate,Overflow,Limit}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub case_id:String,pub issues:Vec<Issue>,pub reviewed_fee_fen:Option<i64>,
    pub matched_received_refund_subtotal_fen:i64,
    pub observed_unreturned_fee_fen:Option<i64>,
    pub monthly_base_difference_fen:Option<i64>,
    /// Observed fee balance is not a claim, and a pay difference is not earned wage arrears.
    pub legal_entitlement_fen:Option<i64>,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn confirmed(v:&Confirmation)->bool{matches!(v,Confirmation::Confirmed{source} if token(source))}
fn amount(v:i64)->bool{(0..=1_000_000_000_000).contains(&v)}
fn issue(v:&mut Vec<Issue>,i:Issue){if !v.contains(&i){v.push(i);}}
fn compare_subject(a:Option<&String>,b:Option<&String>,code:Issue,issues:&mut Vec<Issue>){
    match(a,b){(Some(a),Some(b)) if a!=b=>issue(issues,code),(Some(_),Some(_))=>{},_=>issue(issues,Issue::SubjectUnknown)}
}
pub fn audit(i:&Input)->Result<Report,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if !token(&i.case_id)||i.start>i.as_of{return Err(Error::InvalidInput);}
    if i.refunds.len()>256{return Err(Error::Limit);}
    let mut issues=vec![];
    let a=i.subjects.recruiter.reviewed();let b=i.subjects.fee_recipient.reviewed();
    let c=i.subjects.contract_party.reviewed();let d=i.subjects.actual_employer.reviewed();
    if [a,b,c,d].into_iter().flatten().any(|s|!token(s)){return Err(Error::InvalidInput);}
    compare_subject(a,b,Issue::RecruiterRecipientDifferent,&mut issues);
    compare_subject(a,c,Issue::RecruiterContractDifferent,&mut issues);
    compare_subject(c,d,Issue::ContractEmployerDifferent,&mut issues);
    let fee=i.fee.reviewed();
    if let Some(f)=fee{
        if !token(&f.id)||!token(&f.recipient)||!amount(f.amount_fen){return Err(Error::InvalidInput);}
        if f.date<i.start||f.date>i.as_of{return Err(Error::InvalidDate);}
        if b.is_some_and(|x|x!=&f.recipient){issue(&mut issues,Issue::FeeRecipientMismatch);}
    }else{issue(&mut issues,Issue::FeeUnconfirmed);}
    let mut seen=BTreeSet::new();let mut received=0i64;let mut unresolved=false;
    for r in &i.refunds{
        if !token(&r.id)||!token(&r.original_payment_id)||!amount(r.amount_fen)||r.amount_fen==0{return Err(Error::InvalidInput);}
        if !seen.insert(r.id.as_str()){return Err(Error::DuplicateRefund);}
        if r.date<i.start||r.date>i.as_of{return Err(Error::InvalidDate);}
        if let Some(f)=fee{
            if r.original_payment_id!=f.id||r.id==f.id{return Err(Error::InvalidRefundLink);}
            if r.date<f.date{return Err(Error::InvalidDate);}
            if confirmed(&r.attribution)&&confirmed(&r.receipt){
                received=received.checked_add(r.amount_fen).ok_or(Error::Overflow)?;
            }else{unresolved=true;}
        }else{unresolved=true;}
    }
    if unresolved{issue(&mut issues,Issue::RefundUnverified);}
    if !confirmed(&i.refund_inventory){issue(&mut issues,Issue::RefundCoverageUnknown);}
    if fee.is_some_and(|f|received>f.amount_fen){issue(&mut issues,Issue::RefundExceedsFee);}
    let balance=fee.filter(|f|confirmed(&i.refund_inventory)&&!unresolved&&received<=f.amount_fen
        &&b.is_some_and(|x|x==&f.recipient)).map(|f|f.amount_fen-received);
    let terms=(i.promised_base.reviewed(),i.contract_base.reviewed());
    for t in [terms.0,terms.1].into_iter().flatten(){
        if !amount(t.fen)||t.standard_minutes==0{return Err(Error::InvalidInput);}
    }
    let diff=match terms{
        (Some(p),Some(c)) if confirmed(&i.comparable_terms)&&p.basis==c.basis&&p.standard_minutes==c.standard_minutes=>{
            let d=p.fen-c.fen;if d>0{issue(&mut issues,Issue::ContractBaseBelowPromise);}Some(d)
        }
        (Some(_),Some(_))=>{issue(&mut issues,Issue::PayTermsIncomparable);None}
        _=>{issue(&mut issues,Issue::PayTermsUnknown);None}
    };
    match i.service_delivered.reviewed(){Some(false)=>issue(&mut issues,Issue::ServiceNotEstablished),None=>issue(&mut issues,Issue::ServiceUnconfirmed),_=>{}}
    match i.recruitment_authorized.reviewed(){Some(false)=>issue(&mut issues,Issue::RecruitmentAuthorizationNotEstablished),None=>issue(&mut issues,Issue::RecruitmentAuthorizationUnknown),_=>{}}
    Ok(Report{case_id:i.case_id.clone(),issues,reviewed_fee_fen:fee.map(|f|f.amount_fen),
        matched_received_refund_subtotal_fen:received,observed_unreturned_fee_fen:balance,
        monthly_base_difference_fen:diff,legal_entitlement_fen:None})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic".into()}}
    fn f<T>(value:T)->Fact<T>{Fact::Reviewed{value,source:"synthetic".into()}}
    fn wage(fen:i64)->MonthlyBase{MonthlyBase{fen,basis:Basis::Gross,standard_minutes:9600}}
    fn sample()->Input{Input{mode:Mode::Synthetic,case_id:"fictional-1".into(),start:d(1),as_of:d(14),
        subjects:Subjects{recruiter:f("A".into()),fee_recipient:f("B".into()),contract_party:f("C".into()),actual_employer:f("D".into())},
        fee:f(Payment{id:"fee".into(),recipient:"B".into(),amount_fen:2000000,date:d(2)}),refunds:vec![],refund_inventory:c(),
        promised_base:f(wage(800000)),contract_base:f(wage(400000)),comparable_terms:c(),
        service_delivered:Fact::Unknown,recruitment_authorized:Fact::Unknown}}
    fn refund()->Refund{Refund{id:"r".into(),original_payment_id:"fee".into(),amount_fen:300000,date:d(10),attribution:c(),receipt:c()}}
    #[test]fn full_synthetic_case(){let r=audit(&sample()).unwrap();assert_eq!(r.observed_unreturned_fee_fen,Some(2000000));assert_eq!(r.monthly_base_difference_fen,Some(400000));assert_eq!(r.legal_entitlement_fen,None);assert!(r.issues.contains(&Issue::ContractEmployerDifferent));}
    #[test]fn different_entities_not_legal_finding(){let r=audit(&sample()).unwrap();assert!(r.issues.contains(&Issue::RecruiterRecipientDifferent));assert_eq!(r.legal_entitlement_fen,None);}
    #[test]fn identical_entities_not_proof_of_safety(){let mut i=sample();i.subjects=Subjects{recruiter:f("B".into()),fee_recipient:f("B".into()),contract_party:f("B".into()),actual_employer:f("B".into())};assert!(audit(&i).unwrap().issues.contains(&Issue::ContractBaseBelowPromise));}
    #[test]fn reported_claims_not_reviewed(){let mut i=sample();i.promised_base=Fact::Reported(wage(800000));i.fee=Fact::Unknown;let r=audit(&i).unwrap();assert_eq!(r.reviewed_fee_fen,None);assert_eq!(r.monthly_base_difference_fen,None);}
    #[test]fn verified_partial_refund(){let mut i=sample();i.refunds.push(refund());let r=audit(&i).unwrap();assert_eq!(r.observed_unreturned_fee_fen,Some(1700000));assert_eq!(r.matched_received_refund_subtotal_fen,300000);}
    #[test]fn unverified_refund_abstains(){let mut i=sample();let mut r=refund();r.receipt=Confirmation::Unknown;i.refunds.push(r);let r=audit(&i).unwrap();assert_eq!(r.observed_unreturned_fee_fen,None);assert_eq!(r.matched_received_refund_subtotal_fen,0);}
    #[test]fn unknown_coverage_not_no_refunds(){let mut i=sample();i.refund_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().observed_unreturned_fee_fen,None);}
    #[test]fn duplicate_refund_denied(){let mut i=sample();i.refunds=vec![refund(),refund()];assert_eq!(audit(&i),Err(Error::DuplicateRefund));}
    #[test]fn unrelated_refund_denied(){let mut i=sample();let mut r=refund();r.original_payment_id="other".into();i.refunds.push(r);assert_eq!(audit(&i),Err(Error::InvalidRefundLink));}
    #[test]fn excessive_refund_held(){let mut i=sample();let mut r=refund();r.amount_fen=3000000;i.refunds.push(r);let r=audit(&i).unwrap();assert_eq!(r.observed_unreturned_fee_fen,None);assert!(r.issues.contains(&Issue::RefundExceedsFee));}
    #[test]fn mismatch_recipient_held(){let mut i=sample();i.subjects.fee_recipient=f("other".into());let r=audit(&i).unwrap();assert_eq!(r.observed_unreturned_fee_fen,None);assert!(r.issues.contains(&Issue::FeeRecipientMismatch));}
    #[test]fn different_wage_basis_held(){let mut i=sample();let mut t=wage(400000);t.basis=Basis::Net;i.contract_base=f(t);assert_eq!(audit(&i).unwrap().monthly_base_difference_fen,None);}
    #[test]fn unknown_comparability_held(){let mut i=sample();i.comparable_terms=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().monthly_base_difference_fen,None);}
    #[test]fn greater_contract_base_keeps_signed_difference(){let mut i=sample();i.contract_base=f(wage(900000));assert_eq!(audit(&i).unwrap().monthly_base_difference_fen,Some(-100000));}
    #[test]fn valid_contract_does_not_clear_service_question(){let mut i=sample();i.contract_base=i.promised_base.clone();i.service_delivered=f(false);let r=audit(&i).unwrap();assert!(r.issues.contains(&Issue::ServiceNotEstablished));}
    #[test]fn refund_predates_fee_rejected(){let mut i=sample();let mut r=refund();r.date=d(1);i.refunds.push(r);assert_eq!(audit(&i),Err(Error::InvalidDate));}
    #[test]fn no_real_data(){let mut i=sample();i.mode=Mode::Real;assert_eq!(audit(&i),Err(Error::RealDisabled));}
}
