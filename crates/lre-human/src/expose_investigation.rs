//! EXPOSE-002: synthetic graph-to-investigation adapter; no evidence acquisition or verdict.
use crate::{investigation as inv,Check};
use lre_core::{cohort::Mode,expose::Fact,expose_graph as g,shield::Confirmation,procedure::Date};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum QuestionKind{
    EventIdentity,EventDate,EventParties,ActualTransfer,RefundAllocation,
    FeeInventory,RefundInventory,OverRefund,DirectRelationship,
    FocusRelationship,FocusBalance,RecruitmentAuthorization,ServiceDelivered,ComparableTerms,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Purpose{RequiredGap,Discriminating,Contextual}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Availability{ReadyForRequest,Blocked,Reviewed}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Grant{
    pub kind:QuestionKind,pub permission:Check,pub necessary:Check,pub minimized:Check,
    pub minutes:u32,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{
    pub graph:g::Input,pub grant_case_id:String,pub grant_revision:u32,
    /// External attestation covers internal use of this exact complete graph, not collection.
    pub graph_use:Check,pub fee_id:String,pub contract_id:String,pub grants:Vec<Grant>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Permission,StaleGrant,InvalidFocus,InvalidGrant,DuplicateGrant,Graph(g::Error),Planner(inv::Error)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Question{
    pub kind:QuestionKind,pub purpose:Purpose,pub availability:Availability,
    pub event_ids:Vec<String>,pub estimated_minutes:Option<u32>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub case_id:String,pub revision:u32,pub as_of:Date,
    pub questions:Vec<Question>,pub hypothesis_plan:inv::Report,
    /// Evidence identifiers for the two internally derived observations only.
    pub relationship_evidence:Vec<String>,pub balance_evidence:Vec<String>,
    pub fact_promotion_authorized:bool,pub legal_entitlement_fen:Option<i64>,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn get<T>(f:&Fact<T>)->Option<&T>{match f{Fact::Reviewed{value,source} if token(source)=>Some(value),_=>None}}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if token(source))}
fn allowed(g:Option<&&Grant>)->bool{g.is_some_and(|x|x.permission==Check::Confirmed&&x.necessary==Check::Confirmed&&x.minimized==Check::Confirmed)}
fn probe(id:&str,g:Option<&&Grant>,observation:inv::Observation,source:Option<&str>)->inv::Probe{
    let (permission,necessary,minimized,minutes)=g.map(|x|(x.permission,x.necessary,x.minimized,x.minutes)).unwrap_or((Check::Unknown,Check::Unknown,Check::Unknown,1));
    inv::Probe{id:id.into(),observation,permission,necessary,minimized,minutes,source_ref:source.map(str::to_string)}
}
fn question(kind:QuestionKind,purpose:Purpose,mut ids:Vec<String>,reviewed:bool,grants:&BTreeMap<QuestionKind,&Grant>)->Question{
    ids.sort();ids.dedup();
    let grant=grants.get(&kind);
    let availability=if !allowed(grant){Availability::Blocked}else if reviewed{Availability::Reviewed}else{Availability::ReadyForRequest};
    Question{kind,purpose,availability,event_ids:ids,estimated_minutes:grant.map(|x|x.minutes)}
}
pub fn plan(i:&Input)->Result<Report,Error>{
    if i.graph.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if i.graph_use!=Check::Confirmed{return Err(Error::Permission);}
    if i.grant_case_id!=i.graph.case_id||i.grant_revision!=i.graph.revision{return Err(Error::StaleGrant);}
    let mut grants=BTreeMap::new();
    for grant in &i.grants{
        if grant.minutes==0||grant.minutes>1440{return Err(Error::InvalidGrant);}
        if grants.insert(grant.kind,grant).is_some(){return Err(Error::DuplicateGrant);}
    }
    let r=g::audit(&i.graph).map_err(Error::Graph)?;
    let fee=i.graph.events.iter().find(|e|e.id==i.fee_id&&e.kind==g::Kind::Fee).ok_or(Error::InvalidFocus)?;
    let contract=i.graph.events.iter().find(|e|e.id==i.contract_id&&e.kind==g::Kind::Contract).ok_or(Error::InvalidFocus)?;
    let mut questions=Vec::new();
    let mut keys=BTreeSet::new();
    let mut add=|kind,purpose,ids,reviewed|{
        let q=question(kind,purpose,ids,reviewed,&grants);
        if keys.insert((q.kind,q.event_ids.clone())){questions.push(q);}
    };
    use QuestionKind::*;
    use Purpose::*;
    for h in &r.held{
        let k=match h.reason{
            g::Hold::Identity=>EventIdentity,g::Hold::Date=>EventDate,g::Hold::Parties=>EventParties,
            g::Hold::Cash=>ActualTransfer,g::Hold::Allocation=>RefundAllocation,
            g::Hold::OverRefund=>OverRefund,g::Hold::Coverage=>continue,
        };
        add(k,RequiredGap,vec![h.event_id.clone()],false);
    }
    if !confirmed(&i.graph.fee_inventory){add(FeeInventory,RequiredGap,vec![],false);}
    if !confirmed(&i.graph.refund_inventory){add(RefundInventory,RequiredGap,vec![],false);}
    // Graph allocation hold combines prerequisites; expose each missing cash field as well.
    for e in i.graph.events.iter().filter(|e|matches!(e.kind,g::Kind::Fee|g::Kind::Refund)){
        if get(&e.actual_cash_fen).is_none(){add(ActualTransfer,RequiredGap,vec![e.id.clone()],false);}
    }
    for l in &r.held_links{add(DirectRelationship,RequiredGap,vec![l.from_event.clone(),l.to_event.clone()],false);}
    // Only an explicitly reviewed direct Concerns relation can establish this narrow question.
    // Missing or refuted relation is not evidence of unrelatedness.
    let linked=r.direct_links.iter().any(|l|l.relation==g::Relation::Concerns&&
        ((l.from_event==fee.id&&l.to_event==contract.id)||(l.from_event==contract.id&&l.to_event==fee.id)));
    let can_link=allowed(grants.get(&FocusRelationship));
    let relation_obs=if linked&&can_link{inv::Observation::ReviewedYes}else{inv::Observation::Unknown};
    let balance=r.fee_lines.iter().find(|l|l.event_id==fee.id).and_then(|l|l.observed_balance_fen);
    let can_balance=allowed(grants.get(&FocusBalance));
    let balance_obs=match balance.filter(|_|can_balance){
        Some(v) if v>0=>inv::Observation::ReviewedYes,Some(0)=>inv::Observation::ReviewedNo,_=>inv::Observation::Unknown,
    };
    let pair=vec![fee.id.clone(),contract.id.clone()];
    add(FocusRelationship,Discriminating,pair.clone(),linked);
    add(FocusBalance,Discriminating,vec![fee.id.clone()],balance.is_some());
    // The graph does not contain these facts. Keep them explicit contextual questions,
    // even when one or all modeled explanations are excluded.
    add(RecruitmentAuthorization,Contextual,pair.clone(),false);
    add(ServiceDelivered,Contextual,vec![fee.id.clone()],false);
    add(ComparableTerms,Contextual,vec![contract.id.clone()],false);
    use inv::Prediction::{Yes,No,Unspecified};
    let hypothesis=|id:&str,a,b|inv::Hypothesis{id:id.into(),predictions:BTreeMap::from([("relationship".into(),a),("balance_positive".into(),b)])};
    let hypotheses=vec![
        hypothesis("related_positive_balance",Yes,Yes),
        hypothesis("related_zero_balance",Yes,No),
        hypothesis("unrelated_to_named_contract",No,Unspecified),
        hypothesis("other_unmodeled_explanation",Unspecified,Unspecified),
    ];
    let plan=inv::plan(&inv::Input{mode:Mode::Synthetic,fact_id:r.case_id.clone(),revision:r.revision,hypotheses,
        probes:vec![probe("relationship",grants.get(&FocusRelationship),relation_obs,(relation_obs==inv::Observation::ReviewedYes).then_some("derived-graph-direct")),
        probe("balance_positive",grants.get(&FocusBalance),balance_obs,match balance_obs{inv::Observation::ReviewedYes|inv::Observation::ReviewedNo=>Some("derived-graph-balance"),_=>None})]}).map_err(Error::Planner)?;
    let relationship_evidence=if relation_obs==inv::Observation::ReviewedYes{pair}else{vec![]};
    // A positive or zero balance depends on complete case-wide cash inventory.
    // List all cash event IDs; actual source references remain in the graph audit.
    let balance_evidence=if matches!(balance_obs,inv::Observation::ReviewedYes|inv::Observation::ReviewedNo){
        i.graph.events.iter().filter(|e|matches!(e.kind,g::Kind::Fee|g::Kind::Refund)).map(|e|e.id.clone()).collect()
    }else{vec![]};
    questions.sort_by(|a,b| (a.purpose as u8).cmp(&(b.purpose as u8)).then(a.kind.cmp(&b.kind)).then(a.event_ids.cmp(&b.event_ids)));
    Ok(Report{case_id:r.case_id,revision:r.revision,as_of:r.as_of,questions,hypothesis_plan:plan,
        relationship_evidence,balance_evidence,fact_promotion_authorized:false,legal_entitlement_fen:None})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn f<T>(value:T)->Fact<T>{Fact::Reviewed{value,source:"synthetic".into()}}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic".into()}}
    fn e(id:&str,k:g::Kind,day:u8)->g::Event{g::Event{id:id.into(),kind:k,identity:f(format!("event-{id}")),date:f(d(day)),
        parties:f(g::Parties{from:"worker".into(),to:"B".into()}),actual_cash_fen:Fact::Unknown,refund_of:Fact::Unknown}}
    fn sample()->Input{
        let mut fee=e("fee",g::Kind::Fee,2);fee.actual_cash_fen=f(2000000);
        let contract=e("contract",g::Kind::Contract,4);
        let grants=[QuestionKind::EventIdentity,QuestionKind::EventDate,QuestionKind::EventParties,QuestionKind::ActualTransfer,
            QuestionKind::RefundAllocation,QuestionKind::FeeInventory,QuestionKind::RefundInventory,QuestionKind::OverRefund,
            QuestionKind::DirectRelationship,QuestionKind::FocusRelationship,QuestionKind::FocusBalance,QuestionKind::RecruitmentAuthorization,
            QuestionKind::ServiceDelivered,QuestionKind::ComparableTerms].into_iter().map(|kind|Grant{kind,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes:10}).collect();
        Input{graph:g::Input{mode:Mode::Synthetic,case_id:"case".into(),revision:1,funding_party:"worker".into(),start:d(1),as_of:d(15),
            events:vec![fee,contract],links:vec![],fee_inventory:c(),refund_inventory:c()},grant_case_id:"case".into(),grant_revision:1,graph_use:Check::Confirmed,
            fee_id:"fee".into(),contract_id:"contract".into(),grants}
    }
    fn link(a:&str,b:&str)->g::Link{g::Link{from_event:a.into(),to_event:b.into(),relation:g::Relation::Concerns,review:c()}}
    fn fit(r:&Report,id:&str)->inv::Fit{r.hypothesis_plan.findings.iter().find(|f|f.hypothesis_id==id).unwrap().fit}
    fn grant(i:&mut Input,k:QuestionKind)->&mut Grant{i.grants.iter_mut().find(|g|g.kind==k).unwrap()}
    fn question_for(r:&Report,k:QuestionKind)->&Question{r.questions.iter().find(|q|q.kind==k).unwrap()}
    fn refund(amount:i64)->g::Event{let mut r=e("refund",g::Kind::Refund,8);r.parties=f(g::Parties{from:"B".into(),to:"worker".into()});r.actual_cash_fen=f(amount);r.refund_of=f("fee".into());r}
    #[test]fn absent_link_not_negative(){let r=plan(&sample()).unwrap();assert_eq!(fit(&r,"unrelated_to_named_contract"),inv::Fit::NotExcluded);assert!(r.relationship_evidence.is_empty());assert_eq!(r.hypothesis_plan.candidates[0].probe_id,"relationship");}
    #[test]fn positive_balance_excludes_zero_conditionally(){let r=plan(&sample()).unwrap();assert_eq!(fit(&r,"related_zero_balance"),inv::Fit::ConditionallyContradicted);assert_eq!(fit(&r,"related_positive_balance"),inv::Fit::NotExcluded);}
    #[test]fn direct_link_excludes_unrelated_only(){let mut i=sample();i.graph.links.push(link("contract","fee"));let r=plan(&i).unwrap();assert_eq!(fit(&r,"unrelated_to_named_contract"),inv::Fit::ConditionallyContradicted);assert_eq!(fit(&r,"other_unmodeled_explanation"),inv::Fit::NotExcluded);assert!(!r.fact_promotion_authorized);assert!(r.legal_entitlement_fen.is_none());}
    #[test]fn transitive_path_not_direct(){let mut i=sample();i.graph.events.push(e("ad",g::Kind::Advertisement,1));i.graph.links=vec![link("fee","ad"),link("ad","contract")];assert!(plan(&i).unwrap().relationship_evidence.is_empty());}
    #[test]fn documents_not_concerns(){let mut i=sample();let mut l=link("fee","contract");l.relation=g::Relation::Documents;i.graph.links.push(l);assert!(plan(&i).unwrap().relationship_evidence.is_empty());}
    #[test]fn incomplete_coverage_requires_request(){let mut i=sample();i.graph.refund_inventory=Confirmation::Unknown;let r=plan(&i).unwrap();assert_eq!(question_for(&r,QuestionKind::RefundInventory).purpose,Purpose::RequiredGap);assert_eq!(fit(&r,"related_zero_balance"),inv::Fit::NotExcluded);assert!(r.balance_evidence.is_empty());}
    #[test]fn zero_balance_not_unknown(){let mut i=sample();i.graph.events.push(refund(2000000));let r=plan(&i).unwrap();assert_eq!(fit(&r,"related_positive_balance"),inv::Fit::ConditionallyContradicted);assert_eq!(question_for(&r,QuestionKind::FocusBalance).availability,Availability::Reviewed);}
    #[test]fn overrefund_not_zero(){let mut i=sample();i.graph.events.push(refund(2100000));let r=plan(&i).unwrap();assert_eq!(question_for(&r,QuestionKind::OverRefund).purpose,Purpose::RequiredGap);assert_eq!(fit(&r,"related_positive_balance"),inv::Fit::NotExcluded);}
    #[test]fn missing_cash_and_allocation_both_visible(){let mut i=sample();let mut e=refund(1000);e.actual_cash_fen=Fact::Reported(1000);e.refund_of=Fact::Unknown;i.graph.events.push(e);let r=plan(&i).unwrap();assert_eq!(question_for(&r,QuestionKind::ActualTransfer).event_ids,vec!["refund".to_string()]);assert_eq!(question_for(&r,QuestionKind::RefundAllocation).event_ids,vec!["refund".to_string()]);}
    #[test]fn denied_probe_not_used_even_if_reviewed(){let mut i=sample();i.graph.links.push(link("fee","contract"));grant(&mut i,QuestionKind::FocusRelationship).permission=Check::Refuted;grant(&mut i,QuestionKind::FocusBalance).minimized=Check::Unknown;let r=plan(&i).unwrap();assert!(r.hypothesis_plan.findings.iter().all(|x|x.fit==inv::Fit::NotExcluded));assert!(r.relationship_evidence.is_empty()&&r.balance_evidence.is_empty());assert!(r.hypothesis_plan.candidates.is_empty());}
    #[test]fn missing_grant_blocks_required_not_erases(){let mut i=sample();i.graph.fee_inventory=Confirmation::Unknown;i.grants.clear();let r=plan(&i).unwrap();assert_eq!(question_for(&r,QuestionKind::FeeInventory).availability,Availability::Blocked);assert!(r.hypothesis_plan.candidates.is_empty());}
    #[test]fn contextual_requests_survive_narrow_resolution(){let mut i=sample();i.graph.links.push(link("fee","contract"));let r=plan(&i).unwrap();assert!(r.hypothesis_plan.candidates.is_empty());assert_eq!(question_for(&r,QuestionKind::ServiceDelivered).purpose,Purpose::Contextual);}
    #[test]fn revision_and_case_mismatch(){let mut i=sample();i.graph.revision=2;assert_eq!(plan(&i),Err(Error::StaleGrant));i.graph.revision=1;i.grant_case_id="other".into();assert_eq!(plan(&i),Err(Error::StaleGrant));}
    #[test]fn invalid_focus(){let mut i=sample();i.fee_id="contract".into();assert_eq!(plan(&i),Err(Error::InvalidFocus));}
    #[test]fn graph_validation_reused(){let mut i=sample();i.graph.events.push(i.graph.events[0].clone());assert_eq!(plan(&i),Err(Error::Graph(g::Error::DuplicateEvent)));}
    #[test]fn permission_and_real_gate(){let mut i=sample();i.graph_use=Check::Unknown;assert_eq!(plan(&i),Err(Error::Permission));i.graph.mode=Mode::Real;assert_eq!(plan(&i),Err(Error::RealDisabled));}
    #[test]fn duplicate_and_invalid_grants(){let mut i=sample();i.grants.push(i.grants[0].clone());assert_eq!(plan(&i),Err(Error::DuplicateGrant));i.grants.pop();i.grants[0].minutes=0;assert_eq!(plan(&i),Err(Error::InvalidGrant));}
}
