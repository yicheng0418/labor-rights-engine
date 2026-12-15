//! EXPOSE-006A: synthetic readiness checklist; never authorizes live operation.
//! Evidence references and reviewer assertions are not authenticated.
use crate::Check;
use lre_core::{cohort::Mode,procedure::Date};
use std::collections::BTreeMap;
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Gate{Identity,SourceProvenance,ConsentWithdrawal,DataLifecycle,SecurityIsolation,
    LegalScope,IndependentReview,FundingSettlement,PartnerPermission,IncidentResponse,
    StatisticalPublication,ServiceAccessibility}
pub const REQUIRED:[Gate;12]=[Gate::Identity,Gate::SourceProvenance,Gate::ConsentWithdrawal,Gate::DataLifecycle,
    Gate::SecurityIsolation,Gate::LegalScope,Gate::IndependentReview,Gate::FundingSettlement,
    Gate::PartnerPermission,Gate::IncidentResponse,Gate::StatisticalPublication,Gate::ServiceAccessibility];
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Evidence{
    pub gate:Gate,pub release_id:String,pub revision:u32,pub reviewer:String,
    pub evidence_ref:String,pub checked_on:Date,pub valid_through:Date,
    pub result:Check,pub independent:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{
    pub mode:Mode,pub release_id:String,pub revision:u32,pub as_of:Date,pub evidence:Vec<Evidence>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{Missing,Blocked,Unknown,Stale,Expired,IndependenceUnconfirmed,SimulatedPass}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Item{pub gate:Gate,pub status:Status}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub release_id:String,pub revision:u32,pub as_of:Date,pub items:Vec<Item>,
    pub simulated_checklist_complete:bool,pub real_service_authorized:bool,pub public_release_authorized:bool,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{RealDisabled,InvalidInput,DuplicateGate,InvalidDate}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
pub fn assess(i:&Input)->Result<Report,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if !token(&i.release_id)||i.revision==0||i.evidence.len()>REQUIRED.len(){return Err(Error::InvalidInput);}
    let mut records=BTreeMap::new();
    for e in &i.evidence{
        if !token(&e.release_id)||e.revision==0||!token(&e.reviewer)||!token(&e.evidence_ref){return Err(Error::InvalidInput);}
        if e.checked_on>i.as_of||e.valid_through<e.checked_on{return Err(Error::InvalidDate);}
        if records.insert(e.gate,e).is_some(){return Err(Error::DuplicateGate);}
    }
    let items:Vec<_>=REQUIRED.iter().map(|&gate|{
        let status=match records.get(&gate){
            None=>Status::Missing,
            Some(e) if e.release_id!=i.release_id||e.revision!=i.revision=>Status::Stale,
            // A current blocking finding must not turn into a pass on expiry.
            Some(e) if e.result==Check::Refuted=>Status::Blocked,
            Some(e) if e.valid_through<i.as_of=>Status::Expired,
            Some(e) if e.independent!=Check::Confirmed=>Status::IndependenceUnconfirmed,
            Some(e) if e.result==Check::Unknown=>Status::Unknown,
            Some(_)=>Status::SimulatedPass,
        };Item{gate,status}
    }).collect();
    Ok(Report{release_id:i.release_id.clone(),revision:i.revision,as_of:i.as_of,
        simulated_checklist_complete:items.iter().all(|x|x.status==Status::SimulatedPass),items,
        real_service_authorized:false,public_release_authorized:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn base()->Input{Input{mode:Mode::Synthetic,release_id:"expose-006a".into(),revision:1,as_of:d(15),evidence:vec![]}}
    fn ev(gate:Gate)->Evidence{Evidence{gate,release_id:"expose-006a".into(),revision:1,reviewer:"fictional-reviewer".into(),
        evidence_ref:"fixture".into(),checked_on:d(15),valid_through:d(20),result:Check::Confirmed,independent:Check::Confirmed}}
    #[test]fn empty_baseline_missing(){let r=assess(&base()).unwrap();assert_eq!(r.items.len(),12);assert!(r.items.iter().all(|x|x.status==Status::Missing));assert!(!r.real_service_authorized);}
    #[test]fn all_simulated_pass_still_not_live(){let mut i=base();i.evidence=REQUIRED.into_iter().map(ev).collect();let r=assess(&i).unwrap();assert!(r.simulated_checklist_complete);assert!(!r.real_service_authorized&&!r.public_release_authorized);}
    #[test]fn old_revision_stale(){let mut i=base();i.evidence.push(ev(Gate::Identity));i.revision=2;assert_eq!(assess(&i).unwrap().items[0].status,Status::Stale);}
    #[test]fn foreign_release_stale(){let mut i=base();i.evidence.push(ev(Gate::Identity));i.release_id="other".into();assert_eq!(assess(&i).unwrap().items[0].status,Status::Stale);}
    #[test]fn expired_evidence(){let mut i=base();i.evidence.push(ev(Gate::Identity));i.as_of=d(21);assert_eq!(assess(&i).unwrap().items[0].status,Status::Expired);}
    #[test]fn blocking_finding_not_cleared_by_expiry(){let mut i=base();let mut e=ev(Gate::Identity);e.result=Check::Refuted;i.evidence.push(e);i.as_of=d(21);assert_eq!(assess(&i).unwrap().items[0].status,Status::Blocked);}
    #[test]fn independence_and_unknown(){let mut i=base();let mut e=ev(Gate::Identity);e.independent=Check::Unknown;i.evidence.push(e);let mut e=ev(Gate::SourceProvenance);e.result=Check::Unknown;i.evidence.push(e);let r=assess(&i).unwrap();assert_eq!(r.items[0].status,Status::IndependenceUnconfirmed);assert_eq!(r.items[1].status,Status::Unknown);}
    #[test]fn duplicate_and_future_rejected(){let mut i=base();i.evidence=vec![ev(Gate::Identity),ev(Gate::Identity)];assert_eq!(assess(&i),Err(Error::DuplicateGate));i.evidence.pop();i.as_of=d(14);assert_eq!(assess(&i),Err(Error::InvalidDate));}
    #[test]fn real_rejected(){let mut i=base();i.mode=Mode::Real;assert_eq!(assess(&i),Err(Error::RealDisabled));}
}
