//! EXPOSE-001B: one fictional recruitment case, direct evidence graph and cash allocations.
//! No real data, entity resolution, legal attribution, public reports or inferred collusion.
use crate::{cohort::Mode,expose::Fact,procedure::Date,shield::Confirmation};
use std::collections::{BTreeMap,BTreeSet};
pub const MAX_EVENTS:usize=256;
pub const MAX_LINKS:usize=512;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Kind{Advertisement,Promise,Fee,Contract,Work,Exit,Refund,Complaint,Decision,Execution}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Parties{pub from:String,pub to:String}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Event{
    pub id:String,pub kind:Kind,
    /// Canonical event key attested by an external reviewer; not a document ID.
    pub identity:Fact<String>,
    pub date:Fact<Date>,pub parties:Fact<Parties>,
    /// Fee/refund only: actual transfer, not a promise or decision.
    pub actual_cash_fen:Fact<i64>,
    /// Refund only: one original fee event ID, externally attributed in full.
    pub refund_of:Fact<String>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Relation{Concerns,Documents,Supersedes}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Link{pub from_event:String,pub to_event:String,pub relation:Relation,pub review:Confirmation}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{
    pub mode:Mode,pub case_id:String,pub revision:u32,pub funding_party:String,pub start:Date,pub as_of:Date,
    pub events:Vec<Event>,pub links:Vec<Link>,
    pub fee_inventory:Confirmation,pub refund_inventory:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,InvalidInput,Limit,DuplicateEvent,DuplicateCanonicalEvent,InvalidDate,InvalidCash,InvalidAllocation,DuplicateLink,InvalidLink,Overflow}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Hold{Identity,Date,Parties,Cash,Allocation,Coverage,OverRefund}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Held{pub event_id:String,pub reason:Hold}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct TimelineEntry{pub event_id:String,pub kind:Kind,pub date:Date}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PartyEdge{pub event_id:String,pub kind:Kind,pub from:String,pub to:String}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct FeeLine{pub event_id:String,pub paid_fen:i64,pub matched_refunds_fen:i64,pub observed_balance_fen:Option<i64>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Trace{
    pub event_id:String,pub canonical_identity:Option<String>,pub identity_source:Option<String>,
    pub date_source:Option<String>,pub parties_source:Option<String>,
    pub cash_source:Option<String>,pub allocation_source:Option<String>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report{
    pub case_id:String,pub revision:u32,pub as_of:Date,pub traces:Vec<Trace>,pub timeline:Vec<TimelineEntry>,pub undated_events:Vec<String>,
    pub party_edges:Vec<PartyEdge>,pub direct_links:Vec<Link>,pub held_links:Vec<Link>,
    pub held:Vec<Held>,pub fee_lines:Vec<FeeLine>,
    pub reviewed_fee_subtotal_fen:i64,pub matched_refund_subtotal_fen:i64,
    pub observed_balance_fen:Option<i64>,pub legal_entitlement_fen:Option<i64>,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn get<T>(f:&Fact<T>)->Option<&T>{match f{Fact::Reviewed{value,source} if token(source)=>Some(value),_=>None}}
fn source<T>(f:&Fact<T>)->Option<String>{match f{Fact::Reviewed{source,..} if token(source)=>Some(source.clone()),_=>None}}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if token(source))}
fn known(e:&Event)->bool{get(&e.identity).is_some()}
fn dated(e:&Event)->bool{get(&e.date).is_some()}
fn hold(v:&mut Vec<Held>,e:&Event,reason:Hold){v.push(Held{event_id:e.id.clone(),reason});}
fn sum(a:i64,b:i64)->Result<i64,Error>{a.checked_add(b).ok_or(Error::Overflow)}
pub fn audit(i:&Input)->Result<Report,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if i.revision==0||!token(&i.case_id)||!token(&i.funding_party)||i.start>i.as_of{return Err(Error::InvalidInput);}
    if i.events.len()>MAX_EVENTS||i.links.len()>MAX_LINKS{return Err(Error::Limit);}
    let mut events=BTreeMap::new();let mut canonical=BTreeSet::new();
    let mut timeline=vec![];let mut undated=vec![];let mut edges=vec![];let mut held=vec![];
    for e in &i.events{
        if !token(&e.id){return Err(Error::InvalidInput);}
        if events.insert(e.id.as_str(),e).is_some(){return Err(Error::DuplicateEvent);}
        if let Some(k)=get(&e.identity){
            if !token(k){return Err(Error::InvalidInput);}
            if !canonical.insert(k.as_str()){return Err(Error::DuplicateCanonicalEvent);}
        }else{hold(&mut held,e,Hold::Identity);}
        if let Some(d)=get(&e.date){
            if *d<i.start||*d>i.as_of{return Err(Error::InvalidDate);}
            if known(e){timeline.push(TimelineEntry{event_id:e.id.clone(),kind:e.kind,date:*d});}
            else{undated.push(e.id.clone());}
        }else{undated.push(e.id.clone());hold(&mut held,e,Hold::Date);}
        if let Some(p)=get(&e.parties){
            if !token(&p.from)||!token(&p.to)||p.from==p.to{return Err(Error::InvalidInput);}
            if known(e){edges.push(PartyEdge{event_id:e.id.clone(),kind:e.kind,from:p.from.clone(),to:p.to.clone()});}
        }else{hold(&mut held,e,Hold::Parties);}
        if matches!(e.kind,Kind::Fee|Kind::Refund){
            if let Some(v)=get(&e.actual_cash_fen){if !(1..=1_000_000_000_000).contains(v){return Err(Error::InvalidCash);}}
        }else if !matches!(e.actual_cash_fen,Fact::Unknown){return Err(Error::InvalidCash);}
        if e.kind!=Kind::Refund&&!matches!(e.refund_of,Fact::Unknown){return Err(Error::InvalidAllocation);}
    }
    timeline.sort_by(|a,b|a.date.cmp(&b.date).then(a.event_id.cmp(&b.event_id)));
    undated.sort();edges.sort_by(|a,b|a.event_id.cmp(&b.event_id));
    let mut direct=vec![];let mut held_links=vec![];let mut link_ids=BTreeSet::new();
    for l in &i.links{
        let a=events.get(l.from_event.as_str()).ok_or(Error::InvalidLink)?;
        let b=events.get(l.to_event.as_str()).ok_or(Error::InvalidLink)?;
        if a.id==b.id{return Err(Error::InvalidLink);}
        // A repeated relation is not a second independent observation.
        let pair=if l.relation==Relation::Concerns&&l.from_event>l.to_event{(&l.to_event,&l.from_event)}else{(&l.from_event,&l.to_event)};
        if !link_ids.insert((pair.0.as_str(),pair.1.as_str(),l.relation as u8)){return Err(Error::DuplicateLink);}
        if l.relation==Relation::Supersedes{
            if let (Some(x),Some(y))=(get(&a.date),get(&b.date)){if x<y{return Err(Error::InvalidLink);}}
        }
        if confirmed(&l.review)&&known(a)&&known(b)&&(l.relation!=Relation::Supersedes||(dated(a)&&dated(b))){
            direct.push(l.clone());
        }else{held_links.push(l.clone());}
    }
    // Supersession is a directed assertion, not an inferred relationship.
    // Reject cycles among admitted supersession links, even when dates tie.
    let mut indegree:BTreeMap<&str,usize>=events.keys().map(|k|(*k,0)).collect();
    let mut outgoing:BTreeMap<&str,Vec<&str>>=BTreeMap::new();
    for l in direct.iter().filter(|l|l.relation==Relation::Supersedes){
        *indegree.get_mut(l.to_event.as_str()).ok_or(Error::InvalidLink)?+=1;
        outgoing.entry(l.from_event.as_str()).or_default().push(l.to_event.as_str());
    }
    let mut ready:Vec<_>=indegree.iter().filter_map(|(k,v)|(*v==0).then_some(*k)).collect();
    let mut visited=0;
    while let Some(k)=ready.pop(){
        visited+=1;
        if let Some(next)=outgoing.get(k){for x in next{
            let degree=indegree.get_mut(x).ok_or(Error::InvalidLink)?;
            *degree-=1;if *degree==0{ready.push(x);}
        }}
    }
    if visited!=events.len(){return Err(Error::InvalidLink);}
    let traces=events.values().map(|e|Trace{event_id:e.id.clone(),canonical_identity:get(&e.identity).cloned(),
        identity_source:source(&e.identity),date_source:source(&e.date),parties_source:source(&e.parties),
        cash_source:source(&e.actual_cash_fen),allocation_source:source(&e.refund_of)}).collect();
    let mut fees:BTreeMap<&str,(i64,i64)>=BTreeMap::new();
    let mut complete=confirmed(&i.fee_inventory)&&confirmed(&i.refund_inventory);
    if !complete{held.push(Held{event_id:i.case_id.clone(),reason:Hold::Coverage});}
    for e in i.events.iter().filter(|e|e.kind==Kind::Fee){
        match (get(&e.actual_cash_fen),get(&e.parties)){
            (Some(v),Some(p)) if known(e)&&dated(e)&&p.from==i.funding_party=>{fees.insert(e.id.as_str(),(*v,0));}
            _=>{complete=false;hold(&mut held,e,Hold::Cash);}
        }
    }
    for e in i.events.iter().filter(|e|e.kind==Kind::Refund){
        // Reviewed attribution is independent of evidence of an actual cash transfer.
        let Some(target)=get(&e.refund_of) else{complete=false;hold(&mut held,e,Hold::Allocation);continue;};
        let f=events.get(target.as_str()).ok_or(Error::InvalidAllocation)?;
        if f.kind!=Kind::Fee{return Err(Error::InvalidAllocation);}
        if let (Some(a),Some(b))=(get(&e.date),get(&f.date)){if a<b{return Err(Error::InvalidDate);}}
        match (get(&e.actual_cash_fen),get(&e.parties),fees.get_mut(target.as_str())){
            (Some(v),Some(p),Some((_,r))) if known(e)&&dated(e)&&p.to==i.funding_party=>{*r=sum(*r,*v)?;}
            _=>{complete=false;hold(&mut held,e,Hold::Allocation);}
        }
    }
    for (&id,(f,r)) in &fees{
        if r>f{complete=false;held.push(Held{event_id:id.into(),reason:Hold::OverRefund});}
    }
    let mut fee_total=0;let mut refund_total=0;let mut lines=vec![];
    for (&id,(f,r)) in &fees{
        fee_total=sum(fee_total,*f)?;refund_total=sum(refund_total,*r)?;
        lines.push(FeeLine{event_id:id.into(),paid_fen:*f,matched_refunds_fen:*r,
            observed_balance_fen:complete.then_some(f-r)});
    }
    Ok(Report{case_id:i.case_id.clone(),revision:i.revision,as_of:i.as_of,traces,timeline,undated_events:undated,party_edges:edges,direct_links:direct,held_links,
        held,fee_lines:lines,reviewed_fee_subtotal_fen:fee_total,matched_refund_subtotal_fen:refund_total,
        observed_balance_fen:complete.then_some(fee_total-refund_total),legal_entitlement_fen:None})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"fictional".into()}}
    fn f<T>(value:T)->Fact<T>{Fact::Reviewed{value,source:"fictional".into()}}
    fn e(id:&str,kind:Kind,day:u8,from:&str,to:&str)->Event{Event{id:id.into(),kind,identity:f(format!("canonical-{id}")),date:f(d(day)),
        parties:f(Parties{from:from.into(),to:to.into()}),actual_cash_fen:Fact::Unknown,refund_of:Fact::Unknown}}
    fn cash(id:&str,kind:Kind,day:u8,from:&str,to:&str,v:i64,target:Option<&str>)->Event{
        let mut a=e(id,kind,day,from,to);a.actual_cash_fen=f(v);if let Some(t)=target{a.refund_of=f(t.into());}a
    }
    fn sample()->Input{Input{mode:Mode::Synthetic,case_id:"case".into(),revision:1,funding_party:"worker".into(),start:d(1),as_of:d(15),
        events:vec![e("ad",Kind::Advertisement,1,"A","worker"),cash("f1",Kind::Fee,2,"worker","B",1200000,None),
            cash("f2",Kind::Fee,3,"worker","C",800000,None),e("contract",Kind::Contract,4,"D","worker"),
            cash("r1",Kind::Refund,10,"B","worker",300000,Some("f1")),cash("r2",Kind::Refund,11,"E","worker",100000,Some("f2"))],
        links:vec![Link{from_event:"contract".into(),to_event:"ad".into(),relation:Relation::Concerns,review:c()}],fee_inventory:c(),refund_inventory:c()}}
    #[test]fn multiple_fees_and_refunds(){let r=audit(&sample()).unwrap();assert_eq!(r.reviewed_fee_subtotal_fen,2000000);assert_eq!(r.matched_refund_subtotal_fen,400000);assert_eq!(r.observed_balance_fen,Some(1600000));assert_eq!(r.fee_lines[0].observed_balance_fen,Some(900000));assert_eq!(r.fee_lines[1].observed_balance_fen,Some(700000));assert_eq!(r.legal_entitlement_fen,None);}
    #[test]fn timeline_independent_of_input_order(){let mut i=sample();i.events.reverse();assert_eq!(audit(&i).unwrap().timeline,audit(&sample()).unwrap().timeline);}
    #[test]fn same_day_not_inferred_order(){let mut i=sample();i.events[1].date=f(d(1));let r=audit(&i).unwrap();assert_eq!(r.timeline[0].date,r.timeline[1].date);assert_eq!(r.direct_links.len(),1);}
    #[test]fn duplicate_local_id_rejected(){let mut i=sample();i.events.push(i.events[0].clone());assert_eq!(audit(&i),Err(Error::DuplicateEvent));}
    #[test]fn duplicate_canonical_event_rejected(){let mut i=sample();let mut x=i.events[4].clone();x.id="different-id".into();i.events.push(x);assert_eq!(audit(&i),Err(Error::DuplicateCanonicalEvent));}
    #[test]fn unresolved_identity_not_counted(){let mut i=sample();i.events[4].identity=Fact::Unknown;let r=audit(&i).unwrap();assert_eq!(r.matched_refund_subtotal_fen,100000);assert_eq!(r.observed_balance_fen,None);}
    #[test]fn reported_cash_not_received(){let mut i=sample();i.events[4].actual_cash_fen=Fact::Reported(300000);let r=audit(&i).unwrap();assert_eq!(r.matched_refund_subtotal_fen,100000);assert_eq!(r.observed_balance_fen,None);}
    #[test]fn unallocated_refund_blocks_all_final_balances(){let mut i=sample();i.events[4].refund_of=Fact::Unknown;let r=audit(&i).unwrap();assert!(r.fee_lines.iter().all(|x|x.observed_balance_fen.is_none()));}
    #[test]fn foreign_allocation_rejected(){let mut i=sample();i.events[4].refund_of=f("outside".into());assert_eq!(audit(&i),Err(Error::InvalidAllocation));}
    #[test]fn allocation_to_non_fee_rejected(){let mut i=sample();i.events[4].refund_of=f("contract".into());assert_eq!(audit(&i),Err(Error::InvalidAllocation));}
    #[test]fn overrefund_not_offset_against_other_fee(){let mut i=sample();i.events[4].actual_cash_fen=f(1300000);let r=audit(&i).unwrap();assert_eq!(r.observed_balance_fen,None);assert!(r.held.iter().any(|x|x.reason==Hold::OverRefund));}
    #[test]fn refund_to_other_party_not_counted(){let mut i=sample();i.events[4].parties=f(Parties{from:"B".into(),to:"other".into()});assert_eq!(audit(&i).unwrap().matched_refund_subtotal_fen,100000);assert_eq!(audit(&i).unwrap().observed_balance_fen,None);}
    #[test]fn refund_before_fee_rejected(){let mut i=sample();i.events[4].date=f(d(1));assert_eq!(audit(&i),Err(Error::InvalidDate));}
    #[test]fn incomplete_fee_inventory(){let mut i=sample();i.fee_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().observed_balance_fen,None);}
    #[test]fn incomplete_refund_inventory(){let mut i=sample();i.refund_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().observed_balance_fen,None);}
    #[test]fn no_funds_only_if_inventory_complete(){let mut i=sample();i.events.clear();i.links.clear();assert_eq!(audit(&i).unwrap().observed_balance_fen,Some(0));i.fee_inventory=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().observed_balance_fen,None);}
    #[test]fn no_transitive_inference(){let mut i=sample();i.links.push(Link{from_event:"ad".into(),to_event:"f1".into(),relation:Relation::Concerns,review:c()});let r=audit(&i).unwrap();assert_eq!(r.direct_links.len(),2);assert!(!r.direct_links.iter().any(|l|l.from_event=="contract"&&l.to_event=="f1"));}
    #[test]fn unreviewed_links_held(){let mut i=sample();i.links[0].review=Confirmation::Unknown;let r=audit(&i).unwrap();assert!(r.direct_links.is_empty());assert_eq!(r.held_links.len(),1);}
    #[test]fn reverse_duplicate_concerns_rejected(){let mut i=sample();i.links.push(Link{from_event:"ad".into(),to_event:"contract".into(),relation:Relation::Concerns,review:c()});assert_eq!(audit(&i),Err(Error::DuplicateLink));}
    #[test]fn decision_is_not_cash(){let mut i=sample();let mut x=e("decision",Kind::Decision,12,"D","worker");x.actual_cash_fen=f(300000);i.events.push(x);assert_eq!(audit(&i),Err(Error::InvalidCash));}
    #[test]fn unknown_date_keeps_refund_unallocated(){let mut i=sample();i.events[4].date=Fact::Unknown;let r=audit(&i).unwrap();assert_eq!(r.observed_balance_fen,None);assert!(r.undated_events.contains(&"r1".into()));}
    #[test]fn source_trace_and_revision_preserved(){let mut i=sample();i.revision=7;let r=audit(&i).unwrap();assert_eq!(r.revision,7);let t=r.traces.iter().find(|x|x.event_id=="r1").unwrap();assert_eq!(t.cash_source.as_deref(),Some("fictional"));assert_eq!(t.canonical_identity.as_deref(),Some("canonical-r1"));assert_eq!(t.allocation_source.as_deref(),Some("fictional"));}
    #[test]fn supersession_cycle_rejected(){let mut i=sample();i.events[3].date=f(d(1));i.links=vec![Link{from_event:"contract".into(),to_event:"ad".into(),relation:Relation::Supersedes,review:c()},Link{from_event:"ad".into(),to_event:"contract".into(),relation:Relation::Supersedes,review:c()}];assert_eq!(audit(&i),Err(Error::InvalidLink));}
    #[test]fn supersession_backward_date_rejected(){let mut i=sample();i.links[0].from_event="ad".into();i.links[0].to_event="contract".into();i.links[0].relation=Relation::Supersedes;assert_eq!(audit(&i),Err(Error::InvalidLink));}
    #[test]fn real_rejected(){let mut i=sample();i.mode=Mode::Real;assert_eq!(audit(&i),Err(Error::RealDisabled));}
}
