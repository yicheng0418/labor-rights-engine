//! SHIELD-005A-5: synthetic, in-memory fact provenance and review lifecycle.
//! Actor IDs are trusted harness inputs, NOT authenticated identities or signatures.
//! No legal deduction approval, completeness attestation, persistence or real data.
use crate::{cohort::Mode, procedure::Date, shield};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_FACTS:usize=256;
pub const MAX_OBSERVATIONS:usize=32;
/// Limit affirmative writes; protective withdrawal/revocation must remain possible.
pub const MAX_EVENTS:usize=256;
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Kind{Dispatch,Bonus,ActualDeduction,ClaimedPayment,Receipt}
impl Kind{
    fn shield(self)->shield::Kind{match self{
        Self::Dispatch=>shield::Kind::Dispatch,Self::Bonus=>shield::Kind::Bonus,
        Self::ActualDeduction=>shield::Kind::ActualDeduction,Self::ClaimedPayment=>shield::Kind::ClaimedPayment,
        Self::Receipt=>shield::Kind::Receipt}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Role{Worker,Extractor,IndependentReviewer}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SourceKind{WorkerStatement,SettlementRecord,PaymentStatement,ReceiptRecord,Other}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Key{pub fact_id:String,pub event_id:String,pub kind:Kind}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Observation{
    pub id:String,pub source_ref:String,pub origin_group:String,pub source_kind:SourceKind,
    pub amount_fen:Option<i64>,pub recorded_on:Date,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum History{
    Submitted{actor:String,observation:Observation},
    Withdrawn{actor:String,observation_id:String,reason_ref:String},
    Reviewed{actor:String,review:Review},
    Revoked{actor:String,reason_ref:String},
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Review{
    pub expected_revision:u32,pub observations:Vec<String>,pub amount_fen:i64,
    pub review_ref:String,pub reviewed_on:Date,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{Unknown,Reported,Disputed,Reviewed}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct View{
    pub revision:u32,pub state:State,pub amount_fen:Option<i64>,pub active_observations:usize,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{
    RealDataDisabled,InvalidScope,InvalidId,InvalidActor,Forbidden,DuplicateActor,
    DuplicateFact,DuplicateEventKind,MissingFact,DuplicateObservation,MissingObservation,
    InvalidAmount,InvalidDate,Limit,StaleRevision,ConflictOrUnknown,
    ReviewCoverage,SelfReview,InsufficientReceiptEvidence,AlreadyReviewed,NoReview,
}
#[derive(Debug,Clone)]
struct Record{
    key:Key,revision:u32,history:Vec<History>,
    observations:BTreeMap<String,(String,Observation,bool)>,
    review:Option<(String,Review)>,
}
pub struct Registry{
    scope:shield::Scope,as_of:Date,roles:BTreeMap<String,Role>,facts:BTreeMap<String,Record>,
}
fn token(s:&str)->bool{
    !s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
impl Registry{
    /// Trusted synthetic harness constructs immutable roles. No identity authentication.
    pub fn new(mode:Mode,scope:shield::Scope,as_of:Date,roles:Vec<(String,Role)>)->Result<Self,Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDataDisabled);}
        if scope.jurisdiction!="SYNTHETIC"||scope.currency!=shield::Currency::Cny||
            scope.period_start>scope.period_end||scope.period_end>as_of||
            ![&scope.ledger_id,&scope.worker_id,&scope.payer_id,&scope.cycle_id].iter().all(|s|token(s)){
            return Err(Error::InvalidScope);
        }
        let mut map=BTreeMap::new();
        if roles.len()>MAX_FACTS{return Err(Error::Limit);}
        for (id,role) in roles{
            if !token(&id){return Err(Error::InvalidActor);}
            if map.insert(id,role).is_some(){return Err(Error::DuplicateActor);}
        }
        Ok(Self{scope,as_of,roles:map,facts:BTreeMap::new()})
    }
    fn role(&self,actor:&str)->Result<Role,Error>{self.roles.get(actor).copied().ok_or(Error::InvalidActor)}
    fn writer(&self,actor:&str)->Result<(),Error>{
        match self.role(actor)?{Role::Worker|Role::Extractor=>Ok(()),_=>Err(Error::Forbidden)}
    }
    pub fn register(&mut self,actor:&str,key:Key)->Result<(),Error>{
        self.writer(actor)?;
        if !token(&key.fact_id)||!token(&key.event_id){return Err(Error::InvalidId);}
        if self.facts.contains_key(&key.fact_id){return Err(Error::DuplicateFact);}
        if self.facts.values().any(|r|r.key.event_id==key.event_id&&r.key.kind==key.kind){return Err(Error::DuplicateEventKind);}
        if self.facts.len()>=MAX_FACTS{return Err(Error::Limit);}
        self.facts.insert(key.fact_id.clone(),Record{key,revision:0,history:vec![],observations:BTreeMap::new(),review:None});
        Ok(())
    }
    pub fn submit(&mut self,actor:&str,id:&str,o:Observation)->Result<(),Error>{
        self.writer(actor)?;
        if !token(&o.id)||!token(&o.source_ref)||!token(&o.origin_group){return Err(Error::InvalidId);}
        if o.amount_fen.is_some_and(|v|!(0..=1_000_000_000_000).contains(&v)){return Err(Error::InvalidAmount);}
        if o.recorded_on<self.scope.period_start||o.recorded_on>self.as_of{return Err(Error::InvalidDate);}
        let r=self.facts.get_mut(id).ok_or(Error::MissingFact)?;
        if r.observations.contains_key(&o.id){return Err(Error::DuplicateObservation);}
        if r.observations.len()>=MAX_OBSERVATIONS||r.history.len()>=MAX_EVENTS{return Err(Error::Limit);}
        r.observations.insert(o.id.clone(),(actor.into(),o.clone(),true));
        r.history.push(History::Submitted{actor:actor.into(),observation:o});
        r.revision+=1;r.review=None;Ok(())
    }
    pub fn withdraw(&mut self,actor:&str,id:&str,observation_id:&str,reason_ref:&str)->Result<(),Error>{
        let role=self.role(actor)?;
        if !token(reason_ref){return Err(Error::InvalidId);}
        let r=self.facts.get_mut(id).ok_or(Error::MissingFact)?;
        let (author,_,active)=r.observations.get_mut(observation_id).ok_or(Error::MissingObservation)?;
        // Worker controls this synthetic single-worker ledger; extractor may withdraw its own observation.
        if role!=Role::Worker&&(role!=Role::Extractor||author!=actor){return Err(Error::Forbidden);}
        if !*active{return Err(Error::MissingObservation);}
        // Never deny a protective withdrawal because the affirmative write budget is exhausted.
        *active=false;
        r.history.push(History::Withdrawn{actor:actor.into(),observation_id:observation_id.into(),reason_ref:reason_ref.into()});
        r.revision+=1;r.review=None;Ok(())
    }
    pub fn review(&mut self,actor:&str,id:&str,v:Review)->Result<(),Error>{
        if self.role(actor)?!=Role::IndependentReviewer{return Err(Error::Forbidden);}
        if !token(&v.review_ref){return Err(Error::InvalidId);}
        if v.observations.len()>MAX_OBSERVATIONS{return Err(Error::Limit);}
        if v.reviewed_on<self.scope.period_start||v.reviewed_on>self.as_of{return Err(Error::InvalidDate);}
        let r=self.facts.get_mut(id).ok_or(Error::MissingFact)?;
        if v.expected_revision!=r.revision{return Err(Error::StaleRevision);}
        if r.review.is_some(){return Err(Error::AlreadyReviewed);}
        let active:Vec<_>=r.observations.values().filter(|(_,_,a)|*a).collect();
        if active.is_empty()||active.iter().any(|(_,o,_)|o.amount_fen!=Some(v.amount_fen)){
            return Err(Error::ConflictOrUnknown);
        }
        let expected:BTreeSet<_>=active.iter().map(|(_,o,_)|o.id.as_str()).collect();
        let actual:BTreeSet<_>=v.observations.iter().map(String::as_str).collect();
        if expected!=actual||actual.len()!=v.observations.len(){return Err(Error::ReviewCoverage);}
        if active.iter().any(|(a,o,_)|a==actor||o.recorded_on>v.reviewed_on){return Err(Error::SelfReview);}
        // Conservative research gate: a claimed transfer is never sufficient for receipt.
        // Origin labels are only external assertions, not proven independence.
        if r.key.kind==Kind::Receipt{
            let groups:BTreeSet<_>=active.iter().map(|(_,o,_)|o.origin_group.as_str()).collect();
            if groups.len()<2||!active.iter().any(|(_,o,_)|o.source_kind==SourceKind::ReceiptRecord){
                return Err(Error::InsufficientReceiptEvidence);
            }
        }
        if r.history.len()>=MAX_EVENTS{return Err(Error::Limit);}
        r.history.push(History::Reviewed{actor:actor.into(),review:v.clone()});
        r.review=Some((actor.into(),v));Ok(())
    }
    pub fn revoke(&mut self,actor:&str,id:&str,reason_ref:&str)->Result<(),Error>{
        if self.role(actor)?!=Role::IndependentReviewer{return Err(Error::Forbidden);}
        if !token(reason_ref){return Err(Error::InvalidId);}
        let r=self.facts.get_mut(id).ok_or(Error::MissingFact)?;
        if r.review.is_none(){return Err(Error::NoReview);}
        // Revocation remains available even after the affirmative write budget is exhausted.
        r.history.push(History::Revoked{actor:actor.into(),reason_ref:reason_ref.into()});
        r.revision+=1;r.review=None;Ok(())
    }
    pub fn view(&self,id:&str)->Result<View,Error>{
        let r=self.facts.get(id).ok_or(Error::MissingFact)?;
        let active:Vec<_>=r.observations.values().filter(|(_,_,a)|*a).collect();
        let values:BTreeSet<_>=active.iter().filter_map(|(_,o,_)|o.amount_fen).collect();
        let (state,amount_fen)=if let Some((_,v))=&r.review{(State::Reviewed,Some(v.amount_fen))}
            else if values.len()>1{(State::Disputed,None)}
            else if active.is_empty()||values.is_empty(){(State::Unknown,None)}
            else if active.iter().any(|(_,o,_)|o.amount_fen.is_none()){(State::Unknown,None)}
            else{(State::Reported,values.first().copied())};
        Ok(View{revision:r.revision,state,amount_fen,active_observations:active.len()})
    }
    pub fn history(&self,id:&str)->Result<&[History],Error>{
        Ok(&self.facts.get(id).ok_or(Error::MissingFact)?.history)
    }
    /// Map one current monetary fact to Shield, without asserting ledger completeness.
    /// This is a point-in-time copy, not a revocable capability. Rebuild before each use.
    /// Reported/unknown/disputed never become reviewed. Legal deductions are not in Kind.
    pub fn entry(&self,id:&str)->Result<shield::Entry,Error>{
        let r=self.facts.get(id).ok_or(Error::MissingFact)?;
        let v=self.view(id)?;
        let (status,source,recorded_on)=match &r.review{
            Some((_,a))=>(shield::Status::Reviewed,a.review_ref.clone(),a.reviewed_on),
            None=>(match v.state{State::Reported=>shield::Status::Reported,State::Disputed=>shield::Status::Disputed,
                _=>shield::Status::Unknown},String::new(),self.as_of),
        };
        Ok(shield::Entry{id:r.key.fact_id.clone(),event_id:r.key.event_id.clone(),scope:self.scope.clone(),
            kind:r.key.kind.shield(),amount_fen:v.amount_fen,status,source,recorded_on})
    }
    /// Fresh local snapshot; no completeness or legal deduction attestations.
    pub fn snapshot(&self)->Result<shield::Input,Error>{
        let entries=self.facts.keys().map(|id|self.entry(id)).collect::<Result<Vec<_>,_>>()?;
        let u=shield::Confirmation::Unknown;
        Ok(shield::Input{scope:self.scope.clone(),as_of:self.as_of,entries,labor:None,
            coverage:shield::Coverage{common_basis:u.clone(),earnings:u.clone(),deductions:u.clone(),receipts:u}})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::shield::{Scope,Basis,Currency,Confirmation,Coverage,Input};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn scope()->Scope{Scope{ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),period_start:d(1),period_end:d(7),
        cycle_id:"week".into(),jurisdiction:"SYNTHETIC".into(),rule_version:Some("v1".into()),currency:Currency::Cny,basis:Basis::Net}}
    fn roles()->Vec<(String,Role)>{vec![("worker".into(),Role::Worker),("ai".into(),Role::Extractor),("reviewer".into(),Role::IndependentReviewer)]}
    fn registry()->Registry{Registry::new(Mode::Synthetic,scope(),d(14),roles()).unwrap()}
    fn k(kind:Kind)->Key{Key{fact_id:"f".into(),event_id:"e".into(),kind}}
    fn obs(id:&str,value:Option<i64>)->Observation{Observation{id:id.into(),source_ref:format!("src-{id}"),origin_group:id.into(),source_kind:SourceKind::WorkerStatement,amount_fen:value,recorded_on:d(8)}}
    fn rev(n:u32,ids:&[&str],amount:i64)->Review{Review{expected_revision:n,observations:ids.iter().map(|s|s.to_string()).collect(),amount_fen:amount,review_ref:"review-ref".into(),reviewed_on:d(10)}}
    fn sample(kind:Kind)->Registry{let mut r=registry();r.register("ai",k(kind)).unwrap();r.submit("ai","f",obs("a",Some(5000))).unwrap();r}
    #[test]fn reported_not_reviewed(){let r=sample(Kind::Dispatch);assert_eq!(r.view("f").unwrap().state,State::Reported);assert_eq!(r.entry("f").unwrap().status,shield::Status::Reported);}
    #[test]fn extractor_cannot_review(){let mut r=sample(Kind::Dispatch);assert_eq!(r.review("ai","f",rev(1,&["a"],5000)),Err(Error::Forbidden));}
    #[test]fn reviewer_cannot_submit(){let mut r=sample(Kind::Dispatch);assert_eq!(r.submit("reviewer","f",obs("b",Some(5000))),Err(Error::Forbidden));}
    #[test]fn review_exact_revision(){let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();assert_eq!(r.entry("f").unwrap().status,shield::Status::Reviewed);}
    #[test]fn new_evidence_invalidates_even_same_value(){let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();r.submit("worker","f",obs("b",Some(5000))).unwrap();assert_eq!(r.view("f").unwrap().state,State::Reported);assert_eq!(r.review("reviewer","f",rev(1,&["a"],5000)),Err(Error::StaleRevision));}
    #[test]fn conflict_never_majority_vote(){let mut r=sample(Kind::Dispatch);r.submit("worker","f",obs("b",Some(6000))).unwrap();r.submit("ai","f",obs("c",Some(5000))).unwrap();assert_eq!(r.view("f").unwrap().state,State::Disputed);assert_eq!(r.review("reviewer","f",rev(3,&["a","b","c"],5000)),Err(Error::ConflictOrUnknown));}
    #[test]fn unknown_observation_blocks_review(){let mut r=sample(Kind::Dispatch);r.submit("worker","f",obs("b",None)).unwrap();assert_eq!(r.view("f").unwrap().state,State::Unknown);assert_eq!(r.review("reviewer","f",rev(2,&["a","b"],5000)),Err(Error::ConflictOrUnknown));}
    #[test]fn incomplete_review_coverage(){let mut r=sample(Kind::Dispatch);r.submit("worker","f",obs("b",Some(5000))).unwrap();assert_eq!(r.review("reviewer","f",rev(2,&["a"],5000)),Err(Error::ReviewCoverage));}
    #[test]fn receipt_requires_receipt_and_two_origins(){let mut r=sample(Kind::Receipt);assert_eq!(r.review("reviewer","f",rev(1,&["a"],5000)),Err(Error::InsufficientReceiptEvidence));let mut b=obs("b",Some(5000));b.source_kind=SourceKind::ReceiptRecord;b.origin_group="a".into();r.submit("worker","f",b).unwrap();assert_eq!(r.review("reviewer","f",rev(2,&["a","b"],5000)),Err(Error::InsufficientReceiptEvidence));let mut c=obs("c",Some(5000));c.source_kind=SourceKind::ReceiptRecord;r.submit("worker","f",c).unwrap();r.review("reviewer","f",rev(3,&["a","b","c"],5000)).unwrap();}
    #[test]fn payment_claim_never_receipt(){let mut r=sample(Kind::ClaimedPayment);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();assert_eq!(r.entry("f").unwrap().kind,shield::Kind::ClaimedPayment);}
    #[test]fn actual_deduction_never_legal_deduction(){let mut r=sample(Kind::ActualDeduction);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();assert_eq!(r.entry("f").unwrap().kind,shield::Kind::ActualDeduction);}
    #[test]fn withdrawal_needs_fresh_review(){let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();r.withdraw("worker","f","a","corrected").unwrap();assert_eq!(r.view("f").unwrap().state,State::Unknown);assert_eq!(r.history("f").unwrap().len(),3);r.submit("worker","f",obs("b",Some(5100))).unwrap();assert_eq!(r.entry("f").unwrap().status,shield::Status::Reported);}
    #[test]fn extractor_cannot_withdraw_workers_fact(){let mut r=sample(Kind::Dispatch);r.submit("worker","f",obs("b",Some(6000))).unwrap();assert_eq!(r.withdraw("ai","f","b","hide"),Err(Error::Forbidden));}
    #[test]fn revocation_is_monotonic_revision(){let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();r.revoke("reviewer","f","recheck").unwrap();assert_eq!(r.view("f").unwrap().revision,2);assert_eq!(r.entry("f").unwrap().status,shield::Status::Reported);assert_eq!(r.review("reviewer","f",rev(1,&["a"],5000)),Err(Error::StaleRevision));}
    #[test]fn duplicate_event_kind_blocked(){let mut r=sample(Kind::Dispatch);let mut key=k(Kind::Dispatch);key.fact_id="another".into();assert_eq!(r.register("ai",key),Err(Error::DuplicateEventKind));}
    #[test]fn zero_is_not_missing(){let mut r=registry();r.register("ai",k(Kind::Dispatch)).unwrap();assert_eq!(r.view("f").unwrap().amount_fen,None);r.submit("worker","f",obs("a",Some(0))).unwrap();r.review("reviewer","f",rev(1,&["a"],0)).unwrap();assert_eq!(r.entry("f").unwrap().amount_fen,Some(0));}
    #[test]fn bad_scope_and_real_rejected(){assert!(matches!(Registry::new(Mode::Real,scope(),d(14),roles()),Err(Error::RealDataDisabled)));let mut s=scope();s.jurisdiction="CN-SH".into();assert!(matches!(Registry::new(Mode::Synthetic,s,d(14),roles()),Err(Error::InvalidScope)));}
    #[test]fn unknown_actor_rejected(){let mut r=sample(Kind::Dispatch);assert_eq!(r.review("forged","f",rev(1,&["a"],5000)),Err(Error::InvalidActor));}
    #[test]fn late_evidence_cannot_be_reviewed_earlier(){let mut r=sample(Kind::Dispatch);let mut o=obs("b",Some(5000));o.recorded_on=d(12);r.submit("ai","f",o).unwrap();assert_eq!(r.review("reviewer","f",rev(2,&["a","b"],5000)),Err(Error::SelfReview));}
    #[test]fn withdrawal_and_revocation_survive_write_limit(){
        let mut r=sample(Kind::Dispatch);
        // Simulate a full affirmative-write history; no new review allowed after revocation.
        r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();
        let rec=r.facts.get_mut("f").unwrap();
        while rec.history.len()<MAX_EVENTS{rec.history.push(History::Reviewed{actor:"reviewer".into(),review:rev(1,&["a"],5000)});}
        r.revoke("reviewer","f","stop").unwrap();
        assert_eq!(r.review("reviewer","f",rev(2,&["a"],5000)),Err(Error::Limit));
        r.withdraw("worker","f","a","withdraw").unwrap();
        assert_eq!(r.view("f").unwrap().state,State::Unknown);
    }
    #[test]fn fresh_snapshot_drops_revoked_review(){
        let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();
        assert_eq!(r.snapshot().unwrap().entries[0].status,shield::Status::Reviewed);
        r.revoke("reviewer","f","recheck").unwrap();
        let fresh=r.snapshot().unwrap();
        assert_eq!(fresh.entries[0].status,shield::Status::Reported);
        assert_eq!(shield::assess(&fresh).unwrap().reviewed_net_due_fen,None);
    }
    #[test]fn bridge_does_not_assert_coverage(){let mut r=sample(Kind::Dispatch);r.review("reviewer","f",rev(1,&["a"],5000)).unwrap();let input=Input{scope:scope(),as_of:d(14),coverage:Coverage{common_basis:Confirmation::Unknown,earnings:Confirmation::Unknown,deductions:Confirmation::Unknown,receipts:Confirmation::Unknown},entries:vec![r.entry("f").unwrap()],labor:None};assert_eq!(shield::assess(&input).unwrap().reviewed_net_due_fen,None);}
}
