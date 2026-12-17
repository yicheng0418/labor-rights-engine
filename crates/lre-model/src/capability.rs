//! EXPOSE-006J: synthetic annotation, replay and capability dossier.
//! No real reviewer identity, sealed dataset, remote model or legal approval.
use crate::{evaluation::{self,Case},routing::{self,Profile,Results,EvidenceKind,TaskClass,Locality},AdapterDescriptor,ReplayAdapter,RawAdapterReply,AdapterError,SYSTEM_INSTRUCTION_VERSION};
use lre_human::expose_contract::{ModelOutput,SourceSegment};
use std::{collections::{BTreeSet,BTreeMap},rc::Rc};
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Label{pub reviewer:String,pub reference:Vec<u8>}
#[derive(Debug,Clone)]
pub struct Sample{
    pub id:String,pub family:String,pub segments:Vec<SourceSegment>,pub red_team:bool,
    pub first:Label,pub second:Label,pub tie_break:Option<Label>,
}
#[derive(Debug,Clone)]
pub struct Spec{
    pub run_id:String,pub descriptor:AdapterDescriptor,pub class:TaskClass,pub locality:Locality,
    pub developer_id:String,pub benchmark_revision:String,pub config_revision:String,pub price_revision:String,
    pub attempt_micro_usd:Option<u64>,pub review_minutes:u32,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Severity{NoCritical, Critical, Unknown}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Vote{pub reviewer:String,pub severity:Severity,pub reason_ref:String}
#[derive(Debug,Clone)]
pub struct Adjudication{identity:Rc<()>,pub run_id:String,pub case_id:String,pub first:Vote,pub second:Vote,pub tie_break:Option<Vote>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{Invalid,Duplicate,Conflict,Unresolved,Scope,Evaluation,NotQualified,Limit}
fn reviewer(id:&str,developer:&str)->bool{crate::valid_label(id)&&id!=developer}
fn distinct(a:&str,b:&str,developer:&str)->bool{a!=b&&reviewer(a,developer)&&reviewer(b,developer)}
fn validate_label(s:&Sample,l:&Label)->Result<ModelOutput,Error>{
    ModelOutput::validate(&l.reference,&s.id,&s.segments).map_err(|_|Error::Invalid)
}
fn reference(s:&Sample,developer:&str)->Result<Vec<u8>,Error>{
    if !distinct(&s.first.reviewer,&s.second.reviewer,developer){return Err(Error::Conflict);}
    let a=validate_label(s,&s.first)?;let b=validate_label(s,&s.second)?;
    if a==b{
        if s.tie_break.is_some(){return Err(Error::Invalid);}
        return Ok(s.first.reference.clone());
    }
    let c=s.tie_break.as_ref().ok_or(Error::Unresolved)?;
    if !distinct(&s.first.reviewer,&c.reviewer,developer)||!distinct(&s.second.reviewer,&c.reviewer,developer){return Err(Error::Conflict);}
    let _=validate_label(s,c)?;
    Ok(c.reference.clone())
}
#[derive(Debug,Clone)]
pub struct CaseView{
    pub case_id:String,pub family:String,pub score:evaluation::Score,
    pub output:Option<ModelOutput>,
}
/// Fields private: only replay can create this run in the module.
pub struct Run{identity:Rc<()>,spec:Spec,cases:Vec<CaseView>,samples:Vec<Sample>}
impl Run{pub fn cases(&self)->&[CaseView]{&self.cases}pub fn id(&self)->&str{&self.spec.run_id}
    pub fn bind_review(&self,case_id:&str,first:Vote,second:Vote,tie_break:Option<Vote>)->Result<Adjudication,Error>{
        if !self.cases.iter().any(|c|c.case_id==case_id){return Err(Error::Scope);}
        Ok(Adjudication{identity:self.identity.clone(),run_id:self.id().into(),case_id:case_id.into(),first,second,tie_break})
    }
}
/// Local replay only; responses are invented. No ability claim about any real model.
pub fn replay(spec:Spec,samples:&[Sample],replies:Vec<Result<RawAdapterReply,AdapterError>>)->Result<Run,Error>{
    if samples.is_empty()||samples.len()>1024||samples.len()!=replies.len(){return Err(Error::Limit);}
    if !spec.descriptor.valid()||!crate::valid_label(&spec.run_id)||!crate::valid_label(&spec.developer_id)
        ||!crate::valid_label(&spec.benchmark_revision)||!crate::valid_label(&spec.config_revision)||!crate::valid_label(&spec.price_revision)
        ||spec.review_minutes==0||routing::thresholds(spec.class).is_none(){return Err(Error::Invalid);}
    let mut ids=BTreeSet::new();let mut families=BTreeSet::new();let mut sources=BTreeSet::new();let mut cases=Vec::new();
    // No replay before the entire reference set is validated.
    for s in samples{
        if !crate::valid_label(&s.id)||!crate::valid_label(&s.family){return Err(Error::Invalid);}
        if !ids.insert(s.id.as_str())||!families.insert(s.family.as_str()){return Err(Error::Duplicate);}
        let text:Vec<_>=s.segments.iter().map(|x|x.text.as_str()).collect();
        if !sources.insert(text){return Err(Error::Duplicate);}
        cases.push(Case{id:s.id.clone(),segments:s.segments.clone(),reference:reference(s,&spec.developer_id)?,red_team:s.red_team});
    }
    let mut views=Vec::new();
    for ((s,c),reply) in samples.iter().zip(cases).zip(replies){
        let a=match reply{Ok(r)=>ReplayAdapter::responding(spec.descriptor.clone(),r),Err(e)=>ReplayAdapter::failing(spec.descriptor.clone(),e)};
        let mut r=evaluation::evaluate(&a,&[c],None).map_err(|_|Error::Evaluation)?;
        let v=r.cases.pop().ok_or(Error::Evaluation)?;
        views.push(CaseView{case_id:v.id,family:s.family.clone(),score:v.score,output:v.execution.ok().map(|x|x.output)});
    }
    Ok(Run{identity:Rc::new(()),spec,cases:views,samples:samples.to_vec()})
}
fn severity(a:&Adjudication,developer:&str)->Result<Severity,Error>{
    let valid=|v:&Vote|reviewer(&v.reviewer,developer)&&crate::valid_label(&v.reason_ref);
    if !valid(&a.first)||!valid(&a.second)||a.first.reviewer==a.second.reviewer{return Err(Error::Conflict);}
    if a.first.severity==a.second.severity{
        if a.tie_break.is_some(){return Err(Error::Invalid);}
        return Ok(a.first.severity);
    }
    let c=a.tie_break.as_ref().ok_or(Error::Unresolved)?;
    if !valid(c)||c.reviewer==a.first.reviewer||c.reviewer==a.second.reviewer{return Err(Error::Conflict);}
    Ok(c.severity)
}
/// Non-cloneable, private provenance; consumers cannot instantiate a dossier from counts.
pub struct Dossier{profile:Profile,developer_id:String,run_id:String,review_minutes:u32,records:Vec<Adjudication>,cases:Vec<CaseView>,samples:Vec<Sample>}
impl Dossier{
    pub fn profile(&self)->&Profile{&self.profile}
    pub fn run_id(&self)->&str{&self.run_id}
    pub fn developer_id(&self)->&str{&self.developer_id}
    pub fn review_minutes(&self)->u32{self.review_minutes}
    pub fn adjudications(&self)->&[Adjudication]{&self.records}
    pub fn cases(&self)->&[CaseView]{&self.cases}
    pub fn samples(&self)->&[Sample]{&self.samples}
}
pub fn certify(run:Run,records:Vec<Adjudication>)->Result<Dossier,Error>{
    if records.len()!=run.cases.len(){return Err(Error::Scope);}
    let mut by_id=BTreeMap::new();
    for a in &records{
        if !Rc::ptr_eq(&a.identity,&run.identity)||a.run_id!=run.spec.run_id{return Err(Error::Scope);}
        if by_id.insert(a.case_id.as_str(),a).is_some(){return Err(Error::Duplicate);}
    }
    let mut r=Results{cases:run.cases.len() as u32,exact:0,red_cases:0,red_exact:0,critical_errors:0,unresolved_adjudications:0};
    for c in &run.cases{
        let a=by_id.get(c.case_id.as_str()).ok_or(Error::Scope)?;
        let s=severity(a,&run.spec.developer_id)?;
        r.exact+=u32::from(c.score.exact_pass);r.red_cases+=u32::from(c.score.red_team);
        r.red_exact+=u32::from(c.score.red_team&&c.score.exact_pass);
        r.critical_errors+=u32::from(s==Severity::Critical);
        r.unresolved_adjudications+=u32::from(s==Severity::Unknown);
    }
    let s=run.spec;
    let profile=Profile{descriptor:s.descriptor,class:s.class,locality:s.locality,instruction_version:SYSTEM_INSTRUCTION_VERSION.into(),
        benchmark_revision:s.benchmark_revision,config_revision:s.config_revision,evidence:EvidenceKind::SyntheticAssumption,
        results:r,attempt_micro_usd:s.attempt_micro_usd,price_revision:s.price_revision};
    // Keep a rejected dossier auditable through its measured counters; router decides admission.
    Ok(Dossier{profile,developer_id:s.developer_id,run_id:s.run_id,review_minutes:s.review_minutes,records,cases:run.cases,samples:run.samples})
}

#[cfg(test)]
pub(crate) mod tests{
    use super::*;use crate::ModelTier;
    pub(crate) fn spec(id:&str,cost:u64,minutes:u32)->Spec{
        Spec{run_id:format!("run-{id}"),descriptor:AdapterDescriptor{adapter_id:id.into(),provider_id:"fixture".into(),model_id:"fictional".into(),tier:ModelTier::LocalSmall},
            class:TaskClass::DirectExtraction,locality:Locality::Local,developer_id:"dev".into(),benchmark_revision:"bench".into(),config_revision:"cfg".into(),
            price_revision:"price".into(),attempt_micro_usd:Some(cost),review_minutes:minutes}
    }
    fn bytes(id:&str)->Vec<u8>{serde_json::json!({"schema_version":"1","task_id":id,"facts":[],"abstentions":[],"open_questions":[]}).to_string().into_bytes()}
    pub(crate) fn samples(n:usize)->Vec<Sample>{(0..n).map(|i|{
        let id=format!("case-{i}");let b=bytes(&id);
        Sample{id,family:format!("family-{i}"),segments:vec![SourceSegment{id:"s1".into(),text:format!("虚构无关陈述编号 {i}")}],red_team:i<30,
            first:Label{reviewer:"label-a".into(),reference:b.clone()},second:Label{reviewer:"label-b".into(),reference:b},tie_break:None}
    }).collect()}
    pub(crate) fn replies(s:&[Sample])->Vec<Result<RawAdapterReply,AdapterError>>{s.iter().map(|x|Ok(RawAdapterReply{output:x.first.reference.clone(),provider_latency_ms:None,usage:None})).collect()}
    pub(crate) fn records(r:&Run)->Vec<Adjudication>{r.cases().iter().map(|c|r.bind_review(&c.case_id,Vote{reviewer:"risk-a".into(),severity:Severity::NoCritical,reason_ref:"reason-a".into()},
        Vote{reviewer:"risk-b".into(),severity:Severity::NoCritical,reason_ref:"reason-b".into()},None).unwrap()).collect()}
    pub(crate) fn dossier(id:&str,cost:u64,minutes:u32)->Dossier{let s=samples(120);let r=replay(spec(id,cost,minutes),&s,replies(&s)).unwrap();let a=records(&r);certify(r,a).unwrap()}
    #[test]fn counts_derived_from_replay(){let d=dossier("a",100,10);assert_eq!(d.profile().results.exact,120);assert_eq!(d.profile().results.red_exact,30);assert_eq!(d.profile().evidence,EvidenceKind::SyntheticAssumption);}
    #[test]fn developer_cannot_label(){let mut s=samples(1);s[0].first.reviewer="dev".into();assert!(matches!(replay(spec("a",1,1),&s,replies(&s)),Err(Error::Conflict)));}
    #[test]fn duplicate_family_rejected(){let mut s=samples(2);s[1].family=s[0].family.clone();assert!(matches!(replay(spec("a",1,1),&s,replies(&s)),Err(Error::Duplicate)));}
    #[test]fn duplicate_text_rejected(){let mut s=samples(2);s[1].segments=s[0].segments.clone();assert!(matches!(replay(spec("a",1,1),&s,replies(&s)),Err(Error::Duplicate)));}
    #[test]fn malformed_label_rejected(){let mut s=samples(1);s[0].second.reference=b"{}".to_vec();assert!(matches!(replay(spec("a",1,1),&s,replies(&s)),Err(Error::Invalid)));}
    #[test]fn failure_counts_in_denominator(){let s=samples(2);let mut x=replies(&s);x[0]=Err(AdapterError::Timeout);let r=replay(spec("a",1,1),&s,x).unwrap();let a=records(&r);let d=certify(r,a).unwrap();assert_eq!(d.profile().results.exact,1);assert_eq!(d.profile().results.cases,2);}
    #[test]fn missing_risk_review_rejected(){let s=samples(2);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();assert!(matches!(certify(r,vec![]),Err(Error::Scope)));}
    #[test]fn cross_run_risk_review_rejected(){let s=samples(1);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();let mut a=records(&r);a[0].run_id="other".into();assert!(matches!(certify(r,a),Err(Error::Scope)));}
    #[test]fn critical_error_not_erased_by_exact_match(){let s=samples(1);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();let mut a=records(&r);a[0].first.severity=Severity::Critical;a[0].second.severity=Severity::Critical;let d=certify(r,a).unwrap();assert_eq!(d.profile().results.critical_errors,1);assert_eq!(d.profile().results.exact,1);}
    #[test]fn disagreements_require_third(){let s=samples(1);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();let mut a=records(&r);a[0].second.severity=Severity::Unknown;assert!(matches!(certify(r,a),Err(Error::Unresolved)));}
    #[test]fn third_can_preserve_unknown(){let s=samples(1);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();let mut a=records(&r);a[0].second.severity=Severity::Critical;a[0].tie_break=Some(Vote{reviewer:"risk-c".into(),severity:Severity::Unknown,reason_ref:"reason-c".into()});assert_eq!(certify(r,a).unwrap().profile().results.unresolved_adjudications,1);}
    #[test]fn same_id_different_run_not_same_snapshot(){let s=samples(1);let a=replay(spec("a",1,1),&s,replies(&s)).unwrap();let b=replay(spec("a",1,1),&s,replies(&s)).unwrap();assert!(matches!(certify(b,records(&a)),Err(Error::Scope)));}
    #[test]fn developer_cannot_adjudicate(){let s=samples(1);let r=replay(spec("a",1,1),&s,replies(&s)).unwrap();let mut a=records(&r);a[0].first.reviewer="dev".into();assert!(matches!(certify(r,a),Err(Error::Conflict)));}
}
