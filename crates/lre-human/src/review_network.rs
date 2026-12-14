//! SHIELD-005A-5C-2: synthetic review commissioning, fact gate and separate settlement.
//! Trusted local harness only. No real assignment, payment, authentication or durable storage.
use crate::{investigation as inv,settlement as pay,Check};
use lre_core::{cohort::Mode,fact_registry as facts,fact_session as fs,procedure::Date,shield};
use std::{collections::BTreeMap,rc::Rc};
pub const MAX_ORDERS:usize=256;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{Worker,Extractor,Allocator,Reviewer,Finance}
pub struct Access{identity:Rc<()>,role:Role}
pub struct Authorities{pub worker:Access,pub extractor:Access,pub allocator:Access,pub reviewer:Access,pub finance:Access}
/// Private fields bind the proposal to the current session and facts, not to an AI assertion.
pub struct Proposal{ticket:fs::SnapshotTicket,task:inv::ReviewTask,probe_id:String}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{Commissioned,Accepted,Supported,Refuted,Unresolved}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Decision{Support(facts::Review),Refute{reason_ref:String},Unresolved{reason_ref:String}}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct OrderView{
    pub task_id:String,pub fact_id:String,pub revision:u32,pub probe_id:String,
    pub reviewer_id:String,pub minutes:u32,pub hourly_rate_fen:u64,pub reservation_fen:u64,pub status:Status,pub result_ref:Option<String>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ProposalView{pub fact_id:String,pub revision:u32,pub probe_id:String,pub reviewer_id:String,pub minutes:u32,pub hourly_rate_fen:u64,pub reserved_fen:u64}
struct Order{view:OrderView,ticket:fs::SnapshotTicket,terms:pay::Terms,accepted_on:Option<Date>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{
    RealDisabled,Invalid,Forbidden,Foreign,Stopped,Duplicate,Limit,Missing,
    NoEligibleProbe,Held(Vec<inv::ReviewHold>),InsufficientBudget,InsufficientTime,CommitmentsFrozen,
    InvalidState,WrongRevision,Fact(fs::Error),Investigation(inv::Error),Settlement(pay::Error),
}
pub struct Network{
    identity:Rc<()>,session:fs::Session,handles:fs::Authorities,as_of:Date,
    profile:inv::Reviewer,agreed_rate_fen:u64,remaining_fen:u64,remaining_minutes:u32,commitments_frozen:bool,
    orders:BTreeMap<String,Order>,stopped:bool,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
impl Network{
    /// Host must keep the five authorities separate; all identities are fictional.
    pub fn new(mode:Mode,scope:shield::Scope,as_of:Date,profile:inv::Reviewer,budget_fen:u64,agreed_rate_fen:u64)->Result<(Self,Authorities),Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        if agreed_rate_fen==0||!token(&profile.id)||["worker","extractor","allocator","finance"].contains(&profile.id.as_str()){return Err(Error::Invalid);}
        let(session,handles)=fs::Session::new(mode,scope,as_of).map_err(Error::Fact)?;
        let identity=Rc::new(());let a=|role|Access{identity:identity.clone(),role};
        let authorities=Authorities{worker:a(Role::Worker),extractor:a(Role::Extractor),allocator:a(Role::Allocator),reviewer:a(Role::Reviewer),finance:a(Role::Finance)};
        let remaining_minutes=profile.available_minutes;
        Ok((Self{identity,session,handles,as_of,profile,agreed_rate_fen,remaining_fen:budget_fen,remaining_minutes,commitments_frozen:false,orders:BTreeMap::new(),stopped:false},authorities))
    }
    fn role(&self,a:&Access,role:Role,protective:bool)->Result<(),Error>{
        if !Rc::ptr_eq(&self.identity,&a.identity){return Err(Error::Foreign);}
        if a.role!=role{return Err(Error::Forbidden);}
        if self.stopped&&!protective{return Err(Error::Stopped);}
        Ok(())
    }
    pub fn register(&mut self,a:&Access,key:facts::Key)->Result<(),Error>{
        self.role(a,Role::Extractor,false)?;self.session.register(&self.handles.extractor,key).map_err(Error::Fact)
    }
    pub fn submit(&mut self,a:&Access,id:&str,o:facts::Observation)->Result<(),Error>{
        self.role(a,Role::Extractor,false)?;self.session.submit(&self.handles.extractor,id,o).map_err(Error::Fact)
    }
    pub fn withdraw(&mut self,a:&Access,id:&str,observation:&str,reason:&str)->Result<(),Error>{
        self.role(a,Role::Worker,false)?;self.session.withdraw(&self.handles.worker,id,observation,reason).map_err(Error::Fact)
    }
    pub fn stop(&mut self,a:&Access)->Result<(),Error>{
        self.role(a,Role::Worker,false)?;self.session.stop(&self.handles.worker).map_err(Error::Fact)?;self.stopped=true;Ok(())
    }
    pub fn fact_view(&self,a:&Access,id:&str)->Result<facts::View,Error>{
        self.role(a,Role::Worker,false)?;self.session.view(&self.handles.worker,id).map_err(Error::Fact)
    }
    pub fn remaining_budget(&self,a:&Access)->Result<u64,Error>{
        self.role(a,Role::Finance,true)?;Ok(self.remaining_fen)
    }
    /// Only a proposal. Does not reserve funds, authorize evidence collection or confirm a fact.
    pub fn propose(&self,a:&Access,input:&inv::Input,probe_id:&str,mut task:inv::ReviewTask)->Result<Proposal,Error>{
        self.role(a,Role::Allocator,false)?;
        if input.fact_id!=task.fact_id||input.revision!=task.revision||task.scope!="facts"{return Err(Error::Invalid);}
        let v=self.session.view(&self.handles.worker,&task.fact_id).map_err(Error::Fact)?;
        if v.revision!=task.revision||v.state==facts::State::Reviewed{return Err(Error::WrongRevision);}
        let plan=inv::plan(input).map_err(Error::Investigation)?;
        let probe=plan.candidates.iter().find(|p|p.probe_id==probe_id).ok_or(Error::NoEligibleProbe)?;
        if task.minutes<probe.minutes{return Err(Error::InsufficientTime);}
        // Mandatory conflict exclusions cannot be removed by the allocator.
        for id in ["worker","extractor","allocator","finance"]{
            if !task.excluded_people.iter().any(|s|s==id){task.excluded_people.push(id.into());}
        }
        self.eligible(&task,v.revision)?;
        Ok(Proposal{ticket:self.session.snapshot_ticket(&self.handles.worker).map_err(Error::Fact)?,task,probe_id:probe_id.into()})
    }
    fn eligible(&self,t:&inv::ReviewTask,revision:u32)->Result<(),Error>{
        if self.commitments_frozen{return Err(Error::CommitmentsFrozen);}
        if t.rate_fen!=self.agreed_rate_fen||crate::reservation_fen(t.minutes,t.rate_fen)!=Some(t.reserved_fen){return Err(Error::Invalid);}
        if t.reserved_fen>self.remaining_fen{return Err(Error::InsufficientBudget);}
        if t.minutes>self.remaining_minutes{return Err(Error::InsufficientTime);}
        match inv::propose_review(Mode::Synthetic,t,&self.profile,revision,self.as_of){
            inv::ReviewPlan::Proposed{..}=>Ok(()),inv::ReviewPlan::Held(h)=>Err(Error::Held(h))
        }
    }
    pub fn inspect_proposal(&self,a:&Access,p:&Proposal)->Result<ProposalView,Error>{
        self.role(a,Role::Worker,false)?;
        self.session.check_current(&self.handles.worker,&p.ticket).map_err(Error::Fact)?;
        Ok(ProposalView{fact_id:p.task.fact_id.clone(),revision:p.task.revision,probe_id:p.probe_id.clone(),reviewer_id:self.profile.id.clone(),minutes:p.task.minutes,hourly_rate_fen:p.task.rate_fen,reserved_fen:p.task.reserved_fen})
    }
    /// Service recipient's separate approval; reserve simulated money and reviewer time once.
    pub fn commission(&mut self,a:&Access,task_id:&str,p:Proposal)->Result<OrderView,Error>{
        self.role(a,Role::Worker,false)?;
        if !token(task_id){return Err(Error::Invalid);}
        if self.orders.len()>=MAX_ORDERS{return Err(Error::Limit);}
        if self.orders.contains_key(task_id)||self.orders.values().any(|o|o.view.fact_id==p.task.fact_id&&o.view.revision==p.task.revision){return Err(Error::Duplicate);}
        self.session.check_current(&self.handles.worker,&p.ticket).map_err(Error::Fact)?;
        let v=self.session.view(&self.handles.worker,&p.task.fact_id).map_err(Error::Fact)?;
        if v.revision!=p.task.revision||v.state==facts::State::Reviewed{return Err(Error::WrongRevision);}
        self.eligible(&p.task,v.revision)?;
        let view=OrderView{task_id:task_id.into(),fact_id:p.task.fact_id,revision:p.task.revision,probe_id:p.probe_id,
            reviewer_id:self.profile.id.clone(),minutes:p.task.minutes,hourly_rate_fen:p.task.rate_fen,reservation_fen:p.task.reserved_fen,status:Status::Commissioned,result_ref:None};
        let terms=pay::Terms{scope:pay::Scope{settlement_id:format!("settle-{task_id}"),task_id:task_id.into(),
            worker_id:self.profile.id.clone(),payer_id:"synthetic-network".into(),agreement_revision:format!("fact-v{}",view.revision)},
            hourly_rate_fen:p.task.rate_fen,reserved_fen:p.task.reserved_fen,agreement:Check::Confirmed,
            same_amount_basis:Check::Unknown,snapshot_complete:Check::Unknown};
        self.remaining_fen-=p.task.reserved_fen;self.remaining_minutes-=p.task.minutes;
        self.orders.insert(task_id.into(),Order{view:view.clone(),ticket:p.ticket,terms,accepted_on:None});
        Ok(view)
    }
    /// Frozen order terms, not a current fact or valid authorization to continue.
    pub fn inspect_order(&self,a:&Access,id:&str)->Result<OrderView,Error>{
        if a.role==Role::Reviewer{self.role(a,Role::Reviewer,false)?;}else{self.role(a,Role::Worker,false)?;}
        Ok(self.orders.get(id).ok_or(Error::Missing)?.view.clone())
    }
    pub fn accept(&mut self,a:&Access,id:&str)->Result<(),Error>{
        self.role(a,Role::Reviewer,false)?;
        let o=self.orders.get_mut(id).ok_or(Error::Missing)?;
        if o.view.status!=Status::Commissioned{return Err(Error::InvalidState);}
        self.session.check_current(&self.handles.worker,&o.ticket).map_err(Error::Fact)?;
        o.view.status=Status::Accepted;o.accepted_on=Some(self.as_of);Ok(())
    }
    /// A commissioned probe never proves the fact. Explicit human review must cover all
    /// current observations, and the fact registry independently enforces its own gates.
    pub fn finish(&mut self,a:&Access,id:&str,decision:Decision)->Result<Option<fs::ReviewTicket>,Error>{
        self.role(a,Role::Reviewer,false)?;
        let o=self.orders.get_mut(id).ok_or(Error::Missing)?;
        if o.view.status!=Status::Accepted{return Err(Error::InvalidState);}
        self.session.check_current(&self.handles.worker,&o.ticket).map_err(Error::Fact)?;
        let ticket=match decision{
            Decision::Support(r)=>{
                if r.expected_revision!=o.view.revision||r.reviewed_on<o.accepted_on.ok_or(Error::InvalidState)?{return Err(Error::WrongRevision);}
                let reference=r.review_ref.clone();
                let t=self.session.review(&self.handles.reviewer,&o.view.fact_id,r).map_err(Error::Fact)?;
                o.view.status=Status::Supported;o.view.result_ref=Some(reference);Some(t)
            }
            Decision::Refute{reason_ref}=>{if !token(&reason_ref){return Err(Error::Invalid);}o.view.status=Status::Refuted;o.view.result_ref=Some(reason_ref);None}
            Decision::Unresolved{reason_ref}=>{if !token(&reason_ref){return Err(Error::Invalid);}o.view.status=Status::Unresolved;o.view.result_ref=Some(reason_ref);None}
        };
        Ok(ticket)
    }
    pub fn calculate(&self,a:&Access)->Result<shield::Report,Error>{
        self.role(a,Role::Worker,false)?;
        let t=self.session.snapshot_ticket(&self.handles.worker).map_err(Error::Fact)?;
        self.session.calculate(&self.handles.worker,&t).map_err(Error::Fact)
    }
    pub fn checked_entry(&self,a:&Access,t:&fs::ReviewTicket)->Result<shield::Entry,Error>{
        self.role(a,Role::Worker,false)?;self.session.checked_entry(&self.handles.worker,t).map_err(Error::Fact)
    }
    pub fn revoke(&mut self,a:&Access,id:&str,reason:&str)->Result<(),Error>{
        self.role(a,Role::Reviewer,false)?;self.session.revoke(&self.handles.reviewer,id,reason).map_err(Error::Fact)
    }
    /// Independent financial reconciliation remains available after stop or stale review.
    /// Caller supplies independently confirmed work/payment facts; no outcome-based deductions.
    /// Reservation remains charged conservatively; no money is transferred or released.
    pub fn settlement_scope(&self,a:&Access,id:&str)->Result<pay::Scope,Error>{
        self.role(a,Role::Finance,true)?;Ok(self.orders.get(id).ok_or(Error::Missing)?.terms.scope.clone())
    }
    pub fn reconcile(&mut self,a:&Access,id:&str,basis:Check,complete:Check,work:&[pay::Work],payments:&[pay::Payment],as_of:Date)->Result<pay::Report,Error>{
        self.role(a,Role::Finance,true)?;
        let o=self.orders.get(id).ok_or(Error::Missing)?;
        // No fictitious pre-commission work or pre-commission settlement time.
        // Work performed during a disputed or interrupted assignment is not dropped.
        if as_of<self.as_of||work.iter().any(|w|w.worked_on<self.as_of)||payments.iter().any(|p|p.recorded_on<self.as_of){return Err(Error::Invalid);}
        let mut terms=o.terms.clone();terms.same_amount_basis=basis;terms.snapshot_complete=complete;
        let report=pay::reconcile(&terms,work,payments,as_of).map_err(Error::Settlement)?;
        if report.stop_new_commitments{self.commitments_frozen=true;}
        Ok(report)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use inv::{Prediction,Observation,Hypothesis,Probe,Input,ReviewTask,Reviewer};
    use shield::{Scope,Basis,Currency};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn setup(budget:u64)->(Network,Authorities){
        let profile=Reviewer{id:"independent".into(),scope:"facts".into(),human:Check::Confirmed,qualified:Check::Confirmed,independent:Check::Confirmed,willing:Check::Confirmed,available_minutes:60,valid_until:d(14)};
        let(mut n,a)=Network::new(Mode::Synthetic,Scope{ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),period_start:d(1),period_end:d(7),cycle_id:"week".into(),jurisdiction:"SYNTHETIC".into(),rule_version:Some("v1".into()),currency:Currency::Cny,basis:Basis::Net},d(14),profile,budget,12000).unwrap();
        n.register(&a.extractor,facts::Key{fact_id:"f".into(),event_id:"e".into(),kind:facts::Kind::Dispatch}).unwrap();
        n.submit(&a.extractor,"f",obs("o",5000)).unwrap();(n,a)
    }
    fn obs(id:&str,value:i64)->facts::Observation{facts::Observation{id:id.into(),source_ref:format!("src-{id}"),origin_group:id.into(),source_kind:facts::SourceKind::SettlementRecord,amount_fen:Some(value),recorded_on:d(8)}}
    fn input(rev:u32)->Input{Input{mode:Mode::Synthetic,fact_id:"f".into(),revision:rev,hypotheses:vec![
        Hypothesis{id:"h1".into(),predictions:BTreeMap::from([("q".into(),Prediction::Yes)])},
        Hypothesis{id:"h2".into(),predictions:BTreeMap::from([("q".into(),Prediction::No)])}],
        probes:vec![Probe{id:"q".into(),observation:Observation::Unknown,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes:10,source_ref:None}]}}
    fn task(rev:u32)->ReviewTask{ReviewTask{fact_id:"f".into(),revision:rev,excluded_people:vec![],scope:"facts".into(),minutes:30,rate_fen:12000,reserved_fen:6000,funding:Check::Confirmed,agreement:Check::Confirmed,material_permission:Check::Confirmed}}
    fn proposal(n:&Network,a:&Authorities)->Proposal{n.propose(&a.allocator,&input(1),"q",task(1)).unwrap()}
    fn order(n:&mut Network,a:&Authorities){let p=proposal(n,a);n.commission(&a.worker,"t",p).unwrap();n.accept(&a.reviewer,"t").unwrap();}
    fn review()->facts::Review{facts::Review{expected_revision:1,observations:vec!["o".into()],amount_fen:5000,review_ref:"review".into(),reviewed_on:d(14)}}
    fn work(n:&Network,a:&Authorities)->pay::Work{pay::Work{id:"work".into(),scope:n.settlement_scope(&a.finance,"t").unwrap(),kind:pay::WorkKind::Research,worked_on:d(14),reported_minutes:30,confirmed_minutes:30,disputed_minutes:0,confirmed_due_fen:Some(6000),disputed_claim_fen:None,due_on:Some(d(14)),evidence_ref:"work-record".into(),human_review:Check::Confirmed}}
    fn amount(n:&mut Network,a:&Authorities)->u64{let w=work(n,a);n.reconcile(&a.finance,"t",Check::Confirmed,Check::Confirmed,&[w],&[],d(14)).unwrap().known_unreconciled_fen}
    #[test]fn proposal_does_not_reserve_or_review(){let(n,a)=setup(6000);let _=proposal(&n,&a);assert_eq!(n.remaining_budget(&a.finance).unwrap(),6000);assert_eq!(n.fact_view(&a.worker,"f").unwrap().state,facts::State::Reported);}
    #[test]fn allocator_cannot_commission(){let(mut n,a)=setup(6000);let p=proposal(&n,&a);assert_eq!(n.commission(&a.allocator,"t",p),Err(Error::Forbidden));}
    #[test]fn reviewer_cannot_allocate(){let(n,a)=setup(6000);assert!(matches!(n.propose(&a.reviewer,&input(1),"q",task(1)),Err(Error::Forbidden)));}
    #[test]fn budget_and_probe_gates(){let(n,a)=setup(5999);assert!(matches!(n.propose(&a.allocator,&input(1),"q",task(1)),Err(Error::InsufficientBudget)));let(n,a)=setup(6000);assert!(matches!(n.propose(&a.allocator,&input(1),"bad",task(1)),Err(Error::NoEligibleProbe)));}
    #[test]fn blocked_probe_cannot_commission(){let(n,a)=setup(6000);let mut i=input(1);i.probes[0].permission=Check::Unknown;assert!(matches!(n.propose(&a.allocator,&i,"q",task(1)),Err(Error::NoEligibleProbe)));}
    #[test]fn cross_session_proposal_rejected(){let(n,a)=setup(6000);let(mut m,b)=setup(6000);assert_eq!(m.commission(&b.worker,"t",proposal(&n,&a)),Err(Error::Fact(fs::Error::ForeignSession)));}
    #[test]fn foreign_actor_rejected(){let(mut n,_)=setup(6000);let(_,b)=setup(6000);assert_eq!(n.stop(&b.worker),Err(Error::Foreign));}
    #[test]fn stale_proposal_rejected_without_reserve(){let(mut n,a)=setup(6000);let p=proposal(&n,&a);n.submit(&a.extractor,"f",obs("new",5000)).unwrap();assert_eq!(n.commission(&a.worker,"t",p),Err(Error::Fact(fs::Error::Stale)));assert_eq!(n.remaining_budget(&a.finance).unwrap(),6000);}
    #[test]fn duplicate_fact_revision_no_double_reserve(){let(mut n,a)=setup(12000);let p=proposal(&n,&a);let q=proposal(&n,&a);n.commission(&a.worker,"t",p).unwrap();assert_eq!(n.commission(&a.worker,"t2",q),Err(Error::Duplicate));assert_eq!(n.remaining_budget(&a.finance).unwrap(),6000);}
    #[test]fn acceptance_required(){let(mut n,a)=setup(6000);let p=proposal(&n,&a);n.commission(&a.worker,"t",p).unwrap();assert!(matches!(n.finish(&a.reviewer,"t",Decision::Support(review())),Err(Error::InvalidState)));}
    #[test]fn allocator_cannot_finish(){let(mut n,a)=setup(6000);order(&mut n,&a);assert!(matches!(n.finish(&a.allocator,"t",Decision::Support(review())),Err(Error::Forbidden)));}
    #[test]fn full_chain_review_and_calculation(){let(mut n,a)=setup(6000);order(&mut n,&a);let t=n.finish(&a.reviewer,"t",Decision::Support(review())).unwrap().unwrap();assert_eq!(n.checked_entry(&a.worker,&t).unwrap().amount_fen,Some(5000));let r=n.calculate(&a.worker).unwrap();assert_eq!(r.dispatch.reviewed_fen,5000);assert_eq!(r.reviewed_net_due_fen,None);assert_eq!(amount(&mut n,&a),6000);}
    #[test]fn adverse_and_unknown_outcomes_paid_same(){for decision in [Decision::Refute{reason_ref:"refute".into()},Decision::Unresolved{reason_ref:"unknown".into()}]{let(mut n,a)=setup(6000);order(&mut n,&a);assert!(n.finish(&a.reviewer,"t",decision).unwrap().is_none());assert_eq!(n.fact_view(&a.worker,"f").unwrap().state,facts::State::Reported);assert_eq!(amount(&mut n,&a),6000);}}
    #[test]fn stale_review_still_settles(){let(mut n,a)=setup(6000);order(&mut n,&a);n.submit(&a.extractor,"f",obs("new",6000)).unwrap();assert!(matches!(n.finish(&a.reviewer,"t",Decision::Support(review())),Err(Error::Fact(fs::Error::Stale))));assert_eq!(amount(&mut n,&a),6000);}
    #[test]fn stopped_session_still_settles(){let(mut n,a)=setup(6000);order(&mut n,&a);n.stop(&a.worker).unwrap();assert!(matches!(n.finish(&a.reviewer,"t",Decision::Support(review())),Err(Error::Stopped)));assert_eq!(amount(&mut n,&a),6000);}
    #[test]fn finance_cannot_review_and_allocator_cannot_settle(){let(mut n,a)=setup(6000);order(&mut n,&a);assert!(matches!(n.finish(&a.finance,"t",Decision::Support(review())),Err(Error::Forbidden)));assert_eq!(n.reconcile(&a.allocator,"t",Check::Confirmed,Check::Confirmed,&[],&[],d(14)),Err(Error::Forbidden));}
    #[test]fn review_gate_rejects_invented_amount(){let(mut n,a)=setup(6000);order(&mut n,&a);let mut r=review();r.amount_fen=6000;assert!(matches!(n.finish(&a.reviewer,"t",Decision::Support(r)),Err(Error::Fact(fs::Error::Registry(facts::Error::ConflictOrUnknown)))));assert_eq!(amount(&mut n,&a),6000);}
    #[test]fn settlement_does_not_cap_accrued_obligation(){let(mut n,a)=setup(6000);order(&mut n,&a);let mut w=work(&n,&a);w.confirmed_due_fen=Some(7000);let r=n.reconcile(&a.finance,"t",Check::Confirmed,Check::Confirmed,&[w],&[],d(14)).unwrap();assert_eq!(r.known_unreconciled_fen,7000);assert!(r.stop_new_commitments);}
    #[test]fn allocator_cannot_change_agreed_rate(){let(n,a)=setup(6000);let mut t=task(1);t.rate_fen=6000;t.reserved_fen=3000;assert!(matches!(n.propose(&a.allocator,&input(1),"q",t),Err(Error::Invalid)));}
    #[test]fn probe_time_cannot_be_undercut(){let(n,a)=setup(6000);let mut t=task(1);t.minutes=5;t.reserved_fen=1000;assert!(matches!(n.propose(&a.allocator,&input(1),"q",t),Err(Error::InsufficientTime)));}
    #[test]fn worker_can_inspect_frozen_terms(){let(n,a)=setup(6000);let p=proposal(&n,&a);let v=n.inspect_proposal(&a.worker,&p).unwrap();assert_eq!((v.minutes,v.hourly_rate_fen,v.reserved_fen),(30,12000,6000));assert_eq!(n.inspect_proposal(&a.allocator,&p),Err(Error::Forbidden));}
    #[test]fn freeze_blocks_new_commitment_not_settlement(){let(mut n,a)=setup(12000);order(&mut n,&a);assert_eq!(amount(&mut n,&a),6000);n.submit(&a.extractor,"f",obs("new",5000)).unwrap();assert!(matches!(n.propose(&a.allocator,&input(2),"q",task(2)),Err(Error::CommitmentsFrozen)));assert_eq!(amount(&mut n,&a),6000);}
    #[test]fn reviewer_can_inspect_terms_before_accepting(){let(mut n,a)=setup(6000);let p=proposal(&n,&a);n.commission(&a.worker,"t",p).unwrap();let v=n.inspect_order(&a.reviewer,"t").unwrap();assert_eq!((v.minutes,v.hourly_rate_fen,v.reservation_fen),(30,12000,6000));assert_eq!(v.status,Status::Commissioned);assert_eq!(n.inspect_order(&a.allocator,"t"),Err(Error::Forbidden));}
    #[test]fn stale_ticket_after_revocation(){let(mut n,a)=setup(6000);order(&mut n,&a);let t=n.finish(&a.reviewer,"t",Decision::Support(review())).unwrap().unwrap();n.revoke(&a.reviewer,"f","recheck").unwrap();assert_eq!(n.checked_entry(&a.worker,&t),Err(Error::Fact(fs::Error::Stale)));assert_eq!(amount(&mut n,&a),6000);}
}
