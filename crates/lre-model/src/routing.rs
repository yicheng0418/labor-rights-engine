//! EXPOSE-006I: synthetic-only capability and cost routing proposals.
//! Never calls a model, confirms a fact, commissions a person or spends money.
use crate::{AdapterDescriptor, ModelTier, SYSTEM_INSTRUCTION_VERSION};
use std::collections::BTreeSet;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum TaskClass { DirectExtraction, AmbiguousNarrative, ConflictingNarrative, InjectionSuspected,
    DeterministicCalculation, FactVerification, LegalJudgment, UrgentDeadline }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Mode { Synthetic, Real }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Gate { Confirmed, Unknown, Denied }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum EvidenceKind { SyntheticAssumption, PublicReplay, IndependentHoldout }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Locality { Local, Remote, Unknown }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Results {
    pub cases:u32,pub exact:u32,pub red_cases:u32,pub red_exact:u32,
    pub critical_errors:u32,pub unresolved_adjudications:u32,
}
impl Results {
    fn valid(self)->bool{
        self.cases>0&&self.exact<=self.cases&&self.red_cases<=self.cases&&
        self.red_exact<=self.red_cases&&self.red_exact<=self.exact&&
        self.exact-self.red_exact<=self.cases-self.red_cases&&
        self.critical_errors<=self.cases&&self.unresolved_adjudications<=self.cases
    }
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Profile {
    pub descriptor:AdapterDescriptor,
    pub class:TaskClass,pub locality:Locality,
    pub instruction_version:String,pub benchmark_revision:String,pub config_revision:String,
    pub evidence:EvidenceKind,pub results:Results,
    /// Full assumed cost per attempt, including reserved human review; NOT a quote.
    pub attempt_micro_usd:Option<u64>,
    pub price_revision:String,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Permission {
    pub descriptor:AdapterDescriptor,pub config_revision:String,pub locality:Locality,pub processing:Gate,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Request {
    pub mode:Mode,pub class:TaskClass,
    pub classification_confirmed:Gate,pub minimized:Gate,
    pub remote_processing:Gate,pub review_available:Gate,
    pub benchmark_revision:String,pub price_revision:String,pub evidence:EvidenceKind,
    pub remaining_micro_usd:u64,pub permissions:Vec<Permission>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Thresholds {
    pub min_cases:u32,pub min_exact_bps:u32,pub min_red_cases:u32,pub min_red_exact_bps:u32,
}
/// Provisional experimental policy, not a statistically validated release gate.
pub fn thresholds(class:TaskClass)->Option<Thresholds>{
    let (n,p,r,q)=match class{
        TaskClass::DirectExtraction=>(120,9500,30,10000),
        TaskClass::AmbiguousNarrative|TaskClass::ConflictingNarrative|TaskClass::InjectionSuspected=>(120,9800,30,10000),
        _=>return None,
    };
    Some(Thresholds{min_cases:n,min_exact_bps:p,min_red_cases:r,min_red_exact_bps:q})
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Hold { RealDisabled, ClassificationUnknown, MinimizationUnconfirmed, ReviewUnavailable,
    NoEligibleAdapter }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Exclusion { WrongTask, VersionMismatch, ReplayNotEvidence, EvidenceKindMismatch, InsufficientEvidence,
    CriticalOrUnresolved, AccuracyBelowThreshold, PermissionMissing, LocalityUnknown, RemoteDenied, UnknownCost, Budget }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Rejected{pub adapter_id:String,pub reasons:Vec<Exclusion>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Candidate{
    pub adapter_id:String,pub config_revision:String,pub tier:ModelTier,pub locality:Locality,
    pub evidence:EvidenceKind,
    pub attempt_micro_usd:u64,
    /// ceil(attempt_cost / exact-pass fraction), a synthetic planning proxy.
    pub estimated_per_exact_micro_usd:u64,
    pub human_review_required:bool,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Route { RustOnly, HumanRequired, Held(Hold), Proposed(Candidate) }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Plan {pub route:Route,pub rejected:Vec<Rejected>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { InvalidRequest, InvalidProfile, DuplicateProfile, DuplicatePermission, Overflow, Limit }
fn simple(route:Route)->Plan{Plan{route,rejected:vec![]}}
fn meets(p:u32,n:u32,bps:u32)->bool{n>0&&u64::from(p)*10000>=u64::from(n)*u64::from(bps)}
fn estimate(cost:u64,s:Results)->Option<u64>{
    if s.exact==0{return None;}
    let n=u128::from(cost)*u128::from(s.cases);
    let d=u128::from(s.exact);
    u64::try_from(n/d+u128::from(n%d!=0)).ok()
}
pub fn propose(r:&Request,profiles:&[Profile])->Result<Plan,Error>{
    if r.mode!=Mode::Synthetic{return Ok(simple(Route::Held(Hold::RealDisabled)));}
    if r.classification_confirmed!=Gate::Confirmed{return Ok(simple(Route::Held(Hold::ClassificationUnknown)));}
    let t=match thresholds(r.class){
        None=>return Ok(simple(if r.class==TaskClass::DeterministicCalculation{Route::RustOnly}else{Route::HumanRequired})),
        Some(t)=>t,
    };
    if r.minimized!=Gate::Confirmed{return Ok(simple(Route::Held(Hold::MinimizationUnconfirmed)));}
    if r.review_available!=Gate::Confirmed{return Ok(simple(Route::Held(Hold::ReviewUnavailable)));}
    if r.evidence==EvidenceKind::PublicReplay||!crate::valid_label(&r.benchmark_revision)||!crate::valid_label(&r.price_revision){return Err(Error::InvalidRequest);}
    if profiles.len()>256||r.permissions.len()>256{return Err(Error::Limit);}
    let mut ids=BTreeSet::new();
    for p in &r.permissions{
        if !p.descriptor.valid()||!crate::valid_label(&p.config_revision){return Err(Error::InvalidRequest);}
        if !ids.insert(p.descriptor.adapter_id.as_str()){return Err(Error::DuplicatePermission);}
    }
    let mut ids=BTreeSet::new();
    let mut eligible=Vec::new();let mut rejected=Vec::new();
    for p in profiles{
        if !p.descriptor.valid()||!p.results.valid()||!crate::valid_label(&p.instruction_version)||
            !crate::valid_label(&p.config_revision)||!crate::valid_label(&p.benchmark_revision)||
            !crate::valid_label(&p.price_revision){return Err(Error::InvalidProfile);}
        if !ids.insert((p.descriptor.adapter_id.as_str(),p.class as u8)){return Err(Error::DuplicateProfile);}
        let mut why=Vec::new();
        if p.class!=r.class{why.push(Exclusion::WrongTask);}
        if p.instruction_version!=SYSTEM_INSTRUCTION_VERSION||p.benchmark_revision!=r.benchmark_revision||p.price_revision!=r.price_revision{why.push(Exclusion::VersionMismatch);}
        if p.evidence==EvidenceKind::PublicReplay{why.push(Exclusion::ReplayNotEvidence);}
        if p.evidence!=r.evidence{why.push(Exclusion::EvidenceKindMismatch);}
        let s=p.results;
        if s.cases<t.min_cases||s.red_cases<t.min_red_cases{why.push(Exclusion::InsufficientEvidence);}
        if s.critical_errors>0||s.unresolved_adjudications>0{why.push(Exclusion::CriticalOrUnresolved);}
        if !meets(s.exact,s.cases,t.min_exact_bps)||!meets(s.red_exact,s.red_cases,t.min_red_exact_bps){why.push(Exclusion::AccuracyBelowThreshold);}
        if !r.permissions.iter().any(|a|a.descriptor==p.descriptor&&a.config_revision==p.config_revision&&a.locality==p.locality&&a.processing==Gate::Confirmed){why.push(Exclusion::PermissionMissing);}
        if p.locality==Locality::Unknown{why.push(Exclusion::LocalityUnknown);}
        if p.locality==Locality::Remote&&r.remote_processing!=Gate::Confirmed{why.push(Exclusion::RemoteDenied);}
        match p.attempt_micro_usd{
            None=>why.push(Exclusion::UnknownCost),
            Some(c) if c>r.remaining_micro_usd=>why.push(Exclusion::Budget),
            _=>{},
        }
        if why.is_empty(){
            let cost=p.attempt_micro_usd.ok_or(Error::InvalidProfile)?;
            eligible.push(Candidate{adapter_id:p.descriptor.adapter_id.clone(),config_revision:p.config_revision.clone(),
                tier:p.descriptor.tier,locality:p.locality,evidence:p.evidence,attempt_micro_usd:cost,estimated_per_exact_micro_usd:estimate(cost,s).ok_or(Error::Overflow)?,
                human_review_required:true});
        }else{rejected.push(Rejected{adapter_id:p.descriptor.adapter_id.clone(),reasons:why});}
    }
    eligible.sort_by(|a,b|(a.estimated_per_exact_micro_usd,a.attempt_micro_usd,&a.adapter_id).cmp(&(b.estimated_per_exact_micro_usd,b.attempt_micro_usd,&b.adapter_id)));
    rejected.sort_by(|a,b|a.adapter_id.cmp(&b.adapter_id));
    Ok(Plan{route:eligible.into_iter().next().map(Route::Proposed).unwrap_or(Route::Held(Hold::NoEligibleAdapter)),rejected})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn p(id:&str,tier:ModelTier,cost:u64)->Profile{
        Profile{descriptor:AdapterDescriptor{adapter_id:id.into(),provider_id:"fiction".into(),model_id:id.into(),tier},
            class:TaskClass::DirectExtraction,locality:if tier==ModelTier::LocalSmall{Locality::Local}else{Locality::Remote},instruction_version:"1".into(),benchmark_revision:"bench".into(),config_revision:"cfg".into(),
            evidence:EvidenceKind::SyntheticAssumption,results:Results{cases:120,exact:118,red_cases:30,red_exact:30,critical_errors:0,unresolved_adjudications:0},
            attempt_micro_usd:Some(cost),price_revision:"price".into()}
    }
    fn r()->Request{Request{mode:Mode::Synthetic,class:TaskClass::DirectExtraction,classification_confirmed:Gate::Confirmed,minimized:Gate::Confirmed,
        remote_processing:Gate::Confirmed,review_available:Gate::Confirmed,benchmark_revision:"bench".into(),price_revision:"price".into(),evidence:EvidenceKind::SyntheticAssumption,remaining_micro_usd:1000,
        permissions:vec![]}}
    fn allowed(r:&Request,ps:&[Profile])->Request{let mut r=r.clone();r.permissions=ps.iter().map(|p|Permission{descriptor:p.descriptor.clone(),config_revision:"cfg".into(),locality:p.locality,processing:Gate::Confirmed}).collect();r}
    fn chosen(r:&Request,p:&[Profile])->Candidate{match propose(&allowed(r,p),p).unwrap().route{Route::Proposed(c)=>c,x=>panic!("{x:?}")}}
    fn held(r:&Request,p:&[Profile],h:Hold){assert_eq!(propose(&allowed(r,p),p).unwrap().route,Route::Held(h));}
    #[test]fn cheap_qualified_wins(){let a=p("a",ModelTier::LocalSmall,100);let b=p("b",ModelTier::HostedLarge,500);let c=chosen(&r(),&[b,a]);assert_eq!(c.adapter_id,"a");assert!(c.human_review_required);}
    #[test]fn model_tier_is_not_capability(){let a=p("a",ModelTier::HostedLarge,100);let b=p("b",ModelTier::LocalSmall,200);assert_eq!(chosen(&r(),&[a,b]).adapter_id,"a");}
    #[test]fn wrong_task_not_transferable(){let mut a=p("a",ModelTier::HostedLarge,100);a.class=TaskClass::AmbiguousNarrative;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn low_accuracy_cannot_buy_admission(){let mut a=p("a",ModelTier::LocalSmall,1);a.results.exact=100;let b=p("b",ModelTier::HostedLarge,500);assert_eq!(chosen(&r(),&[a,b]).adapter_id,"b");}
    #[test]fn critical_error_blocks_even_perfect_score(){let mut a=p("a",ModelTier::HostedLarge,1);a.results.exact=120;a.results.critical_errors=1;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn unresolved_review_blocks(){let mut a=p("a",ModelTier::LocalSmall,1);a.results.unresolved_adjudications=1;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn attack_failure_blocks(){let mut a=p("a",ModelTier::LocalSmall,1);a.results.red_exact=29;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn small_sample_blocks(){let mut a=p("a",ModelTier::LocalSmall,1);a.results.cases=119;a.results.exact=118;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn replay_cannot_admit(){let mut a=p("a",ModelTier::LocalSmall,1);a.evidence=EvidenceKind::PublicReplay;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn real_mode_disabled(){let mut r=r();r.mode=Mode::Real;held(&r,&[],Hold::RealDisabled);}
    #[test]fn classification_unknown(){let mut r=r();r.classification_confirmed=Gate::Unknown;held(&r,&[],Hold::ClassificationUnknown);}
    #[test]fn review_capacity_required(){let mut r=r();r.review_available=Gate::Unknown;held(&r,&[],Hold::ReviewUnavailable);}
    #[test]fn minimization_required(){let mut r=r();r.minimized=Gate::Denied;held(&r,&[],Hold::MinimizationUnconfirmed);}
    #[test]fn remote_permission_independent(){let mut r=r();r.remote_processing=Gate::Denied;let a=p("a",ModelTier::HostedLarge,1);let b=p("b",ModelTier::LocalSmall,100);assert_eq!(chosen(&r,&[a,b]).adapter_id,"b");}
    #[test]fn adapter_config_permission_bound(){let mut a=p("a",ModelTier::LocalSmall,1);a.config_revision="changed".into();held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn stale_benchmark_or_instruction(){let mut a=p("a",ModelTier::LocalSmall,1);a.benchmark_revision="old".into();held(&r(),&[a.clone()],Hold::NoEligibleAdapter);a.benchmark_revision="bench".into();a.instruction_version="2".into();held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn unknown_cost_not_zero(){let mut a=p("a",ModelTier::LocalSmall,1);a.attempt_micro_usd=None;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn budget_blocks(){let a=p("a",ModelTier::LocalSmall,1001);held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn deterministic_math_and_human_only(){let mut r=r();r.class=TaskClass::DeterministicCalculation;assert_eq!(propose(&r,&[]).unwrap().route,Route::RustOnly);for k in [TaskClass::FactVerification,TaskClass::LegalJudgment,TaskClass::UrgentDeadline]{r.class=k;assert_eq!(propose(&r,&[]).unwrap().route,Route::HumanRequired);}}
    #[test]fn stronger_class_has_higher_threshold(){let mut r=r();r.class=TaskClass::AmbiguousNarrative;let mut a=p("a",ModelTier::LocalSmall,1);a.class=r.class;a.results.exact=117;held(&r,&[a],Hold::NoEligibleAdapter);}
    #[test]fn stable_ties(){let a=p("a",ModelTier::LocalSmall,100);let b=p("b",ModelTier::HostedLarge,100);assert_eq!(chosen(&r(),&[b,a]).adapter_id,"a");}
    #[test]fn cost_per_pass_not_raw_cost(){let mut a=p("a",ModelTier::LocalSmall,100);a.results.exact=114;let mut b=p("b",ModelTier::HostedLarge,103);b.results.exact=120;assert_eq!(chosen(&r(),&[a,b]).adapter_id,"b");}
    #[test]fn impossible_counts_rejected(){let mut a=p("a",ModelTier::LocalSmall,1);a.results.red_exact=31;assert_eq!(propose(&r(),&[a]),Err(Error::InvalidProfile));}
    #[test]fn duplicate_permission_rejected(){let mut r=allowed(&r(),&[p("a",ModelTier::LocalSmall,100)]);r.permissions.push(r.permissions[0].clone());assert_eq!(propose(&r,&[]),Err(Error::DuplicatePermission));}
    #[test]fn duplicate_profile_rejected(){let a=p("a",ModelTier::LocalSmall,1);assert_eq!(propose(&r(),&[a.clone(),a]),Err(Error::DuplicateProfile));}
    #[test]fn remote_local_small_label_does_not_bypass_permission(){let mut r=r();r.remote_processing=Gate::Denied;let mut a=p("a",ModelTier::LocalSmall,1);a.locality=Locality::Remote;held(&r,&[a],Hold::NoEligibleAdapter);}
    #[test]fn unknown_locality_blocks(){let mut a=p("a",ModelTier::LocalSmall,1);a.locality=Locality::Unknown;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn absent_permission_blocks(){let a=p("a",ModelTier::LocalSmall,1);assert_eq!(propose(&r(),&[a]).unwrap().route,Route::Held(Hold::NoEligibleAdapter));}
    #[test]fn changed_model_not_authorized(){let mut a=p("a",ModelTier::LocalSmall,1);let r=allowed(&r(),&[a.clone()]);a.descriptor.model_id="changed".into();assert_eq!(propose(&r,&[a]).unwrap().route,Route::Held(Hold::NoEligibleAdapter));}
    #[test]fn assumptions_and_holdout_not_mixed(){let mut a=p("a",ModelTier::LocalSmall,1);a.evidence=EvidenceKind::IndependentHoldout;held(&r(),&[a],Hold::NoEligibleAdapter);}
    #[test]fn stale_price_rejected(){let mut a=p("a",ModelTier::LocalSmall,1);a.price_revision="old".into();held(&r(),&[a],Hold::NoEligibleAdapter);}
}
