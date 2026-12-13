//! HN-002F: in-memory research release gate, not a legal inference engine.
//! All identity, rights, legal and test attestations are externally supplied.
use crate::{Check,Scope};
use lre_core::procedure::Date;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
pub struct Key {pub id:String,pub version:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Source {pub id:String,pub version:String,pub locator:String}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Draft {
    pub key:Key,pub scope:Scope,pub authors:Vec<String>,
    pub sources:Vec<Source>,pub dependencies:Vec<Key>,
    pub research_ref:String,pub conditions_ref:String,pub exceptions_ref:String,
    pub unknown_policy_ref:String,pub implementation_ref:String,pub tests_ref:String,
    /// Inclusive fact-date interval; separate from operational review horizon.
    pub effective_from:Date,pub effective_through:Option<Date>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Role {Legal,Technical}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Verdict {Approved,Blocked}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Review {
    pub key:Key,pub role:Role,pub reviewer:String,pub reviewed_on:Date,
    pub valid_through:Date,pub verdict:Verdict,pub evidence_ref:String,
    pub human:Check,pub qualified:Check,pub authorized:Check,pub conflict_free:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Release {
    pub key:Key,pub publisher:String,pub released_on:Date,pub rights_ref:String,
    pub maintainer:String,pub human_authorized:Check,pub rights_confirmed:Check,
    pub privacy_confirmed:Check,pub sources_current:Check,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State {Draft,Published,Suspended,Withdrawn}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Stop {pub key:Key,pub actor:String,pub on:Date,pub reason:String,pub authorized:Check}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {
    InvalidDraft,DuplicateVersion,MissingDependency,InvalidDependency,
    MissingVersion,InvalidReview,ReviewExists,NotIndependent,LegalFirst,
    NotApproved,InvalidRelease,WrongState,InvalidStop,InvalidDate,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Hold {
    UnknownVersion,NotPublished(Key),ReviewExpired(Key),OutOfScope(Key),
    OutsideEffectivePeriod(Key),SourceRecheckRequired,InvalidDate,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct UseRequest {pub key:Key,pub scope:Scope,pub fact_date:Date,pub as_of:Date,pub sources_current:Check}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Availability {ResearchReferenceAllowed(Key),Held(Hold)}
#[derive(Debug,Clone)]
struct Record {
    draft:Draft,registered_on:Date,legal:Option<Review>,technical:Option<Review>,
    release:Option<Release>,state:State,stops:Vec<Stop>,
}
#[derive(Debug,Default)]
pub struct Registry {records:BTreeMap<Key,Record>}
fn text(s:&str)->bool{!s.trim().is_empty()}
fn unique<'a>(v:impl Iterator<Item=&'a str>)->bool{
    let mut seen=BTreeSet::new();v.into_iter().all(|s|text(s)&&seen.insert(s))
}
fn confirmed(v:&[Check])->bool{v.iter().all(|c|*c==Check::Confirmed)}
impl Registry {
    /// The draft is owned by the registry; no mutable draft access is exposed.
    /// Dependencies must already exist, so a cycle cannot be introduced.
    pub fn register(&mut self,d:Draft,on:Date)->Result<(),Error>{
        if !text(&d.key.id)||d.key.version==0||!d.scope.valid()
            ||d.authors.is_empty()||!unique(d.authors.iter().map(String::as_str))
            ||d.sources.is_empty()||!unique(d.sources.iter().map(|s|s.id.as_str()))
            ||d.sources.iter().any(|s|!text(&s.version)||!text(&s.locator))
            ||[&d.research_ref,&d.conditions_ref,&d.exceptions_ref,&d.unknown_policy_ref,
                &d.implementation_ref,&d.tests_ref].iter().any(|s|!text(s))
            ||d.effective_through.is_some_and(|e|e<d.effective_from){return Err(Error::InvalidDraft);}
        if self.records.contains_key(&d.key){return Err(Error::DuplicateVersion);}
        let mut seen=BTreeSet::new();
        for k in &d.dependencies{
            if k.id==d.key.id||!seen.insert(k){return Err(Error::InvalidDependency);}
            let dep=self.records.get(k).ok_or(Error::MissingDependency)?;
            if dep.draft.scope!=d.scope||dep.registered_on>on{return Err(Error::InvalidDependency);}
        }
        self.records.insert(d.key.clone(),Record{draft:d,registered_on:on,legal:None,technical:None,release:None,state:State::Draft,stops:vec![]});
        Ok(())
    }
    pub fn state(&self,k:&Key)->Option<State>{self.records.get(k).map(|r|r.state)}
    pub fn draft(&self,k:&Key)->Option<&Draft>{self.records.get(k).map(|r|&r.draft)}
    pub fn stops(&self,k:&Key)->Option<&[Stop]>{self.records.get(k).map(|r|r.stops.as_slice())}
    pub fn review(&mut self,r:Review,as_of:Date)->Result<(),Error>{
        let x=self.records.get_mut(&r.key).ok_or(Error::MissingVersion)?;
        if x.state!=State::Draft{return Err(Error::WrongState);}
        if !text(&r.reviewer)||!text(&r.evidence_ref)||!confirmed(&[r.human,r.qualified,r.authorized,r.conflict_free]){
            return Err(Error::InvalidReview);}
        if r.reviewed_on<x.registered_on||r.reviewed_on>as_of||r.valid_through<r.reviewed_on{return Err(Error::InvalidDate);}
        if x.draft.authors.contains(&r.reviewer){return Err(Error::NotIndependent);}
        match r.role{
            Role::Legal=>{if x.legal.is_some(){return Err(Error::ReviewExists);}x.legal=Some(r);}
            Role::Technical=>{
                if x.technical.is_some(){return Err(Error::ReviewExists);}
                let legal=x.legal.as_ref().filter(|l|l.verdict==Verdict::Approved).ok_or(Error::LegalFirst)?;
                if legal.reviewer==r.reviewer{return Err(Error::NotIndependent);}
                if r.reviewed_on<legal.reviewed_on||r.reviewed_on>legal.valid_through{return Err(Error::InvalidDate);}
                x.technical=Some(r);
            }
        }
        Ok(())
    }
    /// Check exact versions transitively. No fallback to a different or newer rule.
    fn check_tree(&self,root:&Key,scope:&Scope,fact:Option<Date>,on:Date)->Result<(),Hold>{
        let mut visited=BTreeSet::new();let mut pending=vec![root.clone()];
        while let Some(k)=pending.pop(){
            if !visited.insert(k.clone()){continue;}
            let r=self.records.get(&k).ok_or(Hold::UnknownVersion)?;
            if r.state!=State::Published||r.release.as_ref().is_none_or(|p|p.released_on>on){
                return Err(Hold::NotPublished(k));}
            if &r.draft.scope!=scope{return Err(Hold::OutOfScope(k));}
            if [r.legal.as_ref(),r.technical.as_ref()].iter().any(|v|
                v.is_none_or(|v|v.verdict!=Verdict::Approved||v.valid_through<on)){
                return Err(Hold::ReviewExpired(k));}
            if fact.is_some_and(|f|f<r.draft.effective_from||r.draft.effective_through.is_some_and(|e|f>e)){
                return Err(Hold::OutsideEffectivePeriod(k));}
            pending.extend(r.draft.dependencies.iter().cloned());
        }
        Ok(())
    }
    /// Explicit human release of one frozen version. Does not execute or publish externally.
    pub fn publish(&mut self,p:Release,as_of:Date)->Result<(),Error>{
        let x=self.records.get(&p.key).ok_or(Error::MissingVersion)?;
        if x.state!=State::Draft{return Err(Error::WrongState);}
        if !text(&p.publisher)||!text(&p.rights_ref)||!text(&p.maintainer)
            ||!confirmed(&[p.human_authorized,p.rights_confirmed,p.privacy_confirmed,p.sources_current]){
            return Err(Error::InvalidRelease);}
        let l=x.legal.as_ref().filter(|r|r.verdict==Verdict::Approved).ok_or(Error::NotApproved)?;
        let t=x.technical.as_ref().filter(|r|r.verdict==Verdict::Approved).ok_or(Error::NotApproved)?;
        if p.released_on<x.registered_on||p.released_on<t.reviewed_on||p.released_on>as_of
            ||as_of>l.valid_through||as_of>t.valid_through{return Err(Error::InvalidDate);}
        for dep in &x.draft.dependencies{
            self.check_tree(dep,&x.draft.scope,None,as_of).map_err(|_|Error::InvalidDependency)?;
            self.check_tree(dep,&x.draft.scope,None,p.released_on).map_err(|_|Error::InvalidDependency)?;
        }
        let x=self.records.get_mut(&p.key).ok_or(Error::MissingVersion)?;
        x.state=State::Published;x.release=Some(p);Ok(())
    }
    /// Stops are monotonic for this version. New review and a new version are needed to resume.
    pub fn stop(&mut self,s:Stop,permanent:bool,as_of:Date)->Result<(),Error>{
        let x=self.records.get_mut(&s.key).ok_or(Error::MissingVersion)?;
        if !text(&s.actor)||!text(&s.reason)||s.authorized!=Check::Confirmed{return Err(Error::InvalidStop);}
        if s.on>as_of||x.release.as_ref().is_none_or(|r|r.released_on>s.on)
            ||x.stops.last().is_some_and(|p|p.on>s.on){return Err(Error::InvalidDate);}
        if x.state!=State::Published&&!(x.state==State::Suspended&&permanent){return Err(Error::WrongState);}
        x.state=if permanent{State::Withdrawn}else{State::Suspended};x.stops.push(s);Ok(())
    }
    /// A fresh source recheck attestation is required at call time. This is a reference
    /// availability decision only, not a legal conclusion, model response or payment action.
    pub fn availability(&self,q:&UseRequest)->Availability{
        if q.fact_date>q.as_of{return Availability::Held(Hold::InvalidDate);}
        if q.sources_current!=Check::Confirmed{return Availability::Held(Hold::SourceRecheckRequired);}
        match self.check_tree(&q.key,&q.scope,Some(q.fact_date),q.as_of){
            Ok(())=>Availability::ResearchReferenceAllowed(q.key.clone()),
            Err(h)=>Availability::Held(h),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn scope()->Scope{Scope{jurisdiction:"SYNTHETIC".into(),topic:"research".into(),spec_version:"0.1".into()}}
    fn key(id:&str,v:u32)->Key{Key{id:id.into(),version:v}}
    fn draft(k:Key)->Draft{Draft{key:k,scope:scope(),authors:vec!["author".into()],
        sources:vec![Source{id:"fake-source".into(),version:"1".into(),locator:"synthetic".into()}],dependencies:vec![],
        research_ref:"research".into(),conditions_ref:"conditions".into(),exceptions_ref:"exceptions".into(),
        unknown_policy_ref:"unknown".into(),implementation_ref:"code-v1".into(),tests_ref:"tests-v1".into(),
        effective_from:d(1),effective_through:None}}
    fn review(k:Key,role:Role)->Review{Review{key:k,role,reviewer:if role==Role::Legal{"legal"}else{"tech"}.into(),
        reviewed_on:if role==Role::Legal{d(3)}else{d(4)},valid_through:d(20),verdict:Verdict::Approved,evidence_ref:"synthetic-review".into(),
        human:Check::Confirmed,qualified:Check::Confirmed,authorized:Check::Confirmed,conflict_free:Check::Confirmed}}
    fn release(k:Key)->Release{Release{key:k,publisher:"publisher".into(),released_on:d(5),rights_ref:"synthetic-license".into(),
        maintainer:"maintainer".into(),human_authorized:Check::Confirmed,rights_confirmed:Check::Confirmed,privacy_confirmed:Check::Confirmed,sources_current:Check::Confirmed}}
    fn request(k:Key)->UseRequest{UseRequest{key:k,scope:scope(),fact_date:d(2),as_of:d(6),sources_current:Check::Confirmed}}
    fn registered()->(Registry,Key){let k=key("a",1);let mut r=Registry::default();r.register(draft(k.clone()),d(2)).unwrap();(r,k)}
    fn approve(r:&mut Registry,k:&Key){r.review(review(k.clone(),Role::Legal),d(5)).unwrap();r.review(review(k.clone(),Role::Technical),d(5)).unwrap();}
    fn published()->(Registry,Key){let (mut r,k)=registered();approve(&mut r,&k);r.publish(release(k.clone()),d(5)).unwrap();(r,k)}
    fn stop(k:Key)->Stop{Stop{key:k,actor:"maintainer".into(),on:d(6),reason:"source changed".into(),authorized:Check::Confirmed}}
    #[test]fn draft_never_available(){let (r,k)=registered();assert_eq!(r.availability(&request(k.clone())),Availability::Held(Hold::NotPublished(k)));}
    #[test]fn dual_review_and_release(){let (r,k)=published();assert_eq!(r.availability(&request(k.clone())),Availability::ResearchReferenceAllowed(k));}
    #[test]fn incomplete_draft(){let mut r=Registry::default();let mut x=draft(key("a",1));x.unknown_policy_ref.clear();assert_eq!(r.register(x,d(2)),Err(Error::InvalidDraft));}
    #[test]fn duplicate_version_cannot_replace(){let (mut r,k)=registered();let mut x=draft(k.clone());x.tests_ref="changed".into();assert_eq!(r.register(x,d(2)),Err(Error::DuplicateVersion));assert_eq!(r.draft(&k).unwrap().tests_ref,"tests-v1");}
    #[test]fn legal_first(){let (mut r,k)=registered();assert_eq!(r.review(review(k,Role::Technical),d(5)),Err(Error::LegalFirst));}
    #[test]fn author_cannot_review(){let (mut r,k)=registered();let mut v=review(k,Role::Legal);v.reviewer="author".into();assert_eq!(r.review(v,d(5)),Err(Error::NotIndependent));}
    #[test]fn two_distinct_reviewers(){let (mut r,k)=registered();r.review(review(k.clone(),Role::Legal),d(5)).unwrap();let mut v=review(k,Role::Technical);v.reviewer="legal".into();assert_eq!(r.review(v,d(5)),Err(Error::NotIndependent));}
    #[test]fn unknown_qualification(){let (mut r,k)=registered();let mut v=review(k,Role::Legal);v.qualified=Check::Unknown;assert_eq!(r.review(v,d(5)),Err(Error::InvalidReview));}
    #[test]fn rejected_review_needs_new_version(){let (mut r,k)=registered();let mut v=review(k.clone(),Role::Legal);v.verdict=Verdict::Blocked;r.review(v,d(5)).unwrap();assert_eq!(r.review(review(k.clone(),Role::Legal),d(5)),Err(Error::ReviewExists));assert_eq!(r.publish(release(k),d(5)),Err(Error::NotApproved));}
    #[test]fn legal_only_not_enough(){let (mut r,k)=registered();r.review(review(k.clone(),Role::Legal),d(5)).unwrap();assert_eq!(r.publish(release(k),d(5)),Err(Error::NotApproved));}
    #[test]fn rights_privacy_and_source_gates(){let (mut r,k)=registered();approve(&mut r,&k);for i in 0..3{let mut p=release(k.clone());match i{0=>p.rights_confirmed=Check::Unknown,1=>p.privacy_confirmed=Check::Refuted,_=>p.sources_current=Check::Unknown};assert_eq!(r.publish(p,d(5)),Err(Error::InvalidRelease));}}
    #[test]fn expired_review_blocks_use(){let (r,k)=published();let mut q=request(k.clone());q.as_of=d(21);assert_eq!(r.availability(&q),Availability::Held(Hold::ReviewExpired(k)));}
    #[test]fn exact_scope_and_dates(){let (r,k)=published();let mut q=request(k.clone());q.scope.jurisdiction="other".into();assert_eq!(r.availability(&q),Availability::Held(Hold::OutOfScope(k.clone())));q=request(k.clone());q.fact_date=Date::new(2026,11,30).unwrap();assert_eq!(r.availability(&q),Availability::Held(Hold::OutsideEffectivePeriod(k)));}
    #[test]fn fresh_sources_required(){let (r,k)=published();let mut q=request(k);q.sources_current=Check::Unknown;assert_eq!(r.availability(&q),Availability::Held(Hold::SourceRecheckRequired));}
    #[test]fn missing_and_same_unit_dependency(){let (mut r,k)=registered();let mut x=draft(key("b",1));x.dependencies=vec![key("missing",1)];assert_eq!(r.register(x,d(2)),Err(Error::MissingDependency));let mut x=draft(key("a",2));x.dependencies=vec![k];assert_eq!(r.register(x,d(2)),Err(Error::InvalidDependency));}
    #[test]fn cannot_publish_with_unreleased_dependency(){let (mut r,k)=registered();let b=key("b",1);let mut x=draft(b.clone());x.dependencies=vec![k];r.register(x,d(2)).unwrap();approve(&mut r,&b);assert_eq!(r.publish(release(b),d(5)),Err(Error::InvalidDependency));}
    #[test]fn transitive_withdrawal_blocks_dependents(){let (mut r,a)=published();let b=key("b",1);let c=key("c",1);for (k,dep) in [(b.clone(),a.clone()),(c.clone(),b.clone())]{let mut x=draft(k.clone());x.dependencies=vec![dep];r.register(x,d(2)).unwrap();approve(&mut r,&k);r.publish(release(k),d(5)).unwrap();}assert_eq!(r.availability(&request(c.clone())),Availability::ResearchReferenceAllowed(c.clone()));r.stop(stop(a.clone()),true,d(6)).unwrap();assert_eq!(r.availability(&request(c)),Availability::Held(Hold::NotPublished(a)));}
    #[test]fn suspended_version_cannot_republish(){let (mut r,k)=published();r.stop(stop(k.clone()),false,d(6)).unwrap();assert_eq!(r.publish(release(k.clone()),d(6)),Err(Error::WrongState));r.stop(stop(k.clone()),true,d(6)).unwrap();assert_eq!(r.state(&k),Some(State::Withdrawn));assert_eq!(r.stops(&k).unwrap().len(),2);}
    #[test]fn new_version_no_inherited_review(){let (mut r,_)=published();let k=key("a",2);r.register(draft(k.clone()),d(2)).unwrap();assert_eq!(r.publish(release(k),d(5)),Err(Error::NotApproved));}
    #[test]fn no_fallback_to_new_version(){let (mut r,k)=published();let new=key("a",2);r.register(draft(new.clone()),d(2)).unwrap();approve(&mut r,&new);r.publish(release(new),d(5)).unwrap();r.stop(stop(k.clone()),true,d(6)).unwrap();assert_eq!(r.availability(&request(k.clone())),Availability::Held(Hold::NotPublished(k)));}
    #[test]fn future_fact_not_supported(){let (r,k)=published();let mut q=request(k);q.fact_date=d(7);assert_eq!(r.availability(&q),Availability::Held(Hold::InvalidDate));}
    #[test]fn unauthorized_stop_rejected(){let (mut r,k)=published();let mut s=stop(k.clone());s.authorized=Check::Unknown;assert_eq!(r.stop(s,true,d(6)),Err(Error::InvalidStop));assert_eq!(r.state(&k),Some(State::Published));}
}
