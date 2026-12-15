//! EXPOSE-003: fictional single-fee remedy tracking. No procedural/legal advice or filing.
use crate::{cohort::Mode,expose::Fact,expose_graph as g,procedure::Date,shield::Confirmation};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_TRACKS:usize=64;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Channel{Administrative,LaborArbitration,Civil,Criminal,Negotiation,Other}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Stage{Submitted,Accepted,NotAccepted,Transferred,Pending,Decision,Execution,Closed}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Milestone{pub event_id:String,pub stage:Stage,pub membership:Confirmation}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Track{
    pub id:String,pub canonical_id:Fact<String>,pub channel:Channel,
    pub milestones:Vec<Milestone>,
    /// Explicit current status, not inferred from the last dated event.
    pub current:Fact<Stage>,pub current_event_id:Option<String>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Handoff{pub from_track:String,pub to_track:String,pub transfer_event_id:String,pub review:Confirmation}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Target{
    pub decision_event_id:String,pub cumulative_refund_fen:i64,
    /// Independent professional review of current effect and absence of superseding/conflicting targets.
    pub current_effect:Confirmation,
    /// Target is TOTAL return of this original fee, including earlier matched refunds.
    /// Not a remaining amount, compensation, wages, interest or a mixed award.
    pub cumulative_same_basis:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{
    pub graph:g::Input,pub fee_id:String,pub tracks:Vec<Track>,pub handoffs:Vec<Handoff>,
    pub track_inventory:Confirmation,pub target:Fact<Target>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Progress{Unknown,NoReceipt,Partial,Met,AboveTarget}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Issue{TrackInventoryUnknown,TrackIdentityUnknown,MilestoneUnknown,CurrentUnknown,HandoffUnknown,
    TargetUnknown,TargetEffectUnknown,TargetBasisUnknown,TargetUnlinked,TargetAboveFee,CashIncomplete,ReceiptAboveTarget,UntrackedProcedureEvent,ProcedureCoverageIncomplete}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct TrackView{pub id:String,pub channel:Channel,pub current:Option<Stage>,pub reviewed_events:Vec<String>,pub held_events:Vec<String>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub case_id:String,pub revision:u32,pub as_of:Date,pub fee_id:String,
    pub tracks:Vec<TrackView>,pub reviewed_handoffs:Vec<Handoff>,pub held_handoffs:Vec<Handoff>,
    pub issues:Vec<Issue>,pub untracked_procedure_events:Vec<String>,pub first_reviewed_submission:Option<Date>,pub elapsed_calendar_days_as_of:Option<u32>,pub original_fee_fen:Option<i64>,pub matched_receipt_subtotal_fen:Option<i64>,
    pub observed_unreturned_fen:Option<i64>,pub reviewed_cumulative_target_fen:Option<i64>,
    pub matched_to_target_fen:Option<i64>,pub target_remaining_fen:Option<i64>,pub progress:Progress,
    pub legal_entitlement_fen:Option<i64>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Graph(g::Error),InvalidFocus,InvalidId,Limit,DuplicateTrack,DuplicateCanonicalTrack,
    DuplicateMilestone,InvalidMilestone,InvalidCurrent,InvalidHandoff,DuplicateHandoff,InvalidTarget}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn get<T>(f:&Fact<T>)->Option<&T>{match f{Fact::Reviewed{value,source} if token(source)=>Some(value),_=>None}}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if token(source))}
fn issue(v:&mut Vec<Issue>,x:Issue){if !v.contains(&x){v.push(x);}}
fn ordinal(d:Date)->u32{
    let (y,m,day)=d.parts();let y=u32::from(y);let prev=y-1;
    let cumulative=[0,31,59,90,120,151,181,212,243,273,304,334];
    let leap=y%4==0&&(y%100!=0||y%400==0);
    prev*365+prev/4-prev/100+prev/400+cumulative[usize::from(m)-1]+u32::from(day)+u32::from(leap&&m>2)
}
fn compatible(s:Stage,k:g::Kind)->bool{
    match s{
        Stage::Submitted=>k==g::Kind::Complaint,
        Stage::Accepted|Stage::NotAccepted|Stage::Transferred|Stage::Pending|Stage::Decision|Stage::Closed=>k==g::Kind::Decision,
        Stage::Execution=>k==g::Kind::Execution,
    }
}
fn direct(r:&g::Report,a:&str,b:&str)->bool{
    r.direct_links.iter().any(|l|l.relation==g::Relation::Concerns&&
        ((l.from_event==a&&l.to_event==b)||(l.from_event==b&&l.to_event==a)))
}
pub fn audit(i:&Input)->Result<Report,Error>{
    if i.graph.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if i.tracks.len()>MAX_TRACKS||i.handoffs.len()>g::MAX_LINKS{return Err(Error::Limit);}
    let graph=g::audit(&i.graph).map_err(Error::Graph)?;
    let events:BTreeMap<_,_>=i.graph.events.iter().map(|e|(e.id.as_str(),e)).collect();
    let fee=events.get(i.fee_id.as_str()).filter(|e|e.kind==g::Kind::Fee).ok_or(Error::InvalidFocus)?;
    let line=graph.fee_lines.iter().find(|l|l.event_id==fee.id);
    let mut issues=vec![];let mut tracks=vec![];let mut track_map=BTreeMap::new();
    let mut identities=BTreeSet::new();let mut milestones=BTreeSet::new();
    let mut admitted=BTreeMap::new();
    if !confirmed(&i.track_inventory){issue(&mut issues,Issue::TrackInventoryUnknown);}
    for t in &i.tracks{
        if !token(&t.id){return Err(Error::InvalidId);}
        if track_map.insert(t.id.as_str(),t).is_some(){return Err(Error::DuplicateTrack);}
        if t.milestones.len()>g::MAX_EVENTS{return Err(Error::Limit);}
        let known=if let Some(id)=get(&t.canonical_id){
            if !token(id){return Err(Error::InvalidId);}
            if !identities.insert(id.as_str()){return Err(Error::DuplicateCanonicalTrack);}
            true
        }else{issue(&mut issues,Issue::TrackIdentityUnknown);false};
        let mut reviewed=vec![];let mut held=vec![];
        for m in &t.milestones{
            let e=events.get(m.event_id.as_str()).ok_or(Error::InvalidMilestone)?;
            if !compatible(m.stage,e.kind){return Err(Error::InvalidMilestone);}
            if !milestones.insert(m.event_id.as_str()){return Err(Error::DuplicateMilestone);}
            if known&&confirmed(&m.membership)&&get(&e.identity).is_some()&&get(&e.date).is_some()&&get(&e.parties).is_some()&&direct(&graph,&e.id,&fee.id){
                reviewed.push(e.id.clone());admitted.insert(e.id.as_str(),(t.id.as_str(),m.stage));
            }else{held.push(e.id.clone());issue(&mut issues,Issue::MilestoneUnknown);}
        }
        let current=match (get(&t.current),t.current_event_id.as_deref()){
            (Some(s),Some(id))=>{
                let m=t.milestones.iter().find(|m|m.event_id==id).ok_or(Error::InvalidCurrent)?;
                if m.stage!=*s{return Err(Error::InvalidCurrent);}
                // A newer reviewed event prevents treating an older status as current.
                let date=get(&events[id].date);
                let later=reviewed.iter().any(|x|get(&events[x.as_str()].date)>date);
                // Same-day differing stages have unknown order; explicit current review selects the current event.
                if reviewed.iter().any(|x|x==id)&&held.is_empty()&&!later{Some(*s)}
                else{issue(&mut issues,Issue::CurrentUnknown);None}
            }
            _=>{issue(&mut issues,Issue::CurrentUnknown);None}
        };
        reviewed.sort_by(|a,b|get(&events[a.as_str()].date).cmp(&get(&events[b.as_str()].date)).then(a.cmp(b)));
        held.sort();
        tracks.push(TrackView{id:t.id.clone(),channel:t.channel,current,reviewed_events:reviewed,held_events:held});
    }
    let mut reviewed_handoffs=vec![];let mut held_handoffs=vec![];let mut seen=BTreeSet::new();
    for h in &i.handoffs{
        let from=track_map.get(h.from_track.as_str()).ok_or(Error::InvalidHandoff)?;
        let to=track_map.get(h.to_track.as_str()).ok_or(Error::InvalidHandoff)?;
        if from.id==to.id||!from.milestones.iter().any(|m|m.event_id==h.transfer_event_id&&m.stage==Stage::Transferred){return Err(Error::InvalidHandoff);}
        if !seen.insert((h.from_track.as_str(),h.to_track.as_str(),h.transfer_event_id.as_str())){return Err(Error::DuplicateHandoff);}
        if confirmed(&h.review)&&admitted.get(h.transfer_event_id.as_str())==Some(&(from.id.as_str(),Stage::Transferred))&&get(&to.canonical_id).is_some(){
            reviewed_handoffs.push(h.clone());
        }else{issue(&mut issues,Issue::HandoffUnknown);held_handoffs.push(h.clone());}
    }
    let mut untracked_procedure_events:Vec<_>=i.graph.events.iter().filter(|e|
        matches!(e.kind,g::Kind::Complaint|g::Kind::Decision|g::Kind::Execution)&&
        direct(&graph,&e.id,&fee.id)&&!milestones.contains(e.id.as_str())).map(|e|e.id.clone()).collect();
    untracked_procedure_events.sort();
    if !untracked_procedure_events.is_empty(){issue(&mut issues,Issue::UntrackedProcedureEvent);}
    let procedure_complete=confirmed(&i.track_inventory)&&untracked_procedure_events.is_empty()&&
        !issues.iter().any(|x|matches!(x,Issue::TrackIdentityUnknown|Issue::MilestoneUnknown|Issue::HandoffUnknown));
    if !procedure_complete{issue(&mut issues,Issue::ProcedureCoverageIncomplete);}
    let first_reviewed_submission=admitted.iter().filter(|(_,(_,stage))|*stage==Stage::Submitted)
        .filter_map(|(id,_)|get(&events[*id].date).copied()).min();
    let elapsed_calendar_days_as_of=first_reviewed_submission.filter(|_|procedure_complete).map(|d|ordinal(graph.as_of)-ordinal(d));
    let original=line.map(|l|l.paid_fen);
    let receipt=line.map(|l|l.matched_refunds_fen);
    let balance=line.and_then(|l|l.observed_balance_fen);
    if balance.is_none(){issue(&mut issues,Issue::CashIncomplete);}
    let mut target=None;
    if let Some(t)=get(&i.target){
        if t.cumulative_refund_fen<=0||t.cumulative_refund_fen>1_000_000_000_000{return Err(Error::InvalidTarget);}
        let e=events.get(t.decision_event_id.as_str()).ok_or(Error::InvalidTarget)?;
        if e.kind!=g::Kind::Decision{return Err(Error::InvalidTarget);}
        if !confirmed(&t.current_effect){issue(&mut issues,Issue::TargetEffectUnknown);}
        if !confirmed(&t.cumulative_same_basis){issue(&mut issues,Issue::TargetBasisUnknown);}
        let linked=admitted.get(e.id.as_str()).is_some_and(|(_,stage)|*stage==Stage::Decision);
        if !linked{issue(&mut issues,Issue::TargetUnlinked);}
        let bounded=original.is_some_and(|v|t.cumulative_refund_fen<=v);
        if original.is_some_and(|v|t.cumulative_refund_fen>v){issue(&mut issues,Issue::TargetAboveFee);}
        if confirmed(&t.current_effect)&&confirmed(&t.cumulative_same_basis)&&linked&&bounded&&procedure_complete{
            target=Some(t.cumulative_refund_fen);
        }
    }else{issue(&mut issues,Issue::TargetUnknown);}
    let (matched,remaining,progress)=match (target,receipt,balance){
        (Some(t),Some(r),Some(_)) if r>t=>{issue(&mut issues,Issue::ReceiptAboveTarget);(None,None,Progress::AboveTarget)},
        (Some(t),Some(r),Some(_))=>(Some(r),Some(t-r),if r==0{Progress::NoReceipt}else if r==t{Progress::Met}else{Progress::Partial}),
        _=>(None,None,Progress::Unknown),
    };
    tracks.sort_by(|a,b|a.id.cmp(&b.id));
    Ok(Report{case_id:graph.case_id,revision:graph.revision,as_of:graph.as_of,fee_id:fee.id.clone(),
        tracks,reviewed_handoffs,held_handoffs,issues,untracked_procedure_events,first_reviewed_submission,elapsed_calendar_days_as_of,original_fee_fen:original,matched_receipt_subtotal_fen:receipt,
        observed_unreturned_fen:balance,reviewed_cumulative_target_fen:target,matched_to_target_fen:matched,
        target_remaining_fen:remaining,progress,legal_entitlement_fen:None})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"fictional".into()}}
    fn f<T>(value:T)->Fact<T>{Fact::Reviewed{value,source:"fictional".into()}}
    fn event(id:&str,kind:g::Kind,day:u8)->g::Event{g::Event{id:id.into(),kind,identity:f(format!("canon-{id}")),date:f(d(day)),
        parties:f(g::Parties{from:"worker".into(),to:"B".into()}),actual_cash_fen:Fact::Unknown,refund_of:Fact::Unknown}}
    fn link(id:&str)->g::Link{g::Link{from_event:id.into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:c()}}
    fn m(id:&str,stage:Stage)->Milestone{Milestone{event_id:id.into(),stage,membership:c()}}
    fn sample()->Input{
        let mut fee=event("fee",g::Kind::Fee,1);fee.actual_cash_fen=f(2000000);
        let mut refund=event("refund",g::Kind::Refund,12);refund.parties=f(g::Parties{from:"B".into(),to:"worker".into()});refund.actual_cash_fen=f(300000);refund.refund_of=f("fee".into());
        Input{graph:g::Input{mode:Mode::Synthetic,case_id:"case".into(),revision:1,funding_party:"worker".into(),start:d(1),as_of:d(15),
            events:vec![fee,event("submit",g::Kind::Complaint,2),event("transfer",g::Kind::Decision,4),event("submit2",g::Kind::Complaint,5),event("award",g::Kind::Decision,10),event("close",g::Kind::Decision,11),refund],
            links:["submit","transfer","submit2","award","close"].into_iter().map(link).collect(),fee_inventory:c(),refund_inventory:c()},
            fee_id:"fee".into(),tracks:vec![
                Track{id:"a".into(),canonical_id:f("route-a".into()),channel:Channel::Administrative,milestones:vec![m("submit",Stage::Submitted),m("transfer",Stage::Transferred)],current:f(Stage::Transferred),current_event_id:Some("transfer".into())},
                Track{id:"b".into(),canonical_id:f("route-b".into()),channel:Channel::Civil,milestones:vec![m("submit2",Stage::Submitted),m("award",Stage::Decision),m("close",Stage::Closed)],current:f(Stage::Closed),current_event_id:Some("close".into())}],
            handoffs:vec![Handoff{from_track:"a".into(),to_track:"b".into(),transfer_event_id:"transfer".into(),review:c()}],track_inventory:c(),
            target:f(Target{decision_event_id:"award".into(),cumulative_refund_fen:1500000,current_effect:c(),cumulative_same_basis:c()})}
    }
    fn target(i:&mut Input)->&mut Target{match &mut i.target{Fact::Reviewed{value,..}=>value,_=>panic!()}}
    #[test]fn closed_not_paid(){let r=audit(&sample()).unwrap();assert_eq!(r.tracks[1].current,Some(Stage::Closed));assert_eq!(r.progress,Progress::Partial);assert_eq!(r.target_remaining_fen,Some(1200000));assert_eq!(r.observed_unreturned_fen,Some(1700000));assert_eq!(r.legal_entitlement_fen,None);}
    #[test]fn handoff_no_double_receipt(){let r=audit(&sample()).unwrap();assert_eq!(r.reviewed_handoffs.len(),1);assert_eq!(r.matched_to_target_fen,Some(300000));}
    #[test]fn no_receipt_distinct_from_missing(){let mut i=sample();i.graph.events.pop();assert_eq!(audit(&i).unwrap().progress,Progress::NoReceipt);i.graph.refund_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().progress,Progress::Unknown);}
    #[test]fn full_target_not_full_original_fee(){let mut i=sample();i.graph.events.last_mut().unwrap().actual_cash_fen=f(1500000);let r=audit(&i).unwrap();assert_eq!(r.progress,Progress::Met);assert_eq!(r.observed_unreturned_fen,Some(500000));}
    #[test]fn above_target_not_clamped(){let mut i=sample();i.graph.events.last_mut().unwrap().actual_cash_fen=f(1600000);let r=audit(&i).unwrap();assert_eq!(r.progress,Progress::AboveTarget);assert_eq!(r.target_remaining_fen,None);}
    #[test]fn missing_target_no_progress(){let mut i=sample();i.target=Fact::Unknown;let r=audit(&i).unwrap();assert_eq!(r.progress,Progress::Unknown);assert_eq!(r.matched_receipt_subtotal_fen,Some(300000));}
    #[test]fn ineffective_target_held(){let mut i=sample();target(&mut i).current_effect=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().reviewed_cumulative_target_fen,None);}
    #[test]fn mixed_basis_held(){let mut i=sample();target(&mut i).cumulative_same_basis=Confirmation::Refuted;assert_eq!(audit(&i).unwrap().progress,Progress::Unknown);}
    #[test]fn target_above_fee_held(){let mut i=sample();target(&mut i).cumulative_refund_fen=2100000;assert!(audit(&i).unwrap().issues.contains(&Issue::TargetAboveFee));}
    #[test]fn unlinked_decision_held(){let mut i=sample();i.graph.links.retain(|l|l.from_event!="award");assert_eq!(audit(&i).unwrap().reviewed_cumulative_target_fen,None);}
    #[test]fn unknown_inventory_holds_target(){let mut i=sample();i.track_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().progress,Progress::Unknown);}
    #[test]fn duplicate_track_canonical(){let mut i=sample();i.tracks[1].canonical_id=i.tracks[0].canonical_id.clone();assert_eq!(audit(&i),Err(Error::DuplicateCanonicalTrack));}
    #[test]fn duplicate_milestone(){let mut i=sample();let m=i.tracks[0].milestones[0].clone();i.tracks[1].milestones.push(m);assert_eq!(audit(&i),Err(Error::DuplicateMilestone));}
    #[test]fn stage_kind_mismatch(){let mut i=sample();i.tracks[0].milestones[0].stage=Stage::Execution;assert_eq!(audit(&i),Err(Error::InvalidMilestone));}
    #[test]fn current_not_inferred_from_latest(){let mut i=sample();i.tracks[1].current=Fact::Unknown;assert_eq!(audit(&i).unwrap().tracks[1].current,None);}
    #[test]fn older_current_held(){let mut i=sample();i.tracks[1].current=f(Stage::Decision);i.tracks[1].current_event_id=Some("award".into());assert_eq!(audit(&i).unwrap().tracks[1].current,None);}
    #[test]fn unknown_milestone_prevents_current(){let mut i=sample();i.tracks[1].milestones[0].membership=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().tracks[1].current,None);}
    #[test]fn transfer_does_not_imply_acceptance(){let r=audit(&sample()).unwrap();assert!(!r.tracks.iter().any(|t|t.current==Some(Stage::Accepted)));}
    #[test]fn unreviewed_handoff_held(){let mut i=sample();i.handoffs[0].review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().held_handoffs.len(),1);}
    #[test]fn duplicate_handoff_rejected(){let mut i=sample();i.handoffs.push(i.handoffs[0].clone());assert_eq!(audit(&i),Err(Error::DuplicateHandoff));}
    #[test]fn prior_refund_included_only_cumulative_basis(){let mut i=sample();i.graph.events.last_mut().unwrap().date=f(d(3));assert_eq!(audit(&i).unwrap().matched_to_target_fen,Some(300000));target(&mut i).cumulative_same_basis=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().matched_to_target_fen,None);}
    #[test]fn reported_cash_not_counted(){let mut i=sample();i.graph.events.last_mut().unwrap().actual_cash_fen=Fact::Reported(300000);let r=audit(&i).unwrap();assert_eq!(r.matched_receipt_subtotal_fen,Some(0));assert_eq!(r.progress,Progress::Unknown);}
    #[test]fn untracked_decision_blocks_target(){let mut i=sample();i.graph.events.push(event("new-decision",g::Kind::Decision,14));i.graph.links.push(link("new-decision"));let r=audit(&i).unwrap();assert_eq!(r.untracked_procedure_events,vec!["new-decision".to_string()]);assert_eq!(r.progress,Progress::Unknown);assert_eq!(r.elapsed_calendar_days_as_of,None);}
    #[test]fn elapsed_days_only_with_complete_procedure(){let mut i=sample();let r=audit(&i).unwrap();assert_eq!(r.first_reviewed_submission,Some(d(2)));assert_eq!(r.elapsed_calendar_days_as_of,Some(13));i.track_inventory=Confirmation::Unknown;let r=audit(&i).unwrap();assert_eq!(r.first_reviewed_submission,Some(d(2)));assert_eq!(r.elapsed_calendar_days_as_of,None);}
    #[test]fn calendar_arithmetic_leap_and_year_boundary(){assert_eq!(ordinal(Date::new(2024,3,1).unwrap())-ordinal(Date::new(2024,2,28).unwrap()),2);assert_eq!(ordinal(Date::new(2027,1,1).unwrap())-ordinal(Date::new(2026,12,31).unwrap()),1);}
    #[test]fn real_rejected(){let mut i=sample();i.graph.mode=Mode::Real;assert_eq!(audit(&i),Err(Error::RealDisabled));}
}
