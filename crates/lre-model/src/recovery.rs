//! EXPOSE-006L: durable, metadata-only synthetic recovery journal (Linux).
//! No network execution, authorization restoration, wage settlement or real data.
//! One OS-locked writer; every new event is synced before a durable receipt is returned.
use serde::{Serialize,Deserialize};
use std::{collections::{BTreeMap,BTreeSet},fs::{File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path};
use crate::{routing::Mode,dispatch::{Order,State as DispatchState}};
const MAX_BYTES:usize=8*1024*1024;
const MAX_LINE:usize=4096;
const MAX_EVENTS:usize=2048;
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
    Recover,
    ReconcileConsumed{order_id:String,reviewer_a:String,reviewer_b:String,evidence_ref:String},
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="type",deny_unknown_fields)]
enum Event{Init{journal_id:String,money:u64,minutes:u32},Apply{command_id:String,command:Command}}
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
    commands:BTreeMap<String,(Command,Receipt)>,
}
impl Ledger{
    fn new(id:String,money:u64,minutes:u32)->Result<Self,Error>{
        if !crate::valid_label(&id){return Err(Error::Invalid);}
        Ok(Self{id,money,minutes,orders:BTreeMap::new(),invalidated:BTreeSet::new(),commands:BTreeMap::new()})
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
                if self.invalidated.contains(&(r.task_id.clone(),r.material_revision.clone())){return Err(Error::State);}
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
        let mut file=OpenOptions::new().read(true).write(true).create_new(true).open(path).map_err(|_|Error::Io)?;
        file.try_lock().map_err(|_|Error::Locked)?;
        let(b,last)=encode(Record{sequence:0,previous:0,event:Event::Init{journal_id:id.into(),money,minutes}})?;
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
                Event::Init{journal_id,money,minutes} if i==0=>{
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
        let mut staged=self.ledger.clone();staged.apply(&c)?;
        let(b,last)=encode(Record{sequence:self.last.sequence+1,previous:self.last.checksum,event:Event::Apply{command_id:id.into(),command:c.clone()}})?;
        if self.bytes.checked_add(b.len()).ok_or(Error::Limit)?>MAX_BYTES{return Err(Error::Limit);}
        if self.file.write_all(&b).and_then(|_|self.file.sync_all()).is_err(){self.poisoned=true;return Err(Error::Io);}
        staged.commands.insert(id.into(),(c.clone(),last));self.ledger=staged;self.last=last;self.bytes+=b.len();
        if c==Command::Recover{self.recovery_required=false;}
        Ok(Applied::Committed(last))
    }
}
