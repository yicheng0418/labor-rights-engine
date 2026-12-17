//! EXPOSE-006M: synthetic controlled execution over one durable resource journal.
//! No real identities, legal opinions, network, payment or restored authorization.
use crate::{capability::Dossier,recovery::{self,Journal,Command,Reservation,Applied,Receipt,State},
    routing::{self,Request,Route,Mode,EvidenceKind,Gate},ModelExecutor,ReplayAdapter,RawAdapterReply,AdapterError,ExecutionError};
use lre_human::expose_contract::{SourceSegment,ModelOutput,validate_request_context};
use std::{collections::BTreeMap,path::Path,rc::Rc};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{Registrar,Worker,Allocator,Finance,ReviewA,ReviewB}
pub struct Access{identity:Rc<()>,role:Role}
pub struct Roles{pub registrar:Access,pub worker:Access,pub allocator:Access,pub finance:Access,pub review_a:Access,pub review_b:Access}
#[derive(Debug,Clone)]
pub struct Grant{
    pub task_id:String,pub material_revision:String,pub authorization_revision:String,
    pub request:Request,pub segments:Vec<SourceSegment>,
}
struct Registered{dossier:Dossier,expires:u64}
pub struct Ticket{identity:Rc<()>,order_id:String,output:ModelOutput,a:Option<bool>,b:Option<bool>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{Foreign,Forbidden,Invalid,Duplicate,Missing,Stale,NotEligible,Halted,ReviewRequired,
    Journal(recovery::Error),Routing(routing::Error),Execution(ExecutionError)}
impl From<recovery::Error> for Error{fn from(e:recovery::Error)->Self{Self::Journal(e)}}
pub struct Session{identity:Rc<()>,journal:Journal,now:u64,halted:bool,grants:BTreeMap<String,Grant>,dossiers:BTreeMap<String,Registered>}
impl Session{
    fn new(journal:Journal,now:u64)->(Self,Roles){
        let identity=Rc::new(());let a=|role|Access{identity:identity.clone(),role};
        let roles=Roles{registrar:a(Role::Registrar),worker:a(Role::Worker),allocator:a(Role::Allocator),finance:a(Role::Finance),review_a:a(Role::ReviewA),review_b:a(Role::ReviewB)};
        (Self{identity,journal,now,halted:false,grants:BTreeMap::new(),dossiers:BTreeMap::new()},roles)
    }
    pub fn create(path:&Path,mode:Mode,id:&str,money:u64,minutes:u32,now:u64)->Result<(Self,Roles),Error>{
        Ok(Self::new(Journal::create(path,mode,id,money,minutes)?,now))
    }
    pub fn reopen(path:&Path,mode:Mode,id:&str,anchor:Receipt,now:u64,recovery_id:&str)->Result<(Self,Roles),Error>{
        let mut j=Journal::open(path,mode,id,anchor)?;
        if !matches!(j.append(recovery_id,Command::Recover)?,Applied::Committed(_)){return Err(Error::Stale);}
        Ok(Self::new(j,now))
    }
    fn role(&self,a:&Access,r:Role)->Result<(),Error>{
        if !Rc::ptr_eq(&self.identity,&a.identity){return Err(Error::Foreign);}
        if a.role!=r{return Err(Error::Forbidden);}Ok(())
    }
    fn live(&self)->Result<(),Error>{if self.halted{return Err(Error::Halted);}self.journal.balance()?;Ok(())}
    fn commit(&mut self,id:&str,c:Command)->Result<Receipt,Error>{
        match self.journal.append(id,c)?{Applied::Committed(r)=>Ok(r),Applied::AlreadyCommitted(_)=>Err(Error::Duplicate)}
    }
    pub fn receipt(&self,a:&Access)->Result<Receipt,Error>{self.role(a,Role::Finance)?;self.journal.balance()?;Ok(self.journal.receipt())}
    pub fn balance(&self,a:&Access)->Result<recovery::Balance,Error>{self.role(a,Role::Finance)?;Ok(self.journal.balance()?)}
    pub fn entry(&self,a:&Access,id:&str)->Result<&recovery::Entry,Error>{self.role(a,Role::Finance)?;Ok(self.journal.entry(id)?)}
    pub fn register(&mut self,a:&Access,d:Dossier,expires:u64)->Result<(),Error>{
        self.role(a,Role::Registrar)?;self.live()?;
        if expires<self.now||self.journal.run_revoked(d.run_id())||self.dossiers.len()>=256{return Err(Error::Invalid);}
        if self.dossiers.contains_key(d.run_id())||self.dossiers.values().any(|r|r.expires>=self.now&&!self.journal.run_revoked(r.dossier.run_id())&&r.dossier.profile().descriptor.adapter_id==d.profile().descriptor.adapter_id&&r.dossier.profile().class==d.profile().class){return Err(Error::Duplicate);}
        self.dossiers.insert(d.run_id().into(),Registered{dossier:d,expires});Ok(())
    }
    pub fn advance(&mut self,a:&Access,now:u64)->Result<(),Error>{
        self.role(a,Role::Registrar)?;if now<self.now{return Err(Error::Invalid);}self.now=now;Ok(())
    }
    pub fn grant(&mut self,a:&Access,g:Grant)->Result<(),Error>{
        self.role(a,Role::Worker)?;self.live()?;
        if g.request.mode!=Mode::Synthetic||g.request.evidence!=EvidenceKind::SyntheticAssumption||
            ![&g.task_id,&g.material_revision,&g.authorization_revision].iter().all(|x|crate::valid_label(x))||
            validate_request_context(&g.task_id,&g.segments).is_err()||self.journal.revision_invalidated(&g.task_id,&g.material_revision)||self.grants.len()>=256{return Err(Error::Invalid);}
        if self.grants.contains_key(&g.task_id){return Err(Error::Duplicate);}
        self.grants.insert(g.task_id.clone(),g);Ok(())
    }
    pub fn withdraw(&mut self,a:&Access,command_id:&str,task_id:&str,revision:&str)->Result<(),Error>{
        self.role(a,Role::Worker)?;
        if self.grants.get(task_id).is_some_and(|g|g.material_revision!=revision){return Err(Error::Stale);}
        if let Err(e)=self.commit(command_id,Command::Invalidate{task_id:task_id.into(),material_revision:revision.into()}){self.halted=true;return Err(e);}
        self.grants.remove(task_id);Ok(())
    }
    pub fn revoke(&mut self,a:&Access,command_id:&str,run_id:&str)->Result<(),Error>{
        self.role(a,Role::Registrar)?;
        if let Err(e)=self.commit(command_id,Command::RevokeRun{run_id:run_id.into()}){self.halted=true;return Err(e);}Ok(())
    }
    pub fn reserve(&mut self,a:&Access,command_id:&str,order_id:&str,task_id:&str)->Result<Receipt,Error>{
        self.role(a,Role::Worker)?;self.live()?;
        let g=self.grants.get(task_id).ok_or(Error::Missing)?;
        let b=self.journal.balance()?;let mut req=g.request.clone();req.remaining_micro_usd=req.remaining_micro_usd.min(b.available_money);
        let ds:Vec<_>=self.dossiers.values().filter(|d|d.expires>=self.now&&!self.journal.run_revoked(d.dossier.run_id())&&d.dossier.review_minutes()<=b.available_minutes).collect();
        let profiles:Vec<_>=ds.iter().map(|d|d.dossier.profile().clone()).collect();
        let c=match routing::propose(&req,&profiles).map_err(Error::Routing)?.route{Route::Proposed(c)=>c,_=>return Err(Error::NotEligible)};
        let d=ds.into_iter().find(|d|d.dossier.profile().descriptor.adapter_id==c.adapter_id&&d.dossier.profile().class==req.class).ok_or(Error::Missing)?;
        let r=Reservation{order_id:order_id.into(),task_id:task_id.into(),material_revision:g.material_revision.clone(),authorization_revision:g.authorization_revision.clone(),
            run_id:d.dossier.run_id().into(),adapter_id:c.adapter_id,config_revision:c.config_revision,money:c.attempt_micro_usd,minutes:d.dossier.review_minutes()};
        self.commit(command_id,Command::Reserve{reservation:r})
    }
    fn current(&self,r:&Reservation)->Result<(&Grant,&Registered),Error>{
        self.live()?;
        let g=self.grants.get(&r.task_id).ok_or(Error::Stale)?;
        let d=self.dossiers.get(&r.run_id).ok_or(Error::Stale)?;
        let p=d.dossier.profile();
        if self.journal.run_revoked(&r.run_id)||self.journal.revision_invalidated(&r.task_id,&r.material_revision)||d.expires<self.now||
            g.material_revision!=r.material_revision||g.authorization_revision!=r.authorization_revision||p.descriptor.adapter_id!=r.adapter_id||p.config_revision!=r.config_revision||
            p.class!=g.request.class||p.benchmark_revision!=g.request.benchmark_revision||p.price_revision!=g.request.price_revision||
            g.request.classification_confirmed!=Gate::Confirmed||g.request.minimized!=Gate::Confirmed||g.request.review_available!=Gate::Confirmed||
            (p.locality==routing::Locality::Remote&&g.request.remote_processing!=Gate::Confirmed)||
            !g.request.permissions.iter().any(|a|a.descriptor==p.descriptor&&a.config_revision==p.config_revision&&a.locality==p.locality&&a.processing==Gate::Confirmed){return Err(Error::Stale);}
        Ok((g,d))
    }
    /// Replay only. Fresh durable start before replay; fresh durable completion before ticket.
    pub fn execute(&mut self,a:&Access,order_id:&str,start_id:&str,end_id:&str,reply:Result<RawAdapterReply,AdapterError>)->Result<Ticket,Error>{
        self.role(a,Role::Allocator)?;
        if start_id==end_id||!crate::valid_label(end_id){return Err(Error::Invalid);}
        let e=self.journal.entry(order_id)?;
        if e.state!=State::Reserved{return Err(Error::Stale);}
        let r=e.reservation.clone();let(g,d)=self.current(&r)?;
        let segments=g.segments.clone();let descriptor=d.dossier.profile().descriptor.clone();
        self.commit(start_id,Command::Start{order_id:order_id.into(),material_revision:r.material_revision.clone(),authorization_revision:r.authorization_revision.clone()})?;
        let adapter=match reply{Ok(x)=>ReplayAdapter::responding(descriptor,x),Err(e)=>ReplayAdapter::failing(descriptor,e)};
        match ModelExecutor.execute(&adapter,&r.task_id,&segments,None){
            Ok(x)=>{
                if let Err(e)=self.commit(end_id,Command::Complete{order_id:order_id.into()}){self.halted=true;return Err(e);}
                Ok(Ticket{identity:self.identity.clone(),order_id:order_id.into(),output:x.output,a:None,b:None})
            }
            Err(e)=>{
                if let Err(j)=self.commit(end_id,Command::Cancel{order_id:order_id.into()}){self.halted=true;return Err(j);}
                Err(Error::Execution(e))
            }
        }
    }
    fn ticket(&self,t:&Ticket)->Result<(),Error>{
        if !Rc::ptr_eq(&self.identity,&t.identity){return Err(Error::Foreign);}
        let e=self.journal.entry(&t.order_id)?;
        if e.state!=State::CompletedMetadata{return Err(Error::Stale);}
        self.current(&e.reservation)?;Ok(())
    }
    pub fn review_input<'a>(&self,a:&Access,t:&'a Ticket)->Result<&'a ModelOutput,Error>{
        if !Rc::ptr_eq(&self.identity,&a.identity){return Err(Error::Foreign);}
        if !matches!(a.role,Role::ReviewA|Role::ReviewB){return Err(Error::Forbidden);}
        self.ticket(t)?;Ok(&t.output)
    }
    pub fn review(&self,a:&Access,t:&mut Ticket,approve:bool)->Result<(),Error>{
        self.review_input(a,t)?;
        let slot=match a.role{Role::ReviewA=>&mut t.a,Role::ReviewB=>&mut t.b,_=>return Err(Error::Forbidden)};
        if slot.is_some(){return Err(Error::Duplicate);}*slot=Some(approve);Ok(())
    }
    /// Two separate simulated reviews only; not truth, law or real approval.
    pub fn read<'a>(&self,a:&Access,t:&'a Ticket)->Result<&'a ModelOutput,Error>{
        self.role(a,Role::Worker)?;self.ticket(t)?;
        if t.a!=Some(true)||t.b!=Some(true){return Err(Error::ReviewRequired);}Ok(&t.output)
    }
    pub fn cancel(&mut self,a:&Access,command_id:&str,order_id:&str)->Result<(),Error>{
        self.role(a,Role::Worker)?;self.commit(command_id,Command::Cancel{order_id:order_id.into()})?;Ok(())
    }
    pub fn reconcile(&mut self,a:&Access,b:&Access,command_id:&str,order_id:&str,evidence_ref:&str)->Result<(),Error>{
        self.role(a,Role::ReviewA)?;self.role(b,Role::ReviewB)?;
        self.commit(command_id,Command::ReconcileConsumed{order_id:order_id.into(),reviewer_a:"review-a".into(),reviewer_b:"review-b".into(),evidence_ref:evidence_ref.into()})?;Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{capability::tests::{dossier,spec},routing::{TaskClass,Permission,Locality}};
    use std::{fs,path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp{
        fn new()->Self{loop{
            let p=std::env::temp_dir().join(format!("lre-controlled-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        }}
        fn path(&self)->PathBuf{self.0.join("journal.jsonl")}
    }
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn grant(id:&str)->Grant{
        let p=spec("a",100,10);
        Grant{task_id:id.into(),material_revision:"v1".into(),authorization_revision:"auth-v1".into(),
            segments:vec![SourceSegment{id:"s1".into(),text:"我昨天交了八十元。".into()}],
            request:Request{mode:Mode::Synthetic,class:TaskClass::DirectExtraction,classification_confirmed:Gate::Confirmed,minimized:Gate::Confirmed,
                remote_processing:Gate::Denied,review_available:Gate::Confirmed,benchmark_revision:"bench".into(),price_revision:"price".into(),
                evidence:EvidenceKind::SyntheticAssumption,remaining_micro_usd:1000,
                permissions:vec![Permission{descriptor:p.descriptor,config_revision:"cfg".into(),locality:Locality::Local,processing:Gate::Confirmed}]}}
    }
    fn reply(id:&str,quote:&str)->Result<RawAdapterReply,AdapterError>{
        Ok(RawAdapterReply{output:serde_json::json!({"schema_version":"1","task_id":id,"facts":[{"field":"recruitment_fee_paid","value_text":"八十元","polarity":"affirmed","attribution":"first_person","temporal":"past","evidence":[{"segment_id":"s1","quote":quote}]}],"abstentions":[],"open_questions":[]}).to_string().into_bytes(),provider_latency_ms:None,usage:None})
    }
    fn setup(t:&Temp,m:u64,mins:u32)->(Session,Roles){
        let(mut s,a)=Session::create(&t.path(),Mode::Synthetic,"journal",m,mins,1).unwrap();
        s.register(&a.registrar,dossier("a",100,10),5).unwrap();s.grant(&a.worker,grant("t")).unwrap();(s,a)
    }
    fn run(s:&mut Session,a:&Roles)->Ticket{
        s.reserve(&a.worker,"reserve","o","t").unwrap();s.execute(&a.allocator,"o","start","end",reply("t","我昨天交了八十元")).unwrap()
    }
    #[test]fn only_durable_budget_and_two_reviews(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);let mut x=run(&mut s,&a);
        assert_eq!(s.entry(&a.finance,"o").unwrap().state,State::CompletedMetadata);
        assert_eq!(s.balance(&a.finance).unwrap().consumed_money,100);
        assert_eq!(s.read(&a.worker,&x),Err(Error::ReviewRequired));
        assert_eq!(s.review_input(&a.review_a,&x).unwrap().facts.len(),1);
        s.review(&a.review_a,&mut x,true).unwrap();
        assert_eq!(s.review(&a.review_a,&mut x,true),Err(Error::Duplicate));
        assert_eq!(s.read(&a.worker,&x),Err(Error::ReviewRequired));
        s.review(&a.review_b,&mut x,true).unwrap();assert_eq!(s.read(&a.worker,&x).unwrap().facts.len(),1);
    }
    #[test]fn review_veto_is_sticky(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);let mut x=run(&mut s,&a);
        s.review(&a.review_a,&mut x,false).unwrap();s.review(&a.review_b,&mut x,true).unwrap();
        assert_eq!(s.read(&a.worker,&x),Err(Error::ReviewRequired));
        assert_eq!(s.review(&a.review_a,&mut x,true),Err(Error::Duplicate));
    }
    #[test]fn budget_exhaustion_prevents_second_reservation(){
        let t=Temp::new();let(mut s,a)=setup(&t,150,20);s.grant(&a.worker,grant("t2")).unwrap();
        s.reserve(&a.worker,"r","o","t").unwrap();let b=s.balance(&a.finance).unwrap();
        assert_eq!(s.reserve(&a.worker,"r2","o2","t2"),Err(Error::NotEligible));assert_eq!(s.balance(&a.finance).unwrap(),b);
    }
    #[test]fn review_capacity_exhaustion_prevents_reservation(){
        let t=Temp::new();let(mut s,a)=setup(&t,300,9);
        assert_eq!(s.reserve(&a.worker,"r","o","t"),Err(Error::NotEligible));
    }
    #[test]fn withdrawal_invalidates_completed_ticket(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);let mut x=run(&mut s,&a);
        s.review(&a.review_a,&mut x,true).unwrap();s.review(&a.review_b,&mut x,true).unwrap();
        s.withdraw(&a.worker,"withdraw","t","v1").unwrap();
        assert_eq!(s.read(&a.worker,&x),Err(Error::Stale));assert_eq!(s.grant(&a.worker,grant("t")),Err(Error::Invalid));
    }
    #[test]fn revocation_releases_unstarted_and_blocks_execution(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);s.reserve(&a.worker,"r","o","t").unwrap();
        s.revoke(&a.registrar,"revoke","run-a").unwrap();
        assert_eq!(s.balance(&a.finance).unwrap().available_money,100);
        assert!(matches!(s.execute(&a.allocator,"o","s","e",reply("t","我昨天交了八十元")),Err(Error::Stale)));
    }
    #[test]fn expiry_blocks_start_and_ticket_read(){
        let t=Temp::new();let(mut s,a)=setup(&t,200,20);let mut x=run(&mut s,&a);
        s.review(&a.review_a,&mut x,true).unwrap();s.review(&a.review_b,&mut x,true).unwrap();
        s.grant(&a.worker,grant("t2")).unwrap();s.reserve(&a.worker,"r2","o2","t2").unwrap();s.advance(&a.registrar,6).unwrap();
        assert_eq!(s.read(&a.worker,&x),Err(Error::Stale));
        assert!(matches!(s.execute(&a.allocator,"o2","s2","e2",reply("t2","我昨天交了八十元")),Err(Error::Stale)));
    }
    #[test]fn invalid_output_is_uncertain_not_candidate(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);s.reserve(&a.worker,"r","o","t").unwrap();
        assert!(matches!(s.execute(&a.allocator,"o","s","e",reply("t","完全不同的原文")),Err(Error::Execution(ExecutionError::ContractRejected(_)))));
        assert_eq!(s.entry(&a.finance,"o").unwrap().state,State::Uncertain);
        assert_eq!(s.balance(&a.finance).unwrap().uncertain_money,100);
        s.reconcile(&a.review_a,&a.review_b,"reconcile","o","audit-ref").unwrap();
        assert_eq!(s.balance(&a.finance).unwrap().consumed_money,100);
    }
    #[test]fn unauthorized_or_foreign_role_cannot_execute(){
        let t=Temp::new();let u=Temp::new();let(mut s,a)=setup(&t,100,10);let(_,b)=setup(&u,100,10);
        s.reserve(&a.worker,"r","o","t").unwrap();
        assert!(matches!(s.execute(&a.worker,"o","s","e",reply("t","我昨天交了八十元")),Err(Error::Forbidden)));
        assert!(matches!(s.execute(&b.allocator,"o","s","e",reply("t","我昨天交了八十元")),Err(Error::Foreign)));
        assert_eq!(s.entry(&a.finance,"o").unwrap().state,State::Reserved);
    }
    #[test]fn reopened_session_never_restores_grant_or_ticket(){
        let t=Temp::new();let(mut s,a)=setup(&t,200,20);let mut x=run(&mut s,&a);
        s.review(&a.review_a,&mut x,true).unwrap();s.review(&a.review_b,&mut x,true).unwrap();
        s.grant(&a.worker,grant("t2")).unwrap();s.reserve(&a.worker,"r2","o2","t2").unwrap();
        let anchor=s.receipt(&a.finance).unwrap();drop(s);
        let(mut s,b)=Session::reopen(&t.path(),Mode::Synthetic,"journal",anchor,2,"recover").unwrap();
        assert_eq!(s.balance(&b.finance).unwrap().available_money,100);
        assert_eq!(s.read(&b.worker,&x),Err(Error::Foreign));
        assert_eq!(s.reserve(&b.worker,"r3","o3","t2"),Err(Error::Missing));
        s.grant(&b.worker,grant("t2")).unwrap();
        assert_eq!(s.reserve(&b.worker,"r3","o3","t2"),Err(Error::NotEligible));
    }
    #[test]fn repeated_execution_never_starts_twice(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);let _=run(&mut s,&a);
        assert!(matches!(s.execute(&a.allocator,"o","start","end",reply("t","我昨天交了八十元")),Err(Error::Stale)));
        assert_eq!(s.balance(&a.finance).unwrap().consumed_money,100);
    }
    #[test]fn failed_protective_commit_halts_reads(){
        let t=Temp::new();let(mut s,a)=setup(&t,100,10);let mut x=run(&mut s,&a);
        s.review(&a.review_a,&mut x,true).unwrap();s.review(&a.review_b,&mut x,true).unwrap();
        assert!(s.revoke(&a.registrar,"end","run-a").is_err());
        assert_eq!(s.read(&a.worker,&x),Err(Error::Halted));
    }
}
