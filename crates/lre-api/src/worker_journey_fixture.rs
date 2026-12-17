//! EXPOSE-007B: fixed worker journey preview, no user supplied facts.
use lre_human::{expose_journey::{Session,Next},expose_journey_fixture::{self as fixture,Receipt}};
use lre_core::{procedure::Date,remedy::Progress};
use serde::{Deserialize,Serialize};
#[derive(Debug,Clone,Copy,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Scenario{Partial,Unverified,Met}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{schema_version:String,mode:String,scenario:Scenario}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Error{RequestTooLarge,InvalidJsonOrShape,UnsupportedVersion,SyntheticModeRequired,FixtureFailure}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct Response{
    pub scenario:Scenario,pub synthetic_only:bool,pub real_service_authorized:bool,
    pub legal_entitlement_fen:Option<i64>,pub fee_fen:Option<i64>,pub matched_receipts_fen:Option<i64>,
    pub target_fen:Option<i64>,pub remaining_target_fen:Option<i64>,pub observed_unreturned_fen:Option<i64>,
    pub progress:&'static str,pub next:&'static str,pub closed_route:bool,
}
pub fn evaluate_json(bytes:&[u8])->Result<Response,Error>{
    if bytes.len()>512{return Err(Error::RequestTooLarge);}
    let req:Request=serde_json::from_slice(bytes).map_err(|_|Error::InvalidJsonOrShape)?;
    if req.schema_version!="1"{return Err(Error::UnsupportedVersion);}
    if req.mode!="synthetic_fixture"{return Err(Error::SyntheticModeRequired);}
    let (revision,receipt)=match req.scenario{Scenario::Partial=>(1,Receipt::None),Scenario::Unverified=>(2,Receipt::Reported),Scenario::Met=>(3,Receipt::Reviewed)};
    let(i,q)=fixture::snapshot(revision,receipt);
    let date=Date::new(2026,12,15).ok_or(Error::FixtureFailure)?;
    let mut session=Session::new(i,q,"fixture-author",date).map_err(|_|Error::FixtureFailure)?;
    session.accept_review(&fixture::assessment(&session),date).map_err(|_|Error::FixtureFailure)?;
    let v=session.view().map_err(|_|Error::FixtureFailure)?;
    let progress=match v.progress{Progress::Unknown=>"unknown",Progress::NoReceipt=>"no_receipt",Progress::Partial=>"partial",Progress::Met=>"met",Progress::AboveTarget=>"above_target"};
    let next=match v.next{Next::VerifyCash=>"verify_cash",Next::VerifyTargetOrProcedure=>"verify_target_or_procedure",Next::FollowUpUnmetTarget=>"follow_up_unmet_target",Next::ReviewExcess=>"review_excess",Next::TargetMet=>"target_met"};
    Ok(Response{scenario:req.scenario,synthetic_only:true,real_service_authorized:false,legal_entitlement_fen:v.legal_entitlement_fen,
        fee_fen:v.fee_fen,matched_receipts_fen:v.matched_receipts_fen,target_fen:v.target_fen,remaining_target_fen:v.remaining_target_fen,
        observed_unreturned_fen:v.observed_unreturned_fen,progress,next,closed_route:v.closed_route})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn run(s:&str)->Response{evaluate_json(format!(r#"{{"schema_version":"1","mode":"synthetic_fixture","scenario":"{s}"}}"#).as_bytes()).unwrap()}
    #[test]fn same_case_three_states(){
        let a=run("partial");let b=run("unverified");let c=run("met");
        for r in [&a,&b,&c]{assert_eq!(r.fee_fen,Some(2_000_000));assert_eq!(r.target_fen,Some(1_200_000));assert!(r.closed_route&&r.synthetic_only&&!r.real_service_authorized);assert_eq!(r.legal_entitlement_fen,None);}
        assert_eq!((a.matched_receipts_fen,a.remaining_target_fen,a.observed_unreturned_fen,a.next),(Some(300_000),Some(900_000),Some(1_700_000),"follow_up_unmet_target"));
        assert_eq!((b.matched_receipts_fen,b.remaining_target_fen,b.observed_unreturned_fen,b.next),(Some(300_000),None,None,"verify_cash"));
        assert_eq!((c.matched_receipts_fen,c.remaining_target_fen,c.observed_unreturned_fen,c.next),(Some(1_200_000),Some(0),Some(800_000),"target_met"));
    }
    #[test]fn only_fixed_inputs(){
        for s in [r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial","amount":123}"#,r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial","scenario":"met"}"#,r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"other"}"#]{assert_eq!(evaluate_json(s.as_bytes()),Err(Error::InvalidJsonOrShape));}
        assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"real","scenario":"partial"}"#),Err(Error::SyntheticModeRequired));
        assert_eq!(evaluate_json(&[b' ';513]),Err(Error::RequestTooLarge));
        assert_eq!(evaluate_json(br#"{"schema_version":"2","mode":"synthetic_fixture","scenario":"partial"}"#),Err(Error::UnsupportedVersion));
    }
}
