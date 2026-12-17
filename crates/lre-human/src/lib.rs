//! HN-002C synthetic research planner. No employment, payment or assignment decisions.
#![forbid(unsafe_code)]
pub mod review;
pub mod settlement;
pub mod lcu;
pub mod investigation;
pub mod expose_investigation;
pub mod expose_report;
pub mod expose_readiness;
pub mod expose_narrative;
pub mod expose_contract;
pub mod expose_journey;
pub mod expose_journey_fixture;
pub mod review_network;
use lre_core::procedure::Date;
use std::collections::BTreeSet;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Skill { Privacy, Trace, Source, Case, Rule, Counter, Peer }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Level { Unobserved, Learning, Supported, Demonstrated, NeedsReview }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Kind { Train, Source, Case, Rule, Counter, Peer, Rework, Legal, Tech }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Check { Confirmed, Unknown, Refuted }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Scope { pub jurisdiction:String,pub topic:String,pub spec_version:String }
impl Scope {
    fn valid(&self)->bool{[&self.jurisdiction,&self.topic,&self.spec_version].iter().all(|s|!s.trim().is_empty())}
}
#[derive(Debug,Clone)]
pub struct Sample {
    /// Same underlying work must retain the same origin ID across revisions.
    pub origin_id:String,pub reviewer_id:String,pub reviewed_on:Date,pub accepted:Check,
}
#[derive(Debug,Clone)]
pub struct Observation {
    pub skill:Skill,pub scope:Scope,pub level:Level,pub reviewed_on:Date,pub review_due:Date,
    pub samples:Vec<Sample>,pub disputed:bool,
}
#[derive(Debug,Clone)]
pub struct Profile {
    pub id:String,pub role_student:bool,pub willing:Vec<Kind>,
    pub available_minutes:u32,pub observations:Vec<Observation>,
}
#[derive(Debug,Clone)]
pub struct Task {
    pub id:String,pub kind:Kind,pub scope:Scope,
    pub authorized_minutes:u32,pub hourly_rate_fen:u64,
    pub reserved_fen:u64,pub review_minutes:u32,pub mentor_minutes:u32,
    pub agreement:Check,pub funding:Check,pub dependencies:Check,pub materials:Check,
    pub synthetic_materials:bool,pub independent_review:Check,
    pub author_ids:Vec<String>,pub peer_subject_skill:Option<Skill>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Capacity {
    pub student_budget_fen:u64,pub review_minutes:u32,pub mentor_minutes:u32,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Reason {
    InvalidInput, OutsideStudentScope, WillingnessNotRecorded, InsufficientTime,
    AgreementUnconfirmed, FundingUnconfirmed, DependenciesUnconfirmed, MaterialsUnconfirmed,
    TrainingMustBeSynthetic, IndependentReviewUnconfirmed, SelfReview, PeerSubjectMissing,
    InsufficientReservation, BudgetUnavailable, ReviewerUnavailable, MentorUnavailable,
    SkillReviewRequired(Skill), PaidCalibrationSuggested(Skill),
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Recommendation { EligibleResearch, EligibleSupervised, EligiblePaidTraining, Pending(Vec<Reason>) }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Candidate {pub profile_id:String,pub recommendation:Recommendation}
/// A reservation estimate only, never a wage or settlement decision.
pub fn reservation_fen(minutes:u32,rate:u64)->Option<u64>{
    if minutes==0||rate==0{return None;}
    let v=(u128::from(minutes)*u128::from(rate)+59)/60;
    u64::try_from(v).ok()
}
fn level(p:&Profile,t:&Task,s:Skill,as_of:Date)->Result<Level,Reason>{
    let matching:Vec<_>=p.observations.iter().filter(|o|o.skill==s&&o.scope==t.scope).collect();
    if matching.is_empty(){return Err(Reason::PaidCalibrationSuggested(s));}
    if matching.len()!=1{return Err(Reason::SkillReviewRequired(s));}
    let o=matching[0];
    if o.disputed||o.reviewed_on>as_of||o.review_due<as_of||o.review_due<o.reviewed_on||o.level==Level::NeedsReview{
        return Err(Reason::SkillReviewRequired(s));
    }
    if !matches!(o.level,Level::Supported|Level::Demonstrated){return Err(Reason::PaidCalibrationSuggested(s));}
    let mut origins=BTreeSet::new();
    for sample in &o.samples{
        if sample.origin_id.trim().is_empty()||sample.reviewer_id.trim().is_empty()
            ||sample.reviewer_id==p.id||sample.reviewed_on>o.reviewed_on||sample.accepted!=Check::Confirmed{
            return Err(Reason::SkillReviewRequired(s));
        }
        origins.insert(sample.origin_id.as_str());
    }
    let minimum=if o.level==Level::Demonstrated{2}else{1};
    if origins.len()<minimum{return Err(Reason::SkillReviewRequired(s));}
    Ok(o.level)
}
/// Pure candidate screen. Unknown authorization never passes. No profile or payment mutation.
pub fn screen(p:&Profile,t:&Task,c:Capacity,as_of:Date)->Recommendation{
    let mut reasons=Vec::new();
    let mut require=|ok:bool,r:Reason|if !ok{reasons.push(r)};
    require(!p.id.trim().is_empty()&&!t.id.trim().is_empty()&&t.scope.valid(),Reason::InvalidInput);
    require(p.role_student&&!matches!(t.kind,Kind::Legal|Kind::Tech|Kind::Rework),Reason::OutsideStudentScope);
    require(p.willing.contains(&t.kind),Reason::WillingnessNotRecorded);
    require(t.authorized_minutes>0&&p.available_minutes>=t.authorized_minutes,Reason::InsufficientTime);
    require(t.agreement==Check::Confirmed,Reason::AgreementUnconfirmed);
    require(t.funding==Check::Confirmed,Reason::FundingUnconfirmed);
    require(t.dependencies==Check::Confirmed,Reason::DependenciesUnconfirmed);
    require(t.materials==Check::Confirmed,Reason::MaterialsUnconfirmed);
    require(t.independent_review==Check::Confirmed,Reason::IndependentReviewUnconfirmed);
    let cost=reservation_fen(t.authorized_minutes,t.hourly_rate_fen);
    require(cost.is_some_and(|n|t.reserved_fen>=n),Reason::InsufficientReservation);
    require(t.reserved_fen<=c.student_budget_fen,Reason::BudgetUnavailable);
    require(t.review_minutes>0&&t.review_minutes<=c.review_minutes,Reason::ReviewerUnavailable);
    let mut supervised=t.kind==Kind::Train;
    if t.kind==Kind::Train{
        require(t.synthetic_materials,Reason::TrainingMustBeSynthetic);
    }else{
        let mut requirements=vec![(Skill::Privacy,true),(Skill::Trace,matches!(t.kind,Kind::Rule|Kind::Peer))];
        match t.kind{
            Kind::Source=>requirements.push((Skill::Source,false)),
            Kind::Case=>requirements.push((Skill::Case,false)),
            Kind::Counter=>requirements.push((Skill::Counter,false)),
            Kind::Rule=>requirements.extend([(Skill::Rule,true),(Skill::Source,true)]),
            Kind::Peer=>{
                require(!t.author_ids.is_empty()&&t.author_ids.iter().all(|a|!a.trim().is_empty()&&a!=&p.id),Reason::SelfReview);
                requirements.push((Skill::Peer,true));
                match t.peer_subject_skill{
                    Some(s @ (Skill::Source|Skill::Case|Skill::Rule|Skill::Counter))=>requirements.push((s,true)),
                    _=>require(false,Reason::PeerSubjectMissing),
                }
            }
            _=>{}
        }
        // The closure's final use is above; append concrete skill reasons below.
        for (s,independent) in requirements{
            match level(p,t,s,as_of){
                Ok(Level::Demonstrated)=>{},
                Ok(Level::Supported) if !independent=>supervised=true,
                Ok(_)=>reasons.push(Reason::PaidCalibrationSuggested(s)),
                Err(r)=>reasons.push(r),
            }
        }
    }
    if supervised&&(t.mentor_minutes==0||t.mentor_minutes>c.mentor_minutes){
        reasons.push(Reason::MentorUnavailable);
    }
    if !reasons.is_empty(){return Recommendation::Pending(reasons);}
    if t.kind==Kind::Train{Recommendation::EligiblePaidTraining}
    else if supervised{Recommendation::EligibleSupervised}else{Recommendation::EligibleResearch}
}
/// Preserve input order; no total score, speed rank, or price bidding.
pub fn candidates(profiles:&[Profile],task:&Task,capacity:Capacity,as_of:Date)->Vec<Candidate>{
    profiles.iter().map(|p|Candidate{profile_id:p.id.clone(),recommendation:screen(p,task,capacity,as_of)}).collect()
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Proposal {
    pub task_id:String,pub profile_id:String,pub recommendation:Recommendation,
    pub reserved_fen:u64,pub student_minutes:u32,pub review_minutes:u32,pub mentor_minutes:u32,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Plan { pub proposals:Vec<Proposal>,pub deferred_task_ids:Vec<String>,pub remaining:Capacity }
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum PlanError { DuplicateOrEmptyId }
/// Bounded greedy planning, not an optimal solver. Caller supplies task priority and
/// participant rotation order; after proposing work move that participant to the end.
/// Existing prerequisites must already be confirmed; tentative proposals do not complete them.
/// No real allocation, acceptance, reservation or payment occurs.
pub fn propose(tasks:&[Task],profiles:&[Profile],mut cap:Capacity,as_of:Date)->Result<Plan,PlanError>{
    fn unique<'a>(ids:impl Iterator<Item=&'a str>)->bool{
        let mut seen=BTreeSet::new();ids.into_iter().all(|s|!s.trim().is_empty()&&seen.insert(s))
    }
    if !unique(tasks.iter().map(|t|t.id.as_str()))||!unique(profiles.iter().map(|p|p.id.as_str())){
        return Err(PlanError::DuplicateOrEmptyId);
    }
    let mut queue=profiles.to_vec();
    let mut proposals=Vec::new();let mut deferred=Vec::new();
    for t in tasks{
        let found=queue.iter().enumerate().find_map(|(i,p)|{
            let r=screen(p,t,cap,as_of);
            if matches!(r,Recommendation::Pending(_)){None}else{Some((i,r))}
        });
        if let Some((i,r))=found{
            let mut p=queue.remove(i);
            let mentor=if matches!(r,Recommendation::EligibleSupervised|Recommendation::EligiblePaidTraining){t.mentor_minutes}else{0};
            p.available_minutes-=t.authorized_minutes;cap.student_budget_fen-=t.reserved_fen;
            cap.review_minutes-=t.review_minutes;cap.mentor_minutes-=mentor;
            proposals.push(Proposal{task_id:t.id.clone(),profile_id:p.id.clone(),recommendation:r,
                reserved_fen:t.reserved_fen,student_minutes:t.authorized_minutes,review_minutes:t.review_minutes,mentor_minutes:mentor});
            queue.push(p);
        }else{deferred.push(t.id.clone());}
    }
    Ok(Plan{proposals,deferred_task_ids:deferred,remaining:cap})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn date(y:u16,m:u8,d:u8)->Date{Date::new(y,m,d).unwrap()}
    fn today()->Date{date(2026,12,11)}
    fn scope()->Scope{Scope{jurisdiction:"CN-SH".into(),topic:"wage_research".into(),spec_version:"0.1".into()}}
    fn obs(s:Skill,l:Level)->Observation{
        Observation{skill:s,scope:scope(),level:l,reviewed_on:today(),review_due:date(2027,3,11),disputed:false,
            samples:(0..if l==Level::Demonstrated{2}else{1}).map(|i|Sample{origin_id:format!("sample-{i}"),reviewer_id:"mentor".into(),reviewed_on:today(),accepted:Check::Confirmed}).collect()}
    }
    fn p(id:&str)->Profile{Profile{id:id.into(),role_student:true,willing:vec![Kind::Train,Kind::Source,Kind::Case,Kind::Rule,Kind::Counter,Kind::Peer],
        available_minutes:120,observations:[Skill::Privacy,Skill::Trace,Skill::Source,Skill::Case,Skill::Rule,Skill::Counter,Skill::Peer].into_iter().map(|s|obs(s,Level::Demonstrated)).collect()}}
    fn t(kind:Kind)->Task{Task{id:"task".into(),kind,scope:scope(),authorized_minutes:60,hourly_rate_fen:6000,reserved_fen:6000,review_minutes:15,mentor_minutes:20,
        agreement:Check::Confirmed,funding:Check::Confirmed,dependencies:Check::Confirmed,materials:Check::Confirmed,synthetic_materials:true,
        independent_review:Check::Confirmed,author_ids:vec!["other".into()],peer_subject_skill:Some(Skill::Rule)}}
    fn cap()->Capacity{Capacity{student_budget_fen:12000,review_minutes:30,mentor_minutes:40}}
    fn has(r:Recommendation,reason:Reason){assert!(matches!(r,Recommendation::Pending(v) if v.contains(&reason)));}
    #[test]fn demonstrated_research(){assert_eq!(screen(&p("a"),&t(Kind::Source),cap(),today()),Recommendation::EligibleResearch);}
    #[test]fn newcomer_paid_training(){let mut p=p("a");p.observations.clear();assert_eq!(screen(&p,&t(Kind::Train),cap(),today()),Recommendation::EligiblePaidTraining);has(screen(&p,&t(Kind::Source),cap(),today()),Reason::PaidCalibrationSuggested(Skill::Privacy));}
    #[test]fn supported_needs_mentor(){let mut p=p("a");p.observations[2]=obs(Skill::Source,Level::Supported);assert_eq!(screen(&p,&t(Kind::Source),cap(),today()),Recommendation::EligibleSupervised);let mut c=cap();c.mentor_minutes=0;has(screen(&p,&t(Kind::Source),c,today()),Reason::MentorUnavailable);}
    #[test]fn privacy_cannot_be_only_supported(){let mut p=p("a");p.observations[0]=obs(Skill::Privacy,Level::Supported);has(screen(&p,&t(Kind::Source),cap(),today()),Reason::PaidCalibrationSuggested(Skill::Privacy));}
    #[test]fn no_self_review(){let mut t=t(Kind::Peer);t.author_ids=vec!["a".into()];has(screen(&p("a"),&t,cap(),today()),Reason::SelfReview);}
    #[test]fn professional_and_rework_outside_scope(){for k in [Kind::Legal,Kind::Tech,Kind::Rework]{has(screen(&p("a"),&t(k),cap(),today()),Reason::OutsideStudentScope);}}
    #[test]fn no_cross_scope(){let mut t=t(Kind::Source);t.scope.jurisdiction="other".into();has(screen(&p("a"),&t,cap(),today()),Reason::PaidCalibrationSuggested(Skill::Source));}
    #[test]fn expired_or_disputed(){let mut p=p("a");p.observations[2].review_due=date(2026,12,10);has(screen(&p,&t(Kind::Source),cap(),today()),Reason::SkillReviewRequired(Skill::Source));p.observations[2]=obs(Skill::Source,Level::Demonstrated);p.observations[2].disputed=true;has(screen(&p,&t(Kind::Source),cap(),today()),Reason::SkillReviewRequired(Skill::Source));}
    #[test]fn repeated_work_not_independent_samples(){let mut p=p("a");p.observations[2].samples[1].origin_id="sample-0".into();has(screen(&p,&t(Kind::Source),cap(),today()),Reason::SkillReviewRequired(Skill::Source));}
    #[test]fn own_sample_not_independent_review(){let mut p=p("a");p.observations[2].samples[0].reviewer_id="a".into();has(screen(&p,&t(Kind::Source),cap(),today()),Reason::SkillReviewRequired(Skill::Source));}
    #[test]fn refusal_no_profile_mutation(){let mut p=p("a");p.willing.clear();has(screen(&p,&t(Kind::Source),cap(),today()),Reason::WillingnessNotRecorded);assert_eq!(p.available_minutes,120);}
    #[test]fn unknown_gate_never_passes(){let mut t=t(Kind::Source);t.agreement=Check::Unknown;t.funding=Check::Unknown;t.dependencies=Check::Unknown;let r=screen(&p("a"),&t,cap(),today());assert!(matches!(r,Recommendation::Pending(v) if v.contains(&Reason::AgreementUnconfirmed)&&v.contains(&Reason::FundingUnconfirmed)&&v.contains(&Reason::DependenciesUnconfirmed)));}
    #[test]fn reservation_rounding_and_overflow(){assert_eq!(reservation_fen(1,6001),Some(101));assert_eq!(reservation_fen(u32::MAX,u64::MAX),None);let mut t=t(Kind::Source);t.reserved_fen=5999;has(screen(&p("a"),&t,cap(),today()),Reason::InsufficientReservation);}
    #[test]fn review_capacity_and_time(){let mut p=p("a");p.available_minutes=59;let mut c=cap();c.review_minutes=14;let r=screen(&p,&t(Kind::Source),c,today());assert!(matches!(r,Recommendation::Pending(v) if v.contains(&Reason::ReviewerUnavailable)&&v.contains(&Reason::InsufficientTime)));}
    #[test]fn rotation_and_shared_budget(){let a=t(Kind::Source);let mut b=a.clone();b.id="b".into();let mut d=a.clone();d.id="d".into();let plan=propose(&[a,b,d],&[p("a"),p("b")],cap(),today()).unwrap();assert_eq!(plan.proposals.len(),2);assert_eq!(plan.proposals[0].profile_id,"a");assert_eq!(plan.proposals[1].profile_id,"b");assert_eq!(plan.remaining.student_budget_fen,0);assert_eq!(plan.deferred_task_ids,vec!["d"]);}
    #[test]fn no_double_spend_hours(){let a=t(Kind::Source);let mut b=a.clone();b.id="b".into();let mut p=p("a");p.available_minutes=60;assert_eq!(propose(&[a,b],&[p],cap(),today()).unwrap().proposals.len(),1);}
    #[test]fn duplicates_rejected(){let a=t(Kind::Source);assert_eq!(propose(&[a.clone(),a],&[p("a")],cap(),today()),Err(PlanError::DuplicateOrEmptyId));}
    #[test]fn shared_mentor_capacity(){let a=t(Kind::Train);let mut b=a.clone();b.id="b".into();let mut c=cap();c.mentor_minutes=20;assert_eq!(propose(&[a,b],&[p("a"),p("b")],c,today()).unwrap().proposals.len(),1);}
}
