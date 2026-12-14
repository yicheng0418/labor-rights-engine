//! SHIELD-005A-5C-1: synthetic evidence investigation and independent review planning.
//! Hypotheses are models, not accusations. No evidence collection, fact promotion,
//! real assignment, payment, identity authentication, or legal decision occurs.
use crate::{Check,reservation_fen};
use lre_core::{cohort::Mode,procedure::Date};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_ITEMS:usize=64;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Prediction{Yes,No,Unspecified}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Hypothesis{pub id:String,pub predictions:BTreeMap<String,Prediction>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Observation{Unknown,ReportedYes,ReportedNo,ReviewedYes,ReviewedNo,Disputed}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Probe{
    pub id:String,pub observation:Observation,
    /// Externally reviewed permission and relevance for a minimized, lawful record request.
    pub permission:Check,pub necessary:Check,pub minimized:Check,
    /// For planning only; not an estimate of evidentiary strength.
    pub minutes:u32,pub source_ref:Option<String>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{pub mode:Mode,pub fact_id:String,pub revision:u32,pub hypotheses:Vec<Hypothesis>,pub probes:Vec<Probe>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{RealDataDisabled,InvalidInput,DuplicateId,UnknownProbe,UnreviewedSource,Limit}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fit{NotExcluded,ConditionallyContradicted}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Finding{pub hypothesis_id:String,pub fit:Fit,pub contradicting_probes:Vec<String>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Candidate{pub probe_id:String,pub separating_pairs:u32,pub minutes:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub fact_id:String,pub revision:u32,
    pub findings:Vec<Finding>,pub candidates:Vec<Candidate>,pub disputed_probes:Vec<String>,pub blocked_probes:Vec<String>,
    /// If all listed explanations fail, broaden hypotheses; never select a winner by default.
    pub all_listed_contradicted:bool,
    /// An investigation report cannot promote a fact or establish legal liability.
    pub fact_promotion_authorized:bool,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn known(o:Observation)->Option<Prediction>{match o{Observation::ReviewedYes=>Some(Prediction::Yes),Observation::ReviewedNo=>Some(Prediction::No),_=>None}}
fn opposite(a:Prediction,b:Prediction)->bool{matches!((a,b),(Prediction::Yes,Prediction::No)|(Prediction::No,Prediction::Yes))}
fn permitted(p:&Probe)->bool{p.permission==Check::Confirmed&&p.necessary==Check::Confirmed&&p.minimized==Check::Confirmed}
fn prediction(h:&Hypothesis,id:&str)->Prediction{h.predictions.get(id).copied().unwrap_or(Prediction::Unspecified)}
pub fn plan(i:&Input)->Result<Report,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDataDisabled);}
    if i.hypotheses.len()>MAX_ITEMS||i.probes.len()>MAX_ITEMS{return Err(Error::Limit);}
    if !token(&i.fact_id)||i.hypotheses.len()<2{return Err(Error::InvalidInput);}
    let mut probes=BTreeMap::new();
    for p in &i.probes{
        if !token(&p.id)||p.minutes==0{return Err(Error::InvalidInput);}
        if known(p.observation).is_some()&&!p.source_ref.as_ref().is_some_and(|s|token(s)){return Err(Error::UnreviewedSource);}
        if probes.insert(p.id.as_str(),p).is_some(){return Err(Error::DuplicateId);}
    }
    let mut ids=BTreeSet::new();
    let mut findings=Vec::new();let mut survivors=Vec::new();
    for h in &i.hypotheses{
        if !token(&h.id){return Err(Error::InvalidInput);}
        if !ids.insert(h.id.as_str()){return Err(Error::DuplicateId);}
        if h.predictions.keys().any(|k|!probes.contains_key(k.as_str())){return Err(Error::UnknownProbe);}
        let conflicts:Vec<_>=i.probes.iter().filter(|p|permitted(p)&&known(p.observation).is_some_and(|v|opposite(v,prediction(h,&p.id)))).map(|p|p.id.clone()).collect();
        let fit=if conflicts.is_empty(){survivors.push(h);Fit::NotExcluded}else{Fit::ConditionallyContradicted};
        findings.push(Finding{hypothesis_id:h.id.clone(),fit,contradicting_probes:conflicts});
    }
    let mut candidates=Vec::new();
    for p in &i.probes{
        if known(p.observation).is_some()||!permitted(p){continue;}
        let mut pairs=0;
        for (j,a) in survivors.iter().enumerate(){for b in survivors.iter().skip(j+1){
            if opposite(prediction(a,&p.id),prediction(b,&p.id)){pairs+=1;}
        }}
        if pairs>0{candidates.push(Candidate{probe_id:p.id.clone(),separating_pairs:pairs,minutes:p.minutes});}
    }
    // Lexicographic planning heuristic, not probability, optimality or truth score.
    candidates.sort_by(|a,b|b.separating_pairs.cmp(&a.separating_pairs).then(a.minutes.cmp(&b.minutes)).then(a.probe_id.cmp(&b.probe_id)));
    Ok(Report{fact_id:i.fact_id.clone(),revision:i.revision,findings,candidates,blocked_probes:i.probes.iter().filter(|p|!permitted(p)).map(|p|p.id.clone()).collect(),disputed_probes:i.probes.iter().filter(|p|p.observation==Observation::Disputed).map(|p|p.id.clone()).collect(),
        all_listed_contradicted:survivors.is_empty(),fact_promotion_authorized:false})
}
/// Separate paid review proposal; no authority to issue a fact-session review ticket.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReviewTask{
    pub fact_id:String,pub revision:u32,pub excluded_people:Vec<String>,pub scope:String,
    pub minutes:u32,pub rate_fen:u64,pub reserved_fen:u64,
    pub funding:Check,pub agreement:Check,pub material_permission:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Reviewer{
    pub id:String,pub scope:String,pub human:Check,pub qualified:Check,pub independent:Check,
    pub willing:Check,pub available_minutes:u32,pub valid_until:Date,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReviewHold{Invalid,StaleRevision,Independence,Qualification,Consent,Funding,Time,Permission}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ReviewPlan{Proposed{fact_id:String,revision:u32,reviewer_id:String,reservation_fen:u64},Held(Vec<ReviewHold>)}
pub fn propose_review(mode:Mode,t:&ReviewTask,p:&Reviewer,current_revision:u32,as_of:Date)->ReviewPlan{
    let mut h=Vec::new();
    if mode!=Mode::Synthetic||!token(&t.fact_id)||!token(&p.id)||!token(&t.scope)||t.excluded_people.is_empty()||t.excluded_people.iter().any(|s|!token(s)){h.push(ReviewHold::Invalid);}
    if t.revision!=current_revision{h.push(ReviewHold::StaleRevision);}
    if t.excluded_people.contains(&p.id)||p.independent!=Check::Confirmed{h.push(ReviewHold::Independence);}
    if p.scope!=t.scope||p.human!=Check::Confirmed||p.qualified!=Check::Confirmed||p.valid_until<as_of{h.push(ReviewHold::Qualification);}
    if p.willing!=Check::Confirmed||t.agreement!=Check::Confirmed{h.push(ReviewHold::Consent);}
    let reserve=reservation_fen(t.minutes,t.rate_fen);
    if t.funding!=Check::Confirmed||!reserve.is_some_and(|n|n<=t.reserved_fen){h.push(ReviewHold::Funding);}
    if t.minutes==0||p.available_minutes<t.minutes{h.push(ReviewHold::Time);}
    if t.material_permission!=Check::Confirmed{h.push(ReviewHold::Permission);}
    if !h.is_empty(){return ReviewPlan::Held(h);}
    ReviewPlan::Proposed{fact_id:t.fact_id.clone(),revision:t.revision,reviewer_id:p.id.clone(),reservation_fen:t.reserved_fen}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn probe(id:&str,minutes:u32)->Probe{Probe{id:id.into(),observation:Observation::Unknown,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes,source_ref:None}}
    fn h(id:&str,a:Prediction,b:Prediction)->Hypothesis{Hypothesis{id:id.into(),predictions:BTreeMap::from([("a".into(),a),("b".into(),b)])}}
    fn sample()->Input{use Prediction::*;Input{mode:Mode::Synthetic,fact_id:"f".into(),revision:1,hypotheses:vec![h("h1",Yes,Yes),h("h2",No,Yes),h("h3",No,No)],probes:vec![probe("a",5),probe("b",10)]}}
    #[test]fn prioritizes_discrimination_then_time(){let r=plan(&sample()).unwrap();assert_eq!(r.candidates[0].probe_id,"a");assert_eq!(r.candidates[0].separating_pairs,2);}
    #[test]fn reported_does_not_exclude(){let mut i=sample();i.probes[0].observation=Observation::ReportedYes;assert!(plan(&i).unwrap().findings.iter().all(|f|f.fit==Fit::NotExcluded));}
    #[test]fn reviewed_conflict_is_conditional(){let mut i=sample();i.probes[0].observation=Observation::ReviewedYes;i.probes[0].source_ref=Some("src".into());let r=plan(&i).unwrap();assert_eq!(r.findings[1].fit,Fit::ConditionallyContradicted);assert_eq!(r.findings[2].fit,Fit::ConditionallyContradicted);assert!(!r.fact_promotion_authorized);}
    #[test]fn source_required(){let mut i=sample();i.probes[0].observation=Observation::ReviewedYes;assert_eq!(plan(&i),Err(Error::UnreviewedSource));}
    #[test]fn disputed_not_resolved_by_vote(){let mut i=sample();i.probes[0].observation=Observation::Disputed;let r=plan(&i).unwrap();assert_eq!(r.disputed_probes,vec!["a".to_string()]);assert!(r.findings.iter().all(|f|f.fit==Fit::NotExcluded));}
    #[test]fn permission_and_minimization_gate(){let mut i=sample();i.probes[0].permission=Check::Unknown;i.probes[1].minimized=Check::Refuted;assert!(plan(&i).unwrap().candidates.is_empty());}
    #[test]fn unauthorized_reviewed_observation_not_used(){let mut i=sample();i.probes[0].observation=Observation::ReviewedYes;i.probes[0].source_ref=Some("src".into());i.probes[0].permission=Check::Refuted;let r=plan(&i).unwrap();assert!(r.findings.iter().all(|f|f.fit==Fit::NotExcluded));assert_eq!(r.blocked_probes,vec!["a".to_string()]);assert_eq!(r.revision,1);}
    #[test]fn unspecified_not_opposite(){let mut i=sample();for h in &mut i.hypotheses{h.predictions.insert("a".into(),Prediction::Unspecified);}assert!(plan(&i).unwrap().candidates.iter().all(|p|p.probe_id!="a"));}
    #[test]fn all_contradicted_no_winner(){let mut i=sample();i.probes[0].observation=Observation::ReviewedYes;i.probes[1].observation=Observation::ReviewedNo;for p in &mut i.probes{p.source_ref=Some("src".into());}let r=plan(&i).unwrap();assert!(r.all_listed_contradicted);assert!(r.candidates.is_empty());assert!(!r.fact_promotion_authorized);}
    #[test]fn duplicate_unknown_and_real_rejected(){let mut i=sample();i.hypotheses.push(i.hypotheses[0].clone());assert_eq!(plan(&i),Err(Error::DuplicateId));let mut i=sample();i.hypotheses[0].predictions.insert("z".into(),Prediction::Yes);assert_eq!(plan(&i),Err(Error::UnknownProbe));i.mode=Mode::Real;assert_eq!(plan(&i),Err(Error::RealDataDisabled));}
    fn d()->Date{Date::new(2026,12,14).unwrap()}
    fn task()->ReviewTask{ReviewTask{fact_id:"f".into(),revision:1,excluded_people:vec!["author".into(),"allocator".into()],scope:"facts".into(),minutes:30,rate_fen:12000,reserved_fen:6000,funding:Check::Confirmed,agreement:Check::Confirmed,material_permission:Check::Confirmed}}
    fn reviewer()->Reviewer{Reviewer{id:"independent".into(),scope:"facts".into(),human:Check::Confirmed,qualified:Check::Confirmed,independent:Check::Confirmed,willing:Check::Confirmed,available_minutes:30,valid_until:d()}}
    #[test]fn funded_proposal_not_review(){assert_eq!(propose_review(Mode::Synthetic,&task(),&reviewer(),1,d()),ReviewPlan::Proposed{fact_id:"f".into(),revision:1,reviewer_id:"independent".into(),reservation_fen:6000});}
    #[test]fn author_and_allocator_excluded(){for id in ["author","allocator"]{let mut p=reviewer();p.id=id.into();assert!(matches!(propose_review(Mode::Synthetic,&task(),&p,1,d()),ReviewPlan::Held(h) if h.contains(&ReviewHold::Independence)));}}
    #[test]fn stale_revision_blocks(){assert!(matches!(propose_review(Mode::Synthetic,&task(),&reviewer(),2,d()),ReviewPlan::Held(h) if h.contains(&ReviewHold::StaleRevision)));}
    #[test]fn unpaid_or_unwilling_or_unqualified_held(){let mut t=task();t.reserved_fen=5999;let mut p=reviewer();p.willing=Check::Unknown;p.qualified=Check::Unknown;assert!(matches!(propose_review(Mode::Synthetic,&t,&p,1,d()),ReviewPlan::Held(h) if h.contains(&ReviewHold::Funding)&&h.contains(&ReviewHold::Consent)&&h.contains(&ReviewHold::Qualification)));}
    #[test]fn no_real_proposals(){assert!(matches!(propose_review(Mode::Real,&task(),&reviewer(),1,d()),ReviewPlan::Held(h) if h.contains(&ReviewHold::Invalid)));}
}
