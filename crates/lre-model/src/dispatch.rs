//! EXPOSE-006J/K synthetic resource ledger and local replay gate. No network or payments.
use crate::{capability::Dossier,routing::{self,Request,Route,Candidate,Gate,Mode,EvidenceKind}};
use std::{collections::{BTreeMap,BTreeSet},rc::Rc};
use crate::{ModelExecutor,ReplayAdapter,RawAdapterReply,AdapterError,ExecutionError};
use lre_human::expose_contract::{SourceSegment,ModelOutput,validate_request_context};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{Registrar,Worker,Allocator,Finance}
pub struct Access{identity:Rc<()>,role:Role}
pub struct Authorities{pub registrar:Access,pub worker:Access,pub allocator:Access,pub finance:Access}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Task{pub id:String,pub material_revision:String,pub request:Request}
struct Registered{dossier:Dossier,expires:u64,revoked:bool}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{Reserved,Started,CompletedCandidate,Withheld,Cancelled}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Order{pub id:String,pub task_id:String,pub material_revision:String,pub run_id:String,
    pub candidate:Candidate,pub minutes:u32,pub state:State}
pub struct CandidateTicket{identity:Rc<()>,order_id:String,output:ModelOutput}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReplayFailure{Dispatch,Execution(ExecutionError)}
pub struct Proposal{identity:Rc<()>,generation:u64,task_id:String,material_revision:String,run_id:String,candidate:Candidate,minutes:u32}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Balance{pub free_micro_usd:u64,pub free_minutes:u32,pub reserved_micro_usd:u64,pub reserved_minutes:u32,
    pub consumed_micro_usd:u64,pub consumed_minutes:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Foreign,Forbidden,Invalid,Duplicate,Missing,Stale,NotEligible,Limit,Overflow,State,Invariant,Routing(routing::Error)}
