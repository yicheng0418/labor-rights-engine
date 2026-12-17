//! EXPOSE-006L: durable, metadata-only synthetic recovery journal (Linux).
//! No network execution, authorization restoration, wage settlement or real data.
//! One OS-locked writer; every new event is synced before a durable receipt is returned.
use serde::{Serialize,Deserialize};
use std::{collections::{BTreeMap,BTreeSet},fs::{File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path};
use crate::{routing::Mode,dispatch::{Order,State as DispatchState}};
use std::os::unix::fs::OpenOptionsExt;
const MAX_BYTES:usize=8*1024*1024;
const MAX_LINE:usize=4096;
const MAX_EVENTS:usize=2048;
// Keep ordinary admission away from the emergency tail; finite, not an unlimited recovery guarantee.
const NORMAL_EVENTS:usize=1536;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub struct Receipt{pub sequence:u64,pub checksum:u64}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Applied{Committed(Receipt),AlreadyCommitted(Receipt)}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum State{Reserved,Started,CompletedMetadata,Cancelled,Uncertain,ConsumedUncertain}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation{
    pub order_id:String,pub task_id:String,pub material_revision:String,pub authorization_revision:String,
    pub run_id:String,pub adapter_id:String,pub config_revision:String,pub money:u64,pub minutes:u32,
}
impl Reservation{
    /// Metadata projection only, not an authenticated authorization or a Pool restoration.
    pub fn from_order(o:&Order,authorization_revision:&str)->Result<Self,Error>{
        if o.state!=DispatchState::Reserved{return Err(Error::State);}
        let r=Self{order_id:o.id.clone(),task_id:o.task_id.clone(),material_revision:o.material_revision.clone(),
            authorization_revision:authorization_revision.into(),run_id:o.run_id.clone(),adapter_id:o.candidate.adapter_id.clone(),
            config_revision:o.candidate.config_revision.clone(),money:o.candidate.attempt_micro_usd,minutes:o.minutes};
        if !r.valid(){return Err(Error::Invalid);}Ok(r)
    }
    fn valid(&self)->bool{self.minutes>0&&[&self.order_id,&self.task_id,&self.material_revision,&self.authorization_revision,&self.run_id,&self.adapter_id,&self.config_revision].iter().all(|x|crate::valid_label(x))}
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="type",deny_unknown_fields)]
pub enum Command{
    Reserve{reservation:Reservation},
    Start{order_id:String,material_revision:String,authorization_revision:String},
    Complete{order_id:String},
    Cancel{order_id:String},
    Invalidate{task_id:String,material_revision:String},
    RevokeRun{run_id:String},
    Recover,
    ReconcileConsumed{order_id:String,reviewer_a:String,reviewer_b:String,evidence_ref:String},
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="type",deny_unknown_fields)]
enum Event{Init{schema_version:u32,journal_id:String,money:u64,minutes:u32},Apply{command_id:String,command:Command}}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Record{sequence:u64,previous:u64,event:Event}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame{record:Record,checksum:u64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Io,Locked,Corrupt,Anchor,Invalid,DuplicateConflict,Missing,State,Budget,Limit,RecoveryRequired,Poisoned}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Entry{pub reservation:Reservation,pub state:State}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Balance{
    pub available_money:u64,pub available_minutes:u32,pub reserved_money:u64,pub reserved_minutes:u32,
    pub uncertain_money:u64,pub uncertain_minutes:u32,pub consumed_money:u64,pub consumed_minutes:u32,
}
#[derive(Clone)]
struct Ledger{
    id:String,money:u64,minutes:u32,orders:BTreeMap<String,Entry>,invalidated:BTreeSet<(String,String)>,
    commands:BTreeMap<String,(Command,Receipt)>,revoked_runs:BTreeSet<String>,
}
impl Ledger{
    fn new(id:String,money:u64,minutes:u32)->Result<Self,Error>{
        if !crate::valid_label(&id){return Err(Error::Invalid);}
        Ok(Self{id,money,minutes,orders:BTreeMap::new(),invalidated:BTreeSet::new(),commands:BTreeMap::new(),revoked_runs:BTreeSet::new()})
    }
    fn balance(&self)->Result<Balance,Error>{
        let(mut rm,mut rt,mut um,mut ut,mut cm,mut ct)=(0u64,0u32,0u64,0u32,0u64,0u32);
        for e in self.orders.values(){
            let (m,t)=match e.state{
                State::Reserved|State::Started=>(&mut rm,&mut rt),
                State::Uncertain=>(&mut um,&mut ut),
                State::CompletedMetadata|State::ConsumedUncertain=>(&mut cm,&mut ct),
                State::Cancelled=>continue,
            };
            *m=m.checked_add(e.reservation.money).ok_or(Error::Budget)?;
            *t=t.checked_add(e.reservation.minutes).ok_or(Error::Budget)?;
        }
        let am=self.money.checked_sub(rm).and_then(|x|x.checked_sub(um)).and_then(|x|x.checked_sub(cm)).ok_or(Error::Budget)?;
        let at=self.minutes.checked_sub(rt).and_then(|x|x.checked_sub(ut)).and_then(|x|x.checked_sub(ct)).ok_or(Error::Budget)?;
        Ok(Balance{available_money:am,available_minutes:at,reserved_money:rm,reserved_minutes:rt,uncertain_money:um,uncertain_minutes:ut,consumed_money:cm,consumed_minutes:ct})
    }
    fn apply(&mut self,c:&Command)->Result<(),Error>{
        match c{
            Command::Reserve{reservation:r}=>{
                if !r.valid(){return Err(Error::Invalid);}
                if self.orders.len()>=256{return Err(Error::Limit);}
                if self.orders.contains_key(&r.order_id){return Err(Error::DuplicateConflict);}
                if self.revoked_runs.contains(&r.run_id)||self.invalidated.contains(&(r.task_id.clone(),r.material_revision.clone())){return Err(Error::State);}
                if self.orders.values().any(|e|e.reservation.task_id==r.task_id&&(matches!(e.state,State::Reserved|State::Started|State::Uncertain)
                    ||(e.reservation.material_revision==r.material_revision&&e.state!=State::Cancelled))){return Err(Error::State);}
                let b=self.balance()?;
                if r.money>b.available_money||r.minutes>b.available_minutes{return Err(Error::Budget);}
                self.orders.insert(r.order_id.clone(),Entry{reservation:r.clone(),state:State::Reserved});
            }
            Command::Start{order_id,material_revision,authorization_revision}=>{
                let e=self.orders.get_mut(order_id).ok_or(Error::Missing)?;
                if e.state!=State::Reserved||&e.reservation.material_revision!=material_revision||&e.reservation.authorization_revision!=authorization_revision{return Err(Error::State);}
                e.state=State::Started;
            }
            Command::Complete{order_id}=>{
                let e=self.orders.get_mut(order_id).ok_or(Error::Missing)?;
                if e.state!=State::Started{return Err(Error::State);}e.state=State::CompletedMetadata;
            }
            Command::Cancel{order_id}=>{
                let e=self.orders.get_mut(order_id).ok_or(Error::Missing)?;
                e.state=match e.state{State::Reserved=>State::Cancelled,State::Started=>State::Uncertain,_=>return Err(Error::State)};
            }
            Command::Invalidate{task_id,material_revision}=>{
                if !crate::valid_label(task_id)||!crate::valid_label(material_revision){return Err(Error::Invalid);}
                if self.invalidated.len()>=1024{return Err(Error::Limit);}
                if !self.invalidated.insert((task_id.clone(),material_revision.clone())){return Err(Error::State);}
                for e in self.orders.values_mut().filter(|e|&e.reservation.task_id==task_id&&&e.reservation.material_revision==material_revision){
                    e.state=match e.state{State::Reserved=>State::Cancelled,State::Started=>State::Uncertain,s=>s};
                }
            }
            Command::RevokeRun{run_id}=>{
                if !crate::valid_label(run_id){return Err(Error::Invalid);}
                if self.revoked_runs.len()>=256{return Err(Error::Limit);}
                if !self.revoked_runs.insert(run_id.clone()){return Err(Error::State);}
                for e in self.orders.values_mut().filter(|e|&e.reservation.run_id==run_id){
                    e.state=match e.state{State::Reserved=>State::Cancelled,State::Started=>State::Uncertain,s=>s};
                }
            }
            Command::Recover=>{
                for e in self.orders.values_mut(){e.state=match e.state{State::Reserved=>State::Cancelled,State::Started=>State::Uncertain,s=>s};}
            }
            Command::ReconcileConsumed{order_id,reviewer_a,reviewer_b,evidence_ref}=>{
                if reviewer_a==reviewer_b||![reviewer_a,reviewer_b,evidence_ref].iter().all(|x|crate::valid_label(x)){return Err(Error::Invalid);}
                let e=self.orders.get_mut(order_id).ok_or(Error::Missing)?;
                if e.state!=State::Uncertain{return Err(Error::State);}
                // Never infer zero cost or permission to retry an uncertain attempt.
                e.state=State::ConsumedUncertain;
            }
        }
        self.balance()?;Ok(())
    }
}
// FNV-1a: detects ordinary accidental corruption; NOT cryptography or tamper proofing.
fn checksum(r:&Record)->Result<u64,Error>{
    let b=serde_json::to_vec(r).map_err(|_|Error::Corrupt)?;
    Ok(b.iter().fold(14695981039346656037u64,|h,b|(h^u64::from(*b)).wrapping_mul(1099511628211)))
}
fn encode(r:Record)->Result<(Vec<u8>,Receipt),Error>{
    let hash=checksum(&r)?;let receipt=Receipt{sequence:r.sequence,checksum:hash};
    let mut b=serde_json::to_vec(&Frame{record:r,checksum:hash}).map_err(|_|Error::Corrupt)?;
    b.push(b'\n');if b.len()>MAX_LINE{return Err(Error::Limit);}Ok((b,receipt))
}
pub struct Journal{file:File,ledger:Ledger,last:Receipt,bytes:usize,recovery_required:bool,poisoned:bool}
impl Journal{
    pub fn create(path:&Path,mode:Mode,id:&str,money:u64,minutes:u32)->Result<Self,Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        let ledger=Ledger::new(id.into(),money,minutes)?;
        let mut file=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(path).map_err(|_|Error::Io)?;
        file.try_lock().map_err(|_|Error::Locked)?;
        let(b,last)=encode(Record{sequence:0,previous:0,event:Event::Init{schema_version:1,journal_id:id.into(),money,minutes}})?;
        file.write_all(&b).and_then(|_|file.sync_all()).map_err(|_|Error::Io)?;
        let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        File::open(parent).and_then(|f|f.sync_all()).map_err(|_|Error::Io)?;
        Ok(Self{file,ledger,last,bytes:b.len(),recovery_required:false,poisoned:false})
    }
    /// Anchor must come from trusted independent metadata. It detects rollback before
    /// that receipt, not replacement after it. Any torn/corrupt tail fails closed.
    pub fn open(path:&Path,mode:Mode,id:&str,anchor:Receipt)->Result<Self,Error>{
        if mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        let mut file=OpenOptions::new().read(true).write(true).open(path).map_err(|_|Error::Io)?;
        file.try_lock().map_err(|_|Error::Locked)?;
        let mut raw=Vec::new();
        (&mut file).take((MAX_BYTES+1) as u64).read_to_end(&mut raw).map_err(|_|Error::Io)?;
        if raw.is_empty()||raw.len()>MAX_BYTES||raw.last()!=Some(&b'\n'){return Err(Error::Corrupt);}
        let mut ledger:Option<Ledger>=None;let mut last=Receipt{sequence:0,checksum:0};let mut anchored=false;
        for (i,line) in raw[..raw.len()-1].split(|b|*b==b'\n').enumerate(){
            if i>=MAX_EVENTS||line.is_empty()||line.len()+1>MAX_LINE{return Err(Error::Corrupt);}
            let frame:Frame=serde_json::from_slice(line).map_err(|_|Error::Corrupt)?;
            let r=frame.record;
            if r.sequence!=i as u64||r.previous!=last.checksum||checksum(&r)?!=frame.checksum{return Err(Error::Corrupt);}
            last=Receipt{sequence:r.sequence,checksum:frame.checksum};
            if last==anchor{anchored=true;}
            match r.event{
                Event::Init{schema_version:1,journal_id,money,minutes} if i==0=>{
                    if journal_id!=id{return Err(Error::Anchor);}
                    ledger=Some(Ledger::new(journal_id,money,minutes).map_err(|_|Error::Corrupt)?);
                }
                Event::Apply{command_id,command} if i>0=>{
                    let l=ledger.as_mut().ok_or(Error::Corrupt)?;
                    if !crate::valid_label(&command_id)||l.commands.contains_key(&command_id){return Err(Error::Corrupt);}
                    l.apply(&command).map_err(|_|Error::Corrupt)?;
                    l.commands.insert(command_id,(command,last));
                }
                _=>return Err(Error::Corrupt),
            }
        }
        if !anchored{return Err(Error::Anchor);}
        file.seek(SeekFrom::End(0)).map_err(|_|Error::Io)?;
        Ok(Self{file,ledger:ledger.ok_or(Error::Corrupt)?,last,bytes:raw.len(),recovery_required:true,poisoned:false})
    }
    pub fn id(&self)->&str{&self.ledger.id}
    pub fn run_revoked(&self,id:&str)->bool{self.ledger.revoked_runs.contains(id)}
    pub fn revision_invalidated(&self,task:&str,revision:&str)->bool{self.ledger.invalidated.contains(&(task.into(),revision.into()))}
    pub fn receipt(&self)->Receipt{self.last}
    pub fn recovery_required(&self)->bool{self.recovery_required}
    pub fn balance(&self)->Result<Balance,Error>{if self.poisoned{return Err(Error::Poisoned);}self.ledger.balance()}
    pub fn entry(&self,id:&str)->Result<&Entry,Error>{if self.poisoned{return Err(Error::Poisoned);}self.ledger.orders.get(id).ok_or(Error::Missing)}
    pub fn append(&mut self,id:&str,c:Command)->Result<Applied,Error>{
        if self.poisoned{return Err(Error::Poisoned);}
        if !crate::valid_label(id){return Err(Error::Invalid);}
        if let Some((previous,receipt))=self.ledger.commands.get(id){
            return if previous==&c{Ok(Applied::AlreadyCommitted(*receipt))}else{Err(Error::DuplicateConflict)};
        }
        // A replayed recovery ID cannot unlock a newly opened journal.
        if self.recovery_required&&c!=Command::Recover{return Err(Error::RecoveryRequired);}
        if !self.recovery_required&&c==Command::Recover{return Err(Error::State);}
        if self.last.sequence+1>=MAX_EVENTS as u64{return Err(Error::Limit);}
        if matches!(&c,Command::Reserve{..}|Command::Start{..})&&self.last.sequence+1>=NORMAL_EVENTS as u64{return Err(Error::Limit);}
        let mut staged=self.ledger.clone();staged.apply(&c)?;
        let(b,last)=encode(Record{sequence:self.last.sequence+1,previous:self.last.checksum,event:Event::Apply{command_id:id.into(),command:c.clone()}})?;
        if self.bytes.checked_add(b.len()).ok_or(Error::Limit)?>MAX_BYTES{return Err(Error::Limit);}
        if self.file.write_all(&b).and_then(|_|self.file.sync_all()).is_err(){self.poisoned=true;return Err(Error::Io);}
        staged.commands.insert(id.into(),(c.clone(),last));self.ledger=staged;self.last=last;self.bytes+=b.len();
        if c==Command::Recover{self.recovery_required=false;}
        Ok(Applied::Committed(last))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::{fs, path::PathBuf, sync::atomic::{AtomicU64,Ordering}};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp{dir:PathBuf}
    impl Temp{
        fn new()->Self{
            loop{
                let dir=std::env::temp_dir().join(format!("lre-recovery-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
                match fs::create_dir(&dir){Ok(())=>return Self{dir},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
            }
        }
        fn path(&self)->PathBuf{self.dir.join("journal.jsonl")}
    }
    impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.dir);}}
    fn create(t:&Temp)->Journal{Journal::create(&t.path(),Mode::Synthetic,"test",300,30).unwrap()}
    fn r(id:&str,task:&str,rev:&str)->Command{Command::Reserve{reservation:Reservation{order_id:id.into(),task_id:task.into(),
        material_revision:rev.into(),authorization_revision:"auth-v1".into(),run_id:"run-a".into(),adapter_id:"a".into(),config_revision:"cfg".into(),money:100,minutes:10}}}
    fn start(id:&str,rev:&str)->Command{Command::Start{order_id:id.into(),material_revision:rev.into(),authorization_revision:"auth-v1".into()}}
    fn append(j:&mut Journal,id:&str,c:Command)->Receipt{match j.append(id,c).unwrap(){Applied::Committed(r)=>r,_=>panic!("expected fresh commit")}}
    fn open(t:&Temp,a:Receipt)->Journal{Journal::open(&t.path(),Mode::Synthetic,"test",a).unwrap()}
    #[test]fn durable_reserve_then_restart_releases_after_recovery(){
        let t=Temp::new();let mut j=create(&t);let a=append(&mut j,"reserve",r("o","t","v1"));drop(j);
        let mut j=open(&t,a);assert!(j.recovery_required());assert_eq!(j.balance().unwrap().reserved_money,100);
        assert_eq!(j.append("start",start("o","v1")),Err(Error::RecoveryRequired));
        append(&mut j,"recover",Command::Recover);assert_eq!(j.entry("o").unwrap().state,State::Cancelled);assert_eq!(j.balance().unwrap().available_money,300);
    }
    #[test]fn started_uncertain_never_auto_retries(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"reserve",r("o","t","v1"));let a=append(&mut j,"start",start("o","v1"));drop(j);
        let mut j=open(&t,a);append(&mut j,"recover",Command::Recover);let b=j.balance().unwrap();
        assert_eq!((b.available_money,b.uncertain_money,b.uncertain_minutes),(200,100,10));
        assert_eq!(j.append("retry",r("o2","t","v2")),Err(Error::State));
        assert_eq!(j.append("start",start("o","v1")),Ok(Applied::AlreadyCommitted(a)));
        assert_eq!(j.entry("o").unwrap().state,State::Uncertain);
    }
    #[test]fn complete_metadata_is_historical_only(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"r",r("o","t","v1"));append(&mut j,"s",start("o","v1"));
        let a=append(&mut j,"done",Command::Complete{order_id:"o".into()});drop(j);
        let mut j=open(&t,a);append(&mut j,"recover",Command::Recover);
        assert_eq!(j.entry("o").unwrap().state,State::CompletedMetadata);
        assert_eq!(j.balance().unwrap().consumed_money,100);
        assert_eq!(j.append("again",r("o2","t","v1")),Err(Error::State));
    }
    #[test]fn duplicate_command_does_not_write_or_charge(){
        let t=Temp::new();let mut j=create(&t);let a=append(&mut j,"r",r("o","t","v1"));let len=fs::metadata(t.path()).unwrap().len();
        assert_eq!(j.append("r",r("o","t","v1")),Ok(Applied::AlreadyCommitted(a)));
        assert_eq!(j.append("r",r("o2","t","v1")),Err(Error::DuplicateConflict));assert_eq!(fs::metadata(t.path()).unwrap().len(),len);
        assert_eq!(j.balance().unwrap().reserved_money,100);
    }
    #[test]fn same_recovery_id_cannot_unlock_next_restart(){
        let t=Temp::new();let j=create(&t);let a=j.receipt();drop(j);
        let mut j=open(&t,a);let b=append(&mut j,"recover-1",Command::Recover);drop(j);
        let mut j=open(&t,b);assert_eq!(j.append("recover-1",Command::Recover),Ok(Applied::AlreadyCommitted(b)));
        assert!(j.recovery_required());assert_eq!(j.append("r",r("o","t","v1")),Err(Error::RecoveryRequired));
        append(&mut j,"recover-2",Command::Recover);assert!(!j.recovery_required());
    }
    #[test]fn wrong_authorization_revision_rejected(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"r",r("o","t","v1"));
        assert_eq!(j.append("s",Command::Start{order_id:"o".into(),material_revision:"v1".into(),authorization_revision:"old".into()}),Err(Error::State));
        assert_eq!(j.entry("o").unwrap().state,State::Reserved);
    }
    #[test]fn invalidation_is_sticky(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"r",r("o","t","v1"));append(&mut j,"s",start("o","v1"));
        let a=append(&mut j,"revoke",Command::Invalidate{task_id:"t".into(),material_revision:"v1".into()});drop(j);
        let mut j=open(&t,a);append(&mut j,"recover",Command::Recover);assert_eq!(j.entry("o").unwrap().state,State::Uncertain);
        assert_eq!(j.append("r2",r("o2","t","v1")),Err(Error::State));
    }
    #[test]fn uncertainty_requires_two_distinct_review_ids_and_never_releases(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"r",r("o","t","v1"));append(&mut j,"s",start("o","v1"));
        append(&mut j,"cancel",Command::Cancel{order_id:"o".into()});
        let reconcile=|b:&str|Command::ReconcileConsumed{order_id:"o".into(),reviewer_a:"reviewer-a".into(),reviewer_b:b.into(),evidence_ref:"evidence".into()};
        assert_eq!(j.append("review",reconcile("reviewer-a")),Err(Error::Invalid));
        append(&mut j,"review",reconcile("reviewer-b"));let b=j.balance().unwrap();assert_eq!((b.uncertain_money,b.consumed_money,b.available_money),(0,100,200));
        assert_eq!(j.append("retry",r("o2","t","v1")),Err(Error::State));
    }
    #[test]fn torn_tail_stops_recovery(){
        let t=Temp::new();let j=create(&t);let a=j.receipt();drop(j);
        OpenOptions::new().append(true).open(t.path()).unwrap().write_all(b"{\"record\":").unwrap();
        assert!(matches!(Journal::open(&t.path(),Mode::Synthetic,"test",a),Err(Error::Corrupt)));
    }
    #[test]fn changed_record_detected(){
        let t=Temp::new();let mut j=create(&t);let a=append(&mut j,"r",r("o","t","v1"));drop(j);
        let raw=fs::read_to_string(t.path()).unwrap().replace("\"money\":100","\"money\":101");fs::write(t.path(),raw).unwrap();
        assert!(matches!(Journal::open(&t.path(),Mode::Synthetic,"test",a),Err(Error::Corrupt)));
    }
    #[test]fn clean_record_truncation_detected_with_latest_anchor(){
        let t=Temp::new();let mut j=create(&t);let len=fs::metadata(t.path()).unwrap().len();let a=append(&mut j,"r",r("o","t","v1"));drop(j);
        OpenOptions::new().write(true).open(t.path()).unwrap().set_len(len).unwrap();
        assert!(matches!(Journal::open(&t.path(),Mode::Synthetic,"test",a),Err(Error::Anchor)));
    }
    #[test]fn older_anchor_can_verify_valid_suffix(){
        let t=Temp::new();let mut j=create(&t);let a=j.receipt();append(&mut j,"r",r("o","t","v1"));let b=append(&mut j,"s",start("o","v1"));drop(j);
        let j=open(&t,a);assert_eq!(j.receipt(),b);assert_eq!(j.entry("o").unwrap().state,State::Started);
    }
    #[test]fn lock_blocks_second_writer(){
        let t=Temp::new();let j=create(&t);let a=j.receipt();
        assert!(matches!(Journal::open(&t.path(),Mode::Synthetic,"test",a),Err(Error::Locked)));
        drop(j);assert!(open(&t,a).recovery_required());
    }
    #[test]fn insufficient_money_or_minutes_is_atomic(){
        let t=Temp::new();let mut j=Journal::create(&t.path(),Mode::Synthetic,"test",200,15).unwrap();
        append(&mut j,"r",r("o","t","v1"));let b=j.balance().unwrap();let a=j.receipt();
        assert_eq!(j.append("r2",r("o2","t2","v1")),Err(Error::Budget));assert_eq!(j.balance().unwrap(),b);assert_eq!(j.receipt(),a);
    }
    #[test]fn simulated_write_failure_poisoned(){
        let t=Temp::new();let mut j=create(&t);j.file=OpenOptions::new().write(true).open("/dev/full").unwrap();
        assert_eq!(j.append("r",r("o","t","v1")),Err(Error::Io));
        assert_eq!(j.balance(),Err(Error::Poisoned));assert_eq!(j.append("r2",r("o2","t2","v1")),Err(Error::Poisoned));
    }
    #[test]fn real_mode_closed_and_create_not_overwrite(){
        let t=Temp::new();assert!(matches!(Journal::create(&t.path(),Mode::Real,"test",300,30),Err(Error::RealDisabled)));
        let j=create(&t);let a=j.receipt();drop(j);
        assert!(matches!(Journal::create(&t.path(),Mode::Synthetic,"test",0,0),Err(Error::Io)));
        assert!(matches!(Journal::open(&t.path(),Mode::Real,"test",a),Err(Error::RealDisabled)));
    }
    // Invoked in a separate process by the next test. Normal workspace run is a no-op.
    #[test]fn abrupt_child(){
        let Ok(path)=std::env::var("LRE_SYNTHETIC_CRASH_CHILD")else{return;};
        let path=PathBuf::from(path);
        let a=Receipt{sequence:0,checksum:std::env::var("LRE_SYNTHETIC_CRASH_ANCHOR").unwrap().parse().unwrap()};
        let mut j=Journal::open(&path,Mode::Synthetic,"test",a).unwrap();
        append(&mut j,"boot-recover",Command::Recover);
        append(&mut j,"r",r("o","t","v1"));append(&mut j,"s",start("o","v1"));
        std::process::exit(73);
    }
    #[test]fn abrupt_process_exit_preserves_started_obligation(){
        let t=Temp::new();let j=create(&t);let a=j.receipt();drop(j);
        let status=std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","recovery::tests::abrupt_child","--nocapture"])
            .env("LRE_SYNTHETIC_CRASH_CHILD",t.path()).env("LRE_SYNTHETIC_CRASH_ANCHOR",a.checksum.to_string()).status().unwrap();
        assert_eq!(status.code(),Some(73));
        let mut j=open(&t,a);assert_eq!(j.entry("o").unwrap().state,State::Started);
        append(&mut j,"restart-recover",Command::Recover);
        assert_eq!(j.entry("o").unwrap().state,State::Uncertain);assert_eq!(j.balance().unwrap().uncertain_money,100);
    }
    #[test]fn dispatch_reservation_projection_reconciles(){
        use crate::{capability::tests::{dossier,spec},dispatch::{Pool,Task},routing::{Request,TaskClass,Gate,EvidenceKind,Permission,Locality}};
        let t=Temp::new();let mut j=create(&t);let(mut p,a)=Pool::new(Mode::Synthetic,1,300,30).unwrap();
        p.register(&a.registrar,dossier("a",100,10),5).unwrap();let sp=spec("a",100,10);
        p.submit(&a.worker,Task{id:"t".into(),material_revision:"v1".into(),request:Request{mode:Mode::Synthetic,class:TaskClass::DirectExtraction,
            classification_confirmed:Gate::Confirmed,minimized:Gate::Confirmed,remote_processing:Gate::Denied,review_available:Gate::Confirmed,
            benchmark_revision:"bench".into(),price_revision:"price".into(),evidence:EvidenceKind::SyntheticAssumption,remaining_micro_usd:300,
            permissions:vec![Permission{descriptor:sp.descriptor,config_revision:"cfg".into(),locality:Locality::Local,processing:Gate::Confirmed}]}}).unwrap();
        let x=p.propose(&a.allocator,"t").unwrap();let o=p.reserve(&a.worker,"o",x).unwrap();
        append(&mut j,"r",Command::Reserve{reservation:Reservation::from_order(&o,"auth-v1").unwrap()});
        let pb=p.balance(&a.finance).unwrap();let jb=j.balance().unwrap();
        assert_eq!((pb.free_micro_usd,pb.reserved_micro_usd,pb.free_minutes,pb.reserved_minutes),(jb.available_money,jb.reserved_money,jb.available_minutes,jb.reserved_minutes));
        append(&mut j,"s",start("o","v1"));p.start(&a.allocator,"o").unwrap();
        assert_eq!(p.finish(&a.allocator,"o"),Ok(DispatchState::CompletedCandidate));
        append(&mut j,"done",Command::Complete{order_id:"o".into()});
        assert_eq!(p.balance(&a.finance).unwrap().consumed_micro_usd,j.balance().unwrap().consumed_money);
    }

    #[test]fn revocation_persists_and_releases_only_unstarted(){
        let t=Temp::new();let mut j=create(&t);append(&mut j,"r",r("o","t","v1"));append(&mut j,"r2",r("o2","t2","v1"));append(&mut j,"s",start("o","v1"));
        let a=append(&mut j,"revoke",Command::RevokeRun{run_id:"run-a".into()});drop(j);
        let mut j=open(&t,a);append(&mut j,"recover",Command::Recover);
        assert!(j.run_revoked("run-a"));assert_eq!(j.entry("o").unwrap().state,State::Uncertain);assert_eq!(j.entry("o2").unwrap().state,State::Cancelled);
        assert_eq!(j.balance().unwrap().available_money,200);assert_eq!(j.append("r3",r("o3","t3","v1")),Err(Error::State));
    }
    #[test]fn emergency_tail_reserved_for_protection(){
        let t=Temp::new();let mut j=create(&t);
        // 510 reserve/cancel events, one live reserve, 1024 invalidations, plus Init.
        for i in 0..255{
            let id=format!("o-{i}");let task=format!("t-{i}");
            append(&mut j,&format!("reserve-{i}"),r(&id,&task,"v1"));
            append(&mut j,&format!("cancel-{i}"),Command::Cancel{order_id:id});
        }
        append(&mut j,"r",r("o","t","v1"));
        for i in 0..1024{
            append(&mut j,&format!("invalidate-{i}"),Command::Invalidate{task_id:format!("unused-{i}"),material_revision:"v1".into()});
        }
        assert_eq!(j.receipt().sequence,(NORMAL_EVENTS-1) as u64);
        assert_eq!(j.append("s",start("o","v1")),Err(Error::Limit));
        assert_eq!(j.append("r2",r("o2","t2","v1")),Err(Error::Limit));
        let a=append(&mut j,"cancel",Command::Cancel{order_id:"o".into()});
        assert_eq!(j.balance().unwrap().available_money,300);drop(j);
        let mut j=open(&t,a);append(&mut j,"recover",Command::Recover);
        assert_eq!(j.balance().unwrap().available_money,300);
    }
}
