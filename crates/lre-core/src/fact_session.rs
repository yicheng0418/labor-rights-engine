//! SHIELD-005A-5B: local synthetic session and revocable in-process capabilities.
//! NOT cryptographic credentials, identity authentication, durable audit or production authorization.
use crate::{cohort::Mode, fact_registry as r, procedure::Date, shield};
use std::rc::Rc;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{Worker,Extractor,Reviewer}
/// Opaque, local-only authority. Possession is authority within this trusted process.
/// No serde, no public constructor, no Clone. Not a credential for a remote user.
pub struct Access{session:Rc<()>,role:Role}
pub struct Authorities{pub worker:Access,pub extractor:Access,pub reviewer:Access}
/// Valid only for the fact revision and session in which it was issued.
pub struct ReviewTicket{session:Rc<()>,fact_id:String,revision:u32}
/// Valid only for this exact session generation. Not a serialized snapshot.
pub struct SnapshotTicket{session:Rc<()>,generation:u64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{Registry(r::Error),ForeignSession,Forbidden,Stopped,Stale,Overflow,Calculation(shield::Error)}
pub struct Session{identity:Rc<()>,registry:r::Registry,generation:u64,stopped:bool}
impl Session{
    /// Trusted harness only: the host must distribute these handles separately.
    pub fn new(mode:Mode,scope:shield::Scope,as_of:Date)->Result<(Self,Authorities),Error>{
        let registry=r::Registry::new(mode,scope,as_of,vec![
            ("worker".into(),r::Role::Worker),("extractor".into(),r::Role::Extractor),
            ("reviewer".into(),r::Role::IndependentReviewer)]).map_err(Error::Registry)?;
        let identity=Rc::new(());
        let make=|role|Access{session:identity.clone(),role};
        let authorities=Authorities{worker:make(Role::Worker),extractor:make(Role::Extractor),reviewer:make(Role::Reviewer)};
        Ok((Self{identity,registry,generation:0,stopped:false},authorities))
    }
    fn authorize(&self,a:&Access,roles:&[Role])->Result<&'static str,Error>{
        if !Rc::ptr_eq(&self.identity,&a.session){return Err(Error::ForeignSession);}
        if self.stopped{return Err(Error::Stopped);}
        if !roles.contains(&a.role){return Err(Error::Forbidden);}
        Ok(match a.role{Role::Worker=>"worker",Role::Extractor=>"extractor",Role::Reviewer=>"reviewer"})
    }
    fn next(&self)->Result<u64,Error>{self.generation.checked_add(1).ok_or(Error::Overflow)}
    pub fn register(&mut self,a:&Access,key:r::Key)->Result<(),Error>{
        let actor=self.authorize(a,&[Role::Worker,Role::Extractor])?;let n=self.next()?;
        self.registry.register(actor,key).map_err(Error::Registry)?;self.generation=n;Ok(())
    }
    pub fn submit(&mut self,a:&Access,id:&str,o:r::Observation)->Result<(),Error>{
        let actor=self.authorize(a,&[Role::Worker,Role::Extractor])?;let n=self.next()?;
        self.registry.submit(actor,id,o).map_err(Error::Registry)?;self.generation=n;Ok(())
    }
    pub fn withdraw(&mut self,a:&Access,id:&str,observation:&str,reason:&str)->Result<(),Error>{
        let actor=self.authorize(a,&[Role::Worker,Role::Extractor])?;let n=self.next()?;
        self.registry.withdraw(actor,id,observation,reason).map_err(Error::Registry)?;self.generation=n;Ok(())
    }
    pub fn review(&mut self,a:&Access,id:&str,v:r::Review)->Result<ReviewTicket,Error>{
        let actor=self.authorize(a,&[Role::Reviewer])?;let n=self.next()?;let revision=v.expected_revision;
        self.registry.review(actor,id,v).map_err(Error::Registry)?;self.generation=n;
        Ok(ReviewTicket{session:self.identity.clone(),fact_id:id.into(),revision})
    }
    pub fn revoke(&mut self,a:&Access,id:&str,reason:&str)->Result<(),Error>{
        let actor=self.authorize(a,&[Role::Reviewer])?;let n=self.next()?;
        self.registry.revoke(actor,id,reason).map_err(Error::Registry)?;self.generation=n;Ok(())
    }
    /// Worker may permanently stop this session; not deletion or recall of copied data.
    pub fn stop(&mut self,a:&Access)->Result<(),Error>{
        self.authorize(a,&[Role::Worker])?;self.stopped=true;Ok(())
    }
    pub fn view(&self,a:&Access,id:&str)->Result<r::View,Error>{
        self.authorize(a,&[Role::Worker,Role::Extractor,Role::Reviewer])?;
        self.registry.view(id).map_err(Error::Registry)
    }
    /// A worker or independent reviewer may inspect a current review.
    pub fn checked_entry(&self,a:&Access,t:&ReviewTicket)->Result<shield::Entry,Error>{
        self.authorize(a,&[Role::Worker,Role::Reviewer])?;
        if !Rc::ptr_eq(&self.identity,&t.session){return Err(Error::ForeignSession);}
        let v=self.registry.view(&t.fact_id).map_err(Error::Registry)?;
        if v.revision!=t.revision||v.state!=r::State::Reviewed{return Err(Error::Stale);}
        self.registry.entry(&t.fact_id).map_err(Error::Registry)
    }
    pub fn snapshot_ticket(&self,a:&Access)->Result<SnapshotTicket,Error>{
        self.authorize(a,&[Role::Worker,Role::Reviewer])?;
        Ok(SnapshotTicket{session:self.identity.clone(),generation:self.generation})
    }
    pub fn check_current(&self,a:&Access,t:&SnapshotTicket)->Result<(),Error>{
        self.authorize(a,&[Role::Worker,Role::Reviewer])?;
        if !Rc::ptr_eq(&self.identity,&t.session){return Err(Error::ForeignSession);}
        if self.generation!=t.generation{return Err(Error::Stale);}
        Ok(())
    }
    /// Check and calculate under one immutable borrow. No cached inputs accepted.
    /// Returned report is a copy: consumers must check the associated ticket again.
    pub fn calculate(&self,a:&Access,t:&SnapshotTicket)->Result<shield::Report,Error>{
        self.check_current(a,t)?;
        let fresh=self.registry.snapshot().map_err(Error::Registry)?;
        shield::assess(&fresh).map_err(Error::Calculation)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::shield::{Scope,Currency,Basis};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn session()->(Session,Authorities){Session::new(Mode::Synthetic,Scope{ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),period_start:d(1),period_end:d(7),cycle_id:"week".into(),jurisdiction:"SYNTHETIC".into(),rule_version:Some("v1".into()),currency:Currency::Cny,basis:Basis::Net},d(14)).unwrap()}
    fn key(id:&str)->r::Key{r::Key{fact_id:id.into(),event_id:id.into(),kind:r::Kind::Dispatch}}
    fn obs(id:&str,amount:i64)->r::Observation{r::Observation{id:id.into(),source_ref:format!("src-{id}"),origin_group:id.into(),source_kind:r::SourceKind::WorkerStatement,amount_fen:Some(amount),recorded_on:d(8)}}
    fn review(revision:u32,ids:&[&str])->r::Review{r::Review{expected_revision:revision,observations:ids.iter().map(|s|s.to_string()).collect(),amount_fen:5000,review_ref:"review".into(),reviewed_on:d(10)}}
    fn sample()->(Session,Authorities){let(mut s,a)=session();s.register(&a.extractor,key("f")).unwrap();s.submit(&a.extractor,"f",obs("o",5000)).unwrap();(s,a)}
    #[test]fn extractor_cannot_review(){let(mut s,a)=sample();assert!(matches!(s.review(&a.extractor,"f",review(1,&["o"])),Err(Error::Forbidden)));}
    #[test]fn reviewer_cannot_submit(){let(mut s,a)=sample();assert_eq!(s.submit(&a.reviewer,"f",obs("x",5000)),Err(Error::Forbidden));}
    #[test]fn valid_review_ticket(){let(mut s,a)=sample();let t=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();assert_eq!(s.checked_entry(&a.worker,&t).unwrap().amount_fen,Some(5000));}
    #[test]fn extractor_cannot_read_review_ticket(){let(mut s,a)=sample();let t=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();assert_eq!(s.checked_entry(&a.extractor,&t),Err(Error::Forbidden));}
    #[test]fn foreign_access_denied(){let(mut s,_)=sample();let(_,b)=sample();assert_eq!(s.submit(&b.extractor,"f",obs("x",5000)),Err(Error::ForeignSession));}
    #[test]fn foreign_review_ticket_denied(){let(mut s,a)=sample();let(other,b)=sample();let t=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();assert_eq!(other.checked_entry(&b.worker,&t),Err(Error::ForeignSession));}
    #[test]fn same_value_new_observation_invalidates_ticket(){let(mut s,a)=sample();let t=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();s.submit(&a.worker,"f",obs("x",5000)).unwrap();assert_eq!(s.checked_entry(&a.worker,&t),Err(Error::Stale));}
    #[test]fn revoke_then_rereview_never_revives_old_ticket(){let(mut s,a)=sample();let old=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();s.revoke(&a.reviewer,"f","correct").unwrap();let new=s.review(&a.reviewer,"f",review(2,&["o"])).unwrap();assert_eq!(s.checked_entry(&a.worker,&old),Err(Error::Stale));assert!(s.checked_entry(&a.worker,&new).is_ok());}
    #[test]fn withdrawal_invalidates_ticket(){let(mut s,a)=sample();let t=s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();s.withdraw(&a.worker,"f","o","withdraw").unwrap();assert_eq!(s.checked_entry(&a.worker,&t),Err(Error::Stale));}
    #[test]fn snapshot_invalidated_by_new_fact(){let(mut s,a)=sample();let t=s.snapshot_ticket(&a.worker).unwrap();s.register(&a.worker,key("g")).unwrap();assert_eq!(s.calculate(&a.worker,&t),Err(Error::Stale));}
    #[test]fn snapshot_invalidated_by_review_even_same_revision(){let(mut s,a)=sample();let t=s.snapshot_ticket(&a.worker).unwrap();s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();assert_eq!(s.check_current(&a.worker,&t),Err(Error::Stale));}
    #[test]fn failed_mutation_keeps_snapshot(){let(mut s,a)=sample();let t=s.snapshot_ticket(&a.worker).unwrap();assert!(s.submit(&a.extractor,"f",obs("o",5000)).is_err());assert!(s.check_current(&a.worker,&t).is_ok());}
    #[test]fn fresh_calculation_preserves_abstention(){let(mut s,a)=sample();s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();let t=s.snapshot_ticket(&a.worker).unwrap();let x=s.calculate(&a.worker,&t).unwrap();assert_eq!(x.dispatch.reviewed_fen,5000);assert_eq!(x.reviewed_net_due_fen,None);}
    #[test]fn revoke_removes_reviewed_amount_on_fresh_calculation(){let(mut s,a)=sample();s.review(&a.reviewer,"f",review(1,&["o"])).unwrap();let old=s.snapshot_ticket(&a.worker).unwrap();s.revoke(&a.reviewer,"f","correct").unwrap();assert_eq!(s.calculate(&a.worker,&old),Err(Error::Stale));let new=s.snapshot_ticket(&a.worker).unwrap();assert_eq!(s.calculate(&a.worker,&new).unwrap().dispatch.reviewed_fen,0);}
    #[test]fn foreign_snapshot_denied(){let(s,a)=sample();let(other,b)=sample();let t=s.snapshot_ticket(&a.worker).unwrap();assert_eq!(other.calculate(&b.worker,&t),Err(Error::ForeignSession));}
    #[test]fn stopped_session_denies_access(){let(mut s,a)=sample();let t=s.snapshot_ticket(&a.worker).unwrap();s.stop(&a.worker).unwrap();assert_eq!(s.calculate(&a.worker,&t),Err(Error::Stopped));assert_eq!(s.view(&a.reviewer,"f"),Err(Error::Stopped));}
    #[test]fn extractor_cannot_stop(){let(mut s,a)=sample();assert_eq!(s.stop(&a.extractor),Err(Error::Forbidden));}
}