pub struct Pool{
    identity:Rc<()>,now:u64,generation:u64,initial_money:u64,initial_minutes:u32,
    free_money:u64,free_minutes:u32,consumed_money:u64,consumed_minutes:u32,
    dossiers:BTreeMap<String,Registered>,tasks:BTreeMap<String,Task>,orders:BTreeMap<String,Order>,
    revisions:BTreeSet<(String,String)>,materials:BTreeMap<String,Vec<SourceSegment>>,
}
impl Pool{
    pub fn new(mode:Mode,now:u64,money:u64,minutes:u32)->Result<(Self,Authorities),Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        let identity=Rc::new(());let access=|role|Access{identity:identity.clone(),role};
        let a=Authorities{registrar:access(Role::Registrar),worker:access(Role::Worker),allocator:access(Role::Allocator),finance:access(Role::Finance)};
        Ok((Self{identity,now,generation:0,initial_money:money,initial_minutes:minutes,free_money:money,free_minutes:minutes,
            consumed_money:0,consumed_minutes:0,dossiers:BTreeMap::new(),tasks:BTreeMap::new(),orders:BTreeMap::new(),revisions:BTreeSet::new(),materials:BTreeMap::new()},a))
    }
    fn role(&self,a:&Access,r:Role)->Result<(),Error>{
        if !Rc::ptr_eq(&self.identity,&a.identity){return Err(Error::Foreign);}
        if a.role!=r{return Err(Error::Forbidden);}Ok(())
    }
    fn bump(&mut self)->Result<(),Error>{self.generation=self.generation.checked_add(1).ok_or(Error::Overflow)?;Ok(())}
    pub fn advance(&mut self,a:&Access,now:u64)->Result<(),Error>{self.role(a,Role::Registrar)?;
        if now<self.now{return Err(Error::Invalid);}self.bump()?;self.now=now;Ok(())}
    pub fn register(&mut self,a:&Access,d:Dossier,expires:u64)->Result<(),Error>{
        self.role(a,Role::Registrar)?;
        if expires<self.now{return Err(Error::Invalid);}
        if self.dossiers.len()>=256{return Err(Error::Limit);}
        if self.dossiers.contains_key(d.run_id()){return Err(Error::Duplicate);}
        // One live dossier per adapter and class. Replace only after explicit revocation or expiry.
        if self.dossiers.values().any(|x|!x.revoked&&x.expires>=self.now&&
            x.dossier.profile().descriptor.adapter_id==d.profile().descriptor.adapter_id&&x.dossier.profile().class==d.profile().class){return Err(Error::Duplicate);}
        self.bump()?;self.dossiers.insert(d.run_id().into(),Registered{dossier:d,expires,revoked:false});Ok(())
    }
    pub fn revoke(&mut self,a:&Access,run_id:&str)->Result<(),Error>{
        self.role(a,Role::Registrar)?;
        if self.dossiers.get(run_id).ok_or(Error::Missing)?.revoked{return Err(Error::State);}
        self.bump()?;self.dossiers.get_mut(run_id).ok_or(Error::Missing)?.revoked=true;Ok(())
    }
    fn valid_task(t:&Task)->bool{crate::valid_label(&t.id)&&crate::valid_label(&t.material_revision)&&
        t.request.mode==Mode::Synthetic&&t.request.evidence==EvidenceKind::SyntheticAssumption}
    pub fn submit(&mut self,a:&Access,t:Task)->Result<(),Error>{
        self.role(a,Role::Worker)?;
        if !Self::valid_task(&t){return Err(Error::Invalid);}
        if self.tasks.len()>=256{return Err(Error::Limit);}
        if self.tasks.contains_key(&t.id){return Err(Error::Duplicate);}
        if self.revisions.len()>=1024{return Err(Error::Limit);}
        self.bump()?;self.revisions.insert((t.id.clone(),t.material_revision.clone()));self.tasks.insert(t.id.clone(),t);Ok(())
    }
    pub fn revise(&mut self,a:&Access,t:Task)->Result<(),Error>{
        self.role(a,Role::Worker)?;
        if !Self::valid_task(&t){return Err(Error::Invalid);}
        if self.tasks.get(&t.id).ok_or(Error::Missing)?.material_revision==t.material_revision{return Err(Error::Invalid);}
        // Every prior material revision is retired, even if no order used it.
        if self.revisions.contains(&(t.id.clone(),t.material_revision.clone())){return Err(Error::Invalid);}
        if self.revisions.len()>=1024{return Err(Error::Limit);}
        self.bump()?;self.materials.remove(&t.id);self.revisions.insert((t.id.clone(),t.material_revision.clone()));self.tasks.insert(t.id.clone(),t);Ok(())
    }
    /// One immutable synthetic source snapshot per material revision; no real data.
    pub fn attach_material(&mut self,a:&Access,task_id:&str,revision:&str,segments:Vec<SourceSegment>)->Result<(),Error>{
        self.role(a,Role::Worker)?;
        let t=self.tasks.get(task_id).ok_or(Error::Missing)?;
        if t.material_revision!=revision{return Err(Error::Stale);}
        if self.materials.contains_key(task_id)||self.orders.values().any(|o|o.task_id==task_id&&o.material_revision==revision){return Err(Error::Duplicate);}
        validate_request_context(task_id,&segments).map_err(|_|Error::Invalid)?;
        self.bump()?;self.materials.insert(task_id.into(),segments);Ok(())
    }
    fn blocked(&self,task:&Task)->bool{
        self.orders.values().any(|o|o.task_id==task.id&&(matches!(o.state,State::Reserved|State::Started)||
            (o.material_revision==task.material_revision&&o.state!=State::Cancelled)))
    }
    fn available(&self,id:&str)->bool{self.dossiers.get(id).is_some_and(|x|!x.revoked&&x.expires>=self.now)}
    fn select(&self,t:&Task)->Result<(String,Candidate,u32),Error>{
        let mut r=t.request.clone();r.remaining_micro_usd=r.remaining_micro_usd.min(self.free_money);
        let ds:Vec<_>=self.dossiers.iter().filter(|(id,x)|self.available(id)&&x.dossier.review_minutes()<=self.free_minutes).collect();
        let p:Vec<_>=ds.iter().map(|(_,x)|x.dossier.profile().clone()).collect();
        let plan=routing::propose(&r,&p).map_err(Error::Routing)?;
        let c=match plan.route{Route::Proposed(c)=>c,_=>return Err(Error::NotEligible)};
        let(id,x)=ds.into_iter().find(|(_,x)|x.dossier.profile().descriptor.adapter_id==c.adapter_id&&x.dossier.profile().class==r.class).ok_or(Error::Missing)?;
        Ok((id.clone(),c,x.dossier.review_minutes()))
    }
    pub fn propose(&self,a:&Access,task_id:&str)->Result<Proposal,Error>{
        self.role(a,Role::Allocator)?;
        let t=self.tasks.get(task_id).ok_or(Error::Missing)?;
        if self.blocked(t){return Err(Error::Duplicate);}
        let(id,c,m)=self.select(t)?;
        Ok(Proposal{identity:self.identity.clone(),generation:self.generation,task_id:t.id.clone(),material_revision:t.material_revision.clone(),run_id:id,candidate:c,minutes:m})
    }
    pub fn inspect(&self,a:&Access,p:&Proposal)->Result<(Candidate,u32),Error>{
        self.role(a,Role::Worker)?;
        if !Rc::ptr_eq(&p.identity,&self.identity){return Err(Error::Foreign);}
        if p.generation!=self.generation{return Err(Error::Stale);}
        Ok((p.candidate.clone(),p.minutes))
    }
    /// Separate worker approval reserves both simulated money and review time atomically.
    pub fn reserve(&mut self,a:&Access,id:&str,p:Proposal)->Result<Order,Error>{
        self.role(a,Role::Worker)?;
        if !Rc::ptr_eq(&p.identity,&self.identity){return Err(Error::Foreign);}
        if p.generation!=self.generation{return Err(Error::Stale);}
        if !crate::valid_label(id){return Err(Error::Invalid);}
        if self.orders.len()>=256{return Err(Error::Limit);}
        let t=self.tasks.get(&p.task_id).ok_or(Error::Missing)?;
        if self.orders.contains_key(id)||self.blocked(t){return Err(Error::Duplicate);}
        let(run,c,m)=self.select(t)?;
        if t.material_revision!=p.material_revision||run!=p.run_id||c!=p.candidate||m!=p.minutes{return Err(Error::Stale);}
        let money=self.free_money.checked_sub(c.attempt_micro_usd).ok_or(Error::NotEligible)?;
        let minutes=self.free_minutes.checked_sub(m).ok_or(Error::NotEligible)?;
        self.bump()?;self.free_money=money;self.free_minutes=minutes;
        let o=Order{id:id.into(),task_id:p.task_id,material_revision:p.material_revision,run_id:run,candidate:c,minutes:m,state:State::Reserved};
        self.orders.insert(id.into(),o.clone());Ok(o)
    }
    fn current(&self,o:&Order)->bool{
        let Some(t)=self.tasks.get(&o.task_id)else{return false;};
        let Some(x)=self.dossiers.get(&o.run_id)else{return false;};
        let p=x.dossier.profile();
        self.available(&o.run_id)&&t.material_revision==o.material_revision&&t.request.classification_confirmed==Gate::Confirmed&&
            t.request.minimized==Gate::Confirmed&&t.request.review_available==Gate::Confirmed&&
            (p.locality!=routing::Locality::Remote||t.request.remote_processing==Gate::Confirmed)&&
            t.request.permissions.iter().any(|a|a.descriptor==p.descriptor&&a.config_revision==p.config_revision&&a.locality==p.locality&&a.processing==Gate::Confirmed)
    }
    pub fn start(&mut self,a:&Access,id:&str)->Result<(),Error>{
        self.role(a,Role::Allocator)?;
        let o=self.orders.get(id).ok_or(Error::Missing)?;
        if o.state!=State::Reserved{return Err(Error::State);}
        if !self.current(o){return Err(Error::Stale);}
        self.bump()?;self.orders.get_mut(id).ok_or(Error::Missing)?.state=State::Started;Ok(())
    }
    /// No money actually spent. Hold the entire estimate once started, even if unusable.
    pub fn finish(&mut self,a:&Access,id:&str)->Result<State,Error>{
        self.role(a,Role::Allocator)?;
        let o=self.orders.get(id).ok_or(Error::Missing)?;
        if o.state!=State::Started{return Err(Error::State);}
        let state=if self.current(o){State::CompletedCandidate}else{State::Withheld};
        let money=self.consumed_money.checked_add(o.candidate.attempt_micro_usd).ok_or(Error::Overflow)?;
        let minutes=self.consumed_minutes.checked_add(o.minutes).ok_or(Error::Overflow)?;
        self.bump()?;self.consumed_money=money;self.consumed_minutes=minutes;
        self.orders.get_mut(id).ok_or(Error::Missing)?.state=state;Ok(state)
    }
    pub fn cancel(&mut self,a:&Access,id:&str)->Result<(),Error>{
        self.role(a,Role::Worker)?;
        let o=self.orders.get(id).ok_or(Error::Missing)?;
        let (money,minutes,state,used_money,used_minutes)=match o.state{
            State::Reserved=>(self.free_money.checked_add(o.candidate.attempt_micro_usd).ok_or(Error::Overflow)?,
                self.free_minutes.checked_add(o.minutes).ok_or(Error::Overflow)?,State::Cancelled,self.consumed_money,self.consumed_minutes),
            State::Started=>(self.free_money,self.free_minutes,State::Withheld,
                self.consumed_money.checked_add(o.candidate.attempt_micro_usd).ok_or(Error::Overflow)?,
                self.consumed_minutes.checked_add(o.minutes).ok_or(Error::Overflow)?),
            _=>return Err(Error::State),
        };
        self.bump()?;self.free_money=money;self.free_minutes=minutes;self.consumed_money=used_money;self.consumed_minutes=used_minutes;
        self.orders.get_mut(id).ok_or(Error::Missing)?.state=state;Ok(())
    }
    /// Independently reconstruct reserves and consumed resources from orders, not residuals.
    pub fn balance(&self,a:&Access)->Result<Balance,Error>{
        self.role(a,Role::Finance)?;
        let(mut rm,mut rt,mut cm,mut ct)=(0u64,0u32,0u64,0u32);
        for o in self.orders.values(){
            let (m,t)=match o.state{
                State::Reserved|State::Started=>(&mut rm,&mut rt),
                State::CompletedCandidate|State::Withheld=>(&mut cm,&mut ct),
                State::Cancelled=>continue,
            };
            *m=m.checked_add(o.candidate.attempt_micro_usd).ok_or(Error::Invariant)?;
            *t=t.checked_add(o.minutes).ok_or(Error::Invariant)?;
        }
        if cm!=self.consumed_money||ct!=self.consumed_minutes||
            self.free_money.checked_add(rm).and_then(|v|v.checked_add(cm))!=Some(self.initial_money)||
            self.free_minutes.checked_add(rt).and_then(|v|v.checked_add(ct))!=Some(self.initial_minutes){return Err(Error::Invariant);}
        Ok(Balance{free_micro_usd:self.free_money,free_minutes:self.free_minutes,reserved_micro_usd:rm,reserved_minutes:rt,consumed_micro_usd:cm,consumed_minutes:ct})
    }
    /// Explicit protective sweep after a revocation, expiry or revision.
    /// Reserved work releases; started work remains charged and is withheld.
    pub fn reap_stale(&mut self,a:&Access)->Result<usize,Error>{
        self.role(a,Role::Finance)?;
        let ids:Vec<_>=self.orders.values().filter(|o|matches!(o.state,State::Reserved|State::Started)&&!self.current(o)).map(|o|o.id.clone()).collect();
        let(mut fm,mut ft,mut cm,mut ct)=(self.free_money,self.free_minutes,self.consumed_money,self.consumed_minutes);
        for id in &ids{
            let o=&self.orders[id];
            let(m,t)=if o.state==State::Reserved{(&mut fm,&mut ft)}else{(&mut cm,&mut ct)};
            *m=m.checked_add(o.candidate.attempt_micro_usd).ok_or(Error::Invariant)?;
            *t=t.checked_add(o.minutes).ok_or(Error::Invariant)?;
        }
        if !ids.is_empty(){
            self.bump()?;self.free_money=fm;self.free_minutes=ft;self.consumed_money=cm;self.consumed_minutes=ct;
            for id in &ids{let o=self.orders.get_mut(id).ok_or(Error::Invariant)?;o.state=if o.state==State::Reserved{State::Cancelled}else{State::Withheld};}
        }
        Ok(ids.len())
    }
    /// Only local ReplayAdapter, with the exact frozen task material. Never a network call.
    /// Failure is charged conservatively and cannot create a candidate ticket.
    pub fn execute_replay(&mut self,a:&Access,id:&str,reply:Result<RawAdapterReply,AdapterError>)->Result<CandidateTicket,ReplayFailure>{
        self.role(a,Role::Allocator).map_err(|_|ReplayFailure::Dispatch)?;
        let o=self.orders.get(id).ok_or(ReplayFailure::Dispatch)?;
        if o.state!=State::Reserved||!self.current(o){return Err(ReplayFailure::Dispatch);}
        let segments=self.materials.get(&o.task_id).ok_or(ReplayFailure::Dispatch)?.clone();
        let task_id=o.task_id.clone();
        let descriptor=self.dossiers.get(&o.run_id).ok_or(ReplayFailure::Dispatch)?.dossier.profile().descriptor.clone();
        self.start(a,id).map_err(|_|ReplayFailure::Dispatch)?;
        let adapter=match reply{Ok(r)=>ReplayAdapter::responding(descriptor,r),Err(e)=>ReplayAdapter::failing(descriptor,e)};
        match ModelExecutor.execute(&adapter,&task_id,&segments,None){
            Ok(result)=>{
                if self.finish(a,id).map_err(|_|ReplayFailure::Dispatch)?!=State::CompletedCandidate{return Err(ReplayFailure::Dispatch);}
                Ok(CandidateTicket{identity:self.identity.clone(),order_id:id.into(),output:result.output})
            }
            Err(e)=>{
                let o=self.orders.get(id).ok_or(ReplayFailure::Dispatch)?;
                let money=self.consumed_money.checked_add(o.candidate.attempt_micro_usd).ok_or(ReplayFailure::Dispatch)?;
                let minutes=self.consumed_minutes.checked_add(o.minutes).ok_or(ReplayFailure::Dispatch)?;
                self.bump().map_err(|_|ReplayFailure::Dispatch)?;self.consumed_money=money;self.consumed_minutes=minutes;
                self.orders.get_mut(id).ok_or(ReplayFailure::Dispatch)?.state=State::Withheld;
                Err(ReplayFailure::Execution(e))
            }
        }
    }
    /// A fresh read only: already returned copies cannot be remotely erased.
    pub fn read_candidate<'a>(&self,a:&Access,t:&'a CandidateTicket)->Result<&'a ModelOutput,Error>{
        self.role(a,Role::Worker)?;
        if !Rc::ptr_eq(&t.identity,&self.identity){return Err(Error::Foreign);}
        let o=self.orders.get(&t.order_id).ok_or(Error::Missing)?;
        if o.state!=State::CompletedCandidate||!self.current(o){return Err(Error::Stale);}
        Ok(&t.output)
    }
    /// Historical state only; a completed candidate is never a verified fact or serving ticket.
    pub fn view(&self,a:&Access,id:&str)->Result<Order,Error>{
        self.role(a,Role::Worker)?;Ok(self.orders.get(id).ok_or(Error::Missing)?.clone())
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{capability::tests::{dossier,spec},routing::{Permission,TaskClass,Locality}};
    fn task(id:&str)->Task{
        let p=spec("a",100,10);
        Task{id:id.into(),material_revision:"v1".into(),request:Request{mode:Mode::Synthetic,class:TaskClass::DirectExtraction,
            classification_confirmed:Gate::Confirmed,minimized:Gate::Confirmed,remote_processing:Gate::Denied,review_available:Gate::Confirmed,
            benchmark_revision:"bench".into(),price_revision:"price".into(),evidence:EvidenceKind::SyntheticAssumption,
            remaining_micro_usd:1000,permissions:vec![Permission{descriptor:p.descriptor,config_revision:"cfg".into(),locality:Locality::Local,processing:Gate::Confirmed}]}}
    }
    fn setup(money:u64,minutes:u32)->(Pool,Authorities){let(mut p,a)=Pool::new(Mode::Synthetic,1,money,minutes).unwrap();p.register(&a.registrar,dossier("a",100,10),5).unwrap();p.submit(&a.worker,task("t")).unwrap();(p,a)}
    fn reserve(p:&mut Pool,a:&Authorities){let x=p.propose(&a.allocator,"t").unwrap();p.reserve(&a.worker,"o",x).unwrap();}
    #[test]fn proposal_no_commitment(){let(p,a)=setup(100,10);let x=p.propose(&a.allocator,"t").unwrap();assert_eq!(p.inspect(&a.worker,&x).unwrap().1,10);assert_eq!(p.balance(&a.finance).unwrap().free_micro_usd,100);}
    #[test]fn joint_reservation(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);let b=p.balance(&a.finance).unwrap();assert_eq!((b.free_micro_usd,b.free_minutes,b.reserved_micro_usd,b.reserved_minutes),(0,0,100,10));}
    #[test]fn capacity_independent_of_money(){let(p,a)=setup(1000,9);assert!(matches!(p.propose(&a.allocator,"t"),Err(Error::NotEligible)));}
    #[test]fn money_independent_of_capacity(){let(p,a)=setup(99,100);assert!(matches!(p.propose(&a.allocator,"t"),Err(Error::NotEligible)));}
    #[test]fn shared_budget_two_tasks(){let(mut p,a)=setup(150,20);p.submit(&a.worker,task("t2")).unwrap();let first=p.propose(&a.allocator,"t").unwrap();let second=p.propose(&a.allocator,"t2").unwrap();p.reserve(&a.worker,"o",first).unwrap();assert_eq!(p.reserve(&a.worker,"o2",second),Err(Error::Stale));assert!(matches!(p.propose(&a.allocator,"t2"),Err(Error::NotEligible)));}
    #[test]fn allocator_cannot_reserve(){let(mut p,a)=setup(100,10);let x=p.propose(&a.allocator,"t").unwrap();assert_eq!(p.reserve(&a.allocator,"o",x),Err(Error::Forbidden));}
    #[test]fn foreign_proposal(){let(p,a)=setup(100,10);let(mut q,b)=setup(100,10);assert_eq!(q.reserve(&b.worker,"o",p.propose(&a.allocator,"t").unwrap()),Err(Error::Foreign));}
    #[test]fn revoke_invalidates_proposal(){let(mut p,a)=setup(100,10);let x=p.propose(&a.allocator,"t").unwrap();p.revoke(&a.registrar,"run-a").unwrap();assert_eq!(p.reserve(&a.worker,"o",x),Err(Error::Stale));}
    #[test]fn expiry_invalidates_start(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.advance(&a.registrar,6).unwrap();assert_eq!(p.start(&a.allocator,"o"),Err(Error::Stale));}
    #[test]fn prestart_cancel_releases(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.cancel(&a.worker,"o").unwrap();assert_eq!(p.balance(&a.finance).unwrap().free_micro_usd,100);assert_eq!(p.balance(&a.finance).unwrap().free_minutes,10);}
    #[test]fn cancellation_after_start_holds_resources(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.start(&a.allocator,"o").unwrap();p.cancel(&a.worker,"o").unwrap();assert_eq!(p.view(&a.worker,"o").unwrap().state,State::Withheld);assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,100);}
    #[test]fn revoke_during_start_withholds(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.start(&a.allocator,"o").unwrap();p.revoke(&a.registrar,"run-a").unwrap();assert_eq!(p.finish(&a.allocator,"o"),Ok(State::Withheld));assert_eq!(p.balance(&a.finance).unwrap().consumed_minutes,10);}
    #[test]fn revision_invalidates_started_order(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.start(&a.allocator,"o").unwrap();let mut t=task("t");t.material_revision="v2".into();t.request.permissions.clear();p.revise(&a.worker,t).unwrap();assert_eq!(p.finish(&a.allocator,"o"),Ok(State::Withheld));}
    #[test]fn finish_once_candidate_only(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.start(&a.allocator,"o").unwrap();assert_eq!(p.finish(&a.allocator,"o"),Ok(State::CompletedCandidate));assert_eq!(p.finish(&a.allocator,"o"),Err(Error::State));assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,100);}
    #[test]fn no_clock_rollback(){let(mut p,a)=setup(100,10);assert_eq!(p.advance(&a.registrar,0),Err(Error::Invalid));}
    #[test]fn no_real_mode(){assert!(matches!(Pool::new(Mode::Real,1,100,10),Err(Error::RealDisabled)));}
    #[test]fn no_live_duplicate(){let(mut p,a)=setup(100,10);assert_eq!(p.register(&a.registrar,dossier("a",100,10),5),Err(Error::Duplicate));}

    fn source()->Vec<SourceSegment>{vec![SourceSegment{id:"s1".into(),text:"我昨天交了八十元。".into()}]}
    fn output(id:&str,quote:&str)->RawAdapterReply{RawAdapterReply{output:serde_json::json!({"schema_version":"1","task_id":id,"facts":[{"field":"recruitment_fee_paid","value_text":"八十元","polarity":"affirmed","attribution":"first_person","temporal":"past","evidence":[{"segment_id":"s1","quote":quote}]}],"abstentions":[],"open_questions":[]}).to_string().into_bytes(),provider_latency_ms:None,usage:None}}
    fn bound()->(Pool,Authorities){let(mut p,a)=setup(300,30);p.attach_material(&a.worker,"t","v1",source()).unwrap();reserve(&mut p,&a);(p,a)}
    #[test]fn retired_unused_revision_cannot_return(){let(mut p,a)=setup(100,10);let mut t=task("t");t.material_revision="v2".into();p.revise(&a.worker,t).unwrap();assert_eq!(p.revise(&a.worker,task("t")),Err(Error::Invalid));}
    #[test]fn material_cannot_change_without_revision(){let(mut p,a)=setup(100,10);p.attach_material(&a.worker,"t","v1",source()).unwrap();assert_eq!(p.attach_material(&a.worker,"t","v1",source()),Err(Error::Duplicate));let mut t=task("t");t.material_revision="v2".into();p.revise(&a.worker,t).unwrap();assert_eq!(p.attach_material(&a.worker,"t","v1",source()),Err(Error::Stale));p.attach_material(&a.worker,"t","v2",source()).unwrap();}
    #[test]fn expiry_sweep_is_idempotent(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.advance(&a.registrar,6).unwrap();assert_eq!(p.reap_stale(&a.finance),Ok(1));assert_eq!(p.reap_stale(&a.finance),Ok(0));assert_eq!(p.balance(&a.finance).unwrap().free_micro_usd,100);assert_eq!(p.view(&a.worker,"o").unwrap().state,State::Cancelled);}
    #[test]fn mixed_revocation_reconciles_both_states(){let(mut p,a)=setup(250,30);p.submit(&a.worker,task("t2")).unwrap();reserve(&mut p,&a);let x=p.propose(&a.allocator,"t2").unwrap();p.reserve(&a.worker,"o2",x).unwrap();p.start(&a.allocator,"o2").unwrap();p.revoke(&a.registrar,"run-a").unwrap();assert_eq!(p.reap_stale(&a.finance),Ok(2));let b=p.balance(&a.finance).unwrap();assert_eq!((b.free_micro_usd,b.consumed_micro_usd,b.reserved_micro_usd),(150,100,0));assert_eq!((b.free_minutes,b.consumed_minutes,b.reserved_minutes),(20,10,0));}
    #[test]fn revised_task_can_resume_without_old_order_reuse(){let(mut p,a)=setup(300,30);reserve(&mut p,&a);p.start(&a.allocator,"o").unwrap();let mut t=task("t");t.material_revision="v2".into();p.revise(&a.worker,t).unwrap();assert!(matches!(p.propose(&a.allocator,"t"),Err(Error::Duplicate)));p.reap_stale(&a.finance).unwrap();let x=p.propose(&a.allocator,"t").unwrap();p.reserve(&a.worker,"o2",x).unwrap();assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,100);}
    #[test]fn audit_detects_inconsistent_counter(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);p.free_money=1;assert_eq!(p.balance(&a.finance),Err(Error::Invariant));}
    #[test]fn replay_path_validated_then_revoked(){let(mut p,a)=bound();let t=p.execute_replay(&a.allocator,"o",Ok(output("t","我昨天交了八十元"))).unwrap();assert_eq!(p.read_candidate(&a.worker,&t).unwrap().facts.len(),1);p.revoke(&a.registrar,"run-a").unwrap();assert_eq!(p.read_candidate(&a.worker,&t),Err(Error::Stale));assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,100);}
    #[test]fn forged_quote_withheld_and_charged(){let(mut p,a)=bound();assert!(matches!(p.execute_replay(&a.allocator,"o",Ok(output("t","我交了八十元现金"))),Err(ReplayFailure::Execution(ExecutionError::ContractRejected(_)))));assert_eq!(p.view(&a.worker,"o").unwrap().state,State::Withheld);assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,100);}
    #[test]fn timeout_no_fallback(){let(mut p,a)=bound();assert!(matches!(p.execute_replay(&a.allocator,"o",Err(AdapterError::Timeout)),Err(ReplayFailure::Execution(ExecutionError::AdapterFailure(AdapterError::Timeout)))));assert_eq!(p.view(&a.worker,"o").unwrap().state,State::Withheld);assert_eq!(p.balance(&a.finance).unwrap().consumed_minutes,10);}
    #[test]fn no_material_no_execution(){let(mut p,a)=setup(100,10);reserve(&mut p,&a);assert!(matches!(p.execute_replay(&a.allocator,"o",Ok(output("t","我昨天交了八十元"))),Err(ReplayFailure::Dispatch)));assert_eq!(p.view(&a.worker,"o").unwrap().state,State::Reserved);}
    #[test]fn wrong_task_replay_rejected(){let(mut p,a)=bound();assert!(matches!(p.execute_replay(&a.allocator,"o",Ok(output("other","我昨天交了八十元"))),Err(ReplayFailure::Execution(ExecutionError::ContractRejected(_)))));}
    #[test]fn ticket_cannot_cross_pool_or_role(){let(mut p,a)=bound();let t=p.execute_replay(&a.allocator,"o",Ok(output("t","我昨天交了八十元"))).unwrap();let(q,b)=bound();assert_eq!(q.read_candidate(&b.worker,&t),Err(Error::Foreign));assert_eq!(p.read_candidate(&a.finance,&t),Err(Error::Forbidden));}
    #[test]fn ticket_stale_after_material_revision(){let(mut p,a)=bound();let t=p.execute_replay(&a.allocator,"o",Ok(output("t","我昨天交了八十元"))).unwrap();let mut rev=task("t");rev.material_revision="v2".into();p.revise(&a.worker,rev).unwrap();assert_eq!(p.read_candidate(&a.worker,&t),Err(Error::Stale));}
    #[test]fn full_pool_256_tasks_and_orders(){
        let(mut p,a)=Pool::new(Mode::Synthetic,1,25600,2560).unwrap();p.register(&a.registrar,dossier("a",100,10),5).unwrap();
        for i in 0..256{let id=format!("t-{i}");p.submit(&a.worker,task(&id)).unwrap();let x=p.propose(&a.allocator,&id).unwrap();p.reserve(&a.worker,&format!("o-{i}"),x).unwrap();p.balance(&a.finance).unwrap();}
        assert_eq!(p.submit(&a.worker,task("overflow")),Err(Error::Limit));
        assert_eq!(p.balance(&a.finance).unwrap().reserved_micro_usd,25600);
        for i in 0..128{p.start(&a.allocator,&format!("o-{i}")).unwrap();}
        p.revoke(&a.registrar,"run-a").unwrap();assert_eq!(p.reap_stale(&a.finance),Ok(256));
        let b=p.balance(&a.finance).unwrap();assert_eq!((b.free_micro_usd,b.consumed_micro_usd,b.reserved_micro_usd),(12800,12800,0));assert_eq!((b.free_minutes,b.consumed_minutes),(1280,1280));
    }
    #[test]fn deterministic_adversarial_sequences(){
        for seed in 1..=16u64{
            let(mut p,a)=Pool::new(Mode::Synthetic,1,4000,400).unwrap();p.register(&a.registrar,dossier("a",100,10),10000).unwrap();
            for i in 0..16{p.submit(&a.worker,task(&format!("t-{i}"))).unwrap();}
            let mut rng=seed;let mut accepted=0;let mut rejected=0;
            for step in 0..512{
                rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let id=format!("t-{}",(rng>>32)%16);let before=p.balance(&a.finance).unwrap();
                let op=(rng>>16)%8;
                let order=p.orders.values().find(|o|o.task_id==id&&matches!(o.state,State::Reserved|State::Started)).map(|o|o.id.clone()).unwrap_or("missing".into());
                let res=match op{
                    0=>p.propose(&a.allocator,&id).and_then(|x|p.reserve(&a.worker,&format!("o-{step}"),x).map(|_|())),
                    1=>p.start(&a.allocator,&order),
                    2=>p.finish(&a.allocator,&order).map(|_|()),
                    3=>p.cancel(&a.worker,&order),
                    4=>{let mut t=task(&id);t.material_revision=format!("r-{step}");if rng%2==0{t.request.permissions.clear();}p.revise(&a.worker,t)},
                    5=>p.reap_stale(&a.finance).map(|_|()),
                    6=>p.start(&a.worker,&order),
                    _=>p.advance(&a.registrar,step as u64+1),
                };
                let after=p.balance(&a.finance).unwrap();
                if res.is_err(){rejected+=1;assert_eq!(before,after);}else{accepted+=1;}
                assert_eq!(after.free_micro_usd+after.reserved_micro_usd+after.consumed_micro_usd,4000);
                assert_eq!(after.free_minutes+after.reserved_minutes+after.consumed_minutes,400);
            }
            assert!(accepted>0&&rejected>0);
        }
    }
}
