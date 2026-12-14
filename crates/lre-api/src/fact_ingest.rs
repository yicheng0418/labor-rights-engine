//! Strict offline JSON ingestion. No field can specify an actor, approval or completeness.
//! Synthetic session and host-held local access handle are required; no HTTP/MCP/WASM route.
use lre_core::{fact_registry as r,fact_session as s};
use serde::{Deserialize,Deserializer};
pub const MAX_BYTES:usize=2048;
#[derive(Debug,Clone,Copy,Deserialize)]
#[serde(rename_all="snake_case")]
enum Kind{Dispatch,Bonus,ActualDeduction,ClaimedPayment,Receipt}
impl From<Kind> for r::Kind{
    fn from(k:Kind)->Self{match k{Kind::Dispatch=>Self::Dispatch,Kind::Bonus=>Self::Bonus,
        Kind::ActualDeduction=>Self::ActualDeduction,Kind::ClaimedPayment=>Self::ClaimedPayment,Kind::Receipt=>Self::Receipt}}
}
#[derive(Debug,Clone,Copy,Deserialize)]
#[serde(rename_all="snake_case")]
enum Source{WorkerStatement,SettlementRecord,PaymentStatement,ReceiptRecord,Other}
impl From<Source> for r::SourceKind{
    fn from(v:Source)->Self{match v{Source::WorkerStatement=>Self::WorkerStatement,Source::SettlementRecord=>Self::SettlementRecord,
        Source::PaymentStatement=>Self::PaymentStatement,Source::ReceiptRecord=>Self::ReceiptRecord,Source::Other=>Self::Other}}
}
fn nullable<'de,D:Deserializer<'de>,T:Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{Option::<T>::deserialize(d)}
#[derive(Debug,Deserialize)]
#[serde(tag="operation",rename_all="snake_case",deny_unknown_fields)]
enum Command{
    Register{fact_id:String,event_id:String,kind:Kind},
    Submit{fact_id:String,observation_id:String,source_ref:String,origin_group:String,source_kind:Source,
        #[serde(deserialize_with="nullable")] amount_fen:Option<i64>,recorded_on:String},
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{schema_version:String,mode:String,command:Command}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{TooLarge,InvalidShape,UnsupportedVersion,SyntheticRequired,InvalidDate,Session(s::Error)}
/// No access handle is constructed from JSON. All observations remain unreviewed.
pub fn ingest(session:&mut s::Session,access:&s::Access,bytes:&[u8])->Result<(),Error>{
    if bytes.len()>MAX_BYTES{return Err(Error::TooLarge);}
    let req:Request=serde_json::from_slice(bytes).map_err(|_|Error::InvalidShape)?;
    if req.schema_version!="1"{return Err(Error::UnsupportedVersion);}
    if req.mode!="synthetic_observation"{return Err(Error::SyntheticRequired);}
    match req.command{
        Command::Register{fact_id,event_id,kind}=>session.register(access,r::Key{fact_id,event_id,kind:kind.into()}),
        Command::Submit{fact_id,observation_id,source_ref,origin_group,source_kind,amount_fen,recorded_on}=>{
            let recorded_on=crate::date(&recorded_on).map_err(|_|Error::InvalidDate)?;
            session.submit(access,&fact_id,r::Observation{id:observation_id,source_ref,origin_group,source_kind:source_kind.into(),amount_fen,recorded_on})
        }
    }.map_err(Error::Session)
}
#[cfg(test)]
mod tests{
    use super::*;
    use lre_core::{cohort::Mode,procedure::Date,shield::{Scope,Basis,Currency}};
    use serde_json::{Value,json};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn session()->(s::Session,s::Authorities){s::Session::new(Mode::Synthetic,Scope{
        ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),period_start:d(1),period_end:d(7),cycle_id:"week".into(),
        jurisdiction:"SYNTHETIC".into(),rule_version:Some("v1".into()),currency:Currency::Cny,basis:Basis::Net},d(14)).unwrap()}
    fn reg()->Value{json!({"schema_version":"1","mode":"synthetic_observation","command":{"operation":"register","fact_id":"f","event_id":"e","kind":"dispatch"}})}
    fn sub()->Value{json!({"schema_version":"1","mode":"synthetic_observation","command":{"operation":"submit","fact_id":"f","observation_id":"o","source_ref":"src","origin_group":"origin","source_kind":"settlement_record","amount_fen":5000,"recorded_on":"2026-12-08"}})}
    fn call(s:&mut s::Session,a:&s::Access,v:Value)->Result<(),Error>{ingest(s,a,v.to_string().as_bytes())}
    fn sample()->(s::Session,s::Authorities){let(mut s,a)=session();call(&mut s,&a.extractor,reg()).unwrap();(s,a)}
    #[test]fn reported_only(){let(mut s,a)=sample();call(&mut s,&a.extractor,sub()).unwrap();assert_eq!(s.view(&a.worker,"f").unwrap().state,r::State::Reported);}
    #[test]fn explicit_null_is_unknown(){let(mut s,a)=sample();let mut v=sub();v["command"]["amount_fen"]=Value::Null;call(&mut s,&a.extractor,v).unwrap();assert_eq!(s.view(&a.worker,"f").unwrap().state,r::State::Unknown);}
    #[test]fn missing_amount_rejected(){let(mut s,a)=sample();let mut v=sub();v["command"].as_object_mut().unwrap().remove("amount_fen");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidShape));}
    #[test]fn caller_cannot_claim_actor(){let(mut s,a)=sample();let mut v=sub();v["actor"]=json!("reviewer");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidShape));}
    #[test]fn forged_review_rejected(){let(mut s,a)=sample();let mut v=sub();v["command"]["reviewed"]=json!(true);assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidShape));}
    #[test]fn review_command_rejected(){let(mut s,a)=sample();let v=json!({"schema_version":"1","mode":"synthetic_observation","command":{"operation":"review","fact_id":"f"}});assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidShape));}
    #[test]fn legal_deduction_kind_rejected(){let(mut s,a)=session();let mut v=reg();v["command"]["kind"]=json!("reviewed_deduction");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidShape));}
    #[test]fn duplicate_field_rejected(){let(mut s,a)=sample();let raw=sub().to_string().replacen("\"amount_fen\":5000","\"amount_fen\":5000,\"amount_fen\":6000",1);assert_eq!(ingest(&mut s,&a.extractor,raw.as_bytes()),Err(Error::InvalidShape));}
    #[test]fn reviewer_cannot_ingest(){let(mut s,a)=sample();assert_eq!(call(&mut s,&a.reviewer,sub()),Err(Error::Session(s::Error::Forbidden)));}
    #[test]fn foreign_access_denied(){let(mut s,_)=sample();let(_,b)=session();assert_eq!(call(&mut s,&b.extractor,sub()),Err(Error::Session(s::Error::ForeignSession)));}
    #[test]fn real_and_version_rejected(){let(mut s,a)=sample();let mut v=sub();v["mode"]=json!("real");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::SyntheticRequired));let mut v=sub();v["schema_version"]=json!("2");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::UnsupportedVersion));}
    #[test]fn dates_and_amounts_rejected(){let(mut s,a)=sample();let mut v=sub();v["command"]["recorded_on"]=json!("2026-02-30");assert_eq!(call(&mut s,&a.extractor,v),Err(Error::InvalidDate));let mut v=sub();v["command"]["amount_fen"]=json!(-1);assert_eq!(call(&mut s,&a.extractor,v),Err(Error::Session(s::Error::Registry(r::Error::InvalidAmount))));}
    #[test]fn size_limit(){let(mut s,a)=sample();assert_eq!(ingest(&mut s,&a.extractor,&vec![b' ';MAX_BYTES+1]),Err(Error::TooLarge));}
    #[test]fn full_ingest_review_revoke_chain(){let(mut s,a)=sample();call(&mut s,&a.extractor,sub()).unwrap();let rev=r::Review{expected_revision:1,observations:vec!["o".into()],amount_fen:5000,review_ref:"review".into(),reviewed_on:d(10)};
        let t=s.review(&a.reviewer,"f",rev).unwrap();let snap=s.snapshot_ticket(&a.worker).unwrap();assert_eq!(s.calculate(&a.worker,&snap).unwrap().dispatch.reviewed_fen,5000);
        let mut next=sub();next["command"]["observation_id"]=json!("o2");next["command"]["amount_fen"]=json!(6000);
        call(&mut s,&a.extractor,next).unwrap();assert_eq!(s.view(&a.worker,"f").unwrap().state,r::State::Disputed);
        assert_eq!(s.checked_entry(&a.worker,&t),Err(s::Error::Stale));assert_eq!(s.calculate(&a.worker,&snap),Err(s::Error::Stale));
        let fresh=s.snapshot_ticket(&a.worker).unwrap();assert_eq!(s.calculate(&a.worker,&fresh).unwrap().reviewed_net_due_fen,None);}
}
