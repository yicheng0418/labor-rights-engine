//! EXPOSE-004: fixed synthetic cohort, descriptive patterns, no publication or real identity resolution.
use crate::{cohort::{Mode,MIN_COHORT,MIN_CELL},expose as e,expose_graph as g,remedy as r,procedure::Date,shield::Confirmation};
use std::collections::BTreeSet;
pub const MAX_ROWS:usize=1024;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Frame{pub start:Date,pub end:Date,pub as_of:Date}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Context{pub revision:u32,pub binding:Confirmation,pub input:e::Input}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Row{
    /// One independently selected fee per participant. Local identifiers, not verified identities.
    pub participant_key:String,pub consent:Confirmation,pub withdrawn:bool,
    pub identity_and_selection:Confirmation,pub remedy:r::Input,pub context:Option<Context>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{pub mode:Mode,pub frame:Frame,pub frame_review:Confirmation,pub rows:Vec<Row>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,InvalidFrame,Limit,InvalidKey,DuplicateParticipant,DuplicateCase,DuplicateCashEvent,DuplicateProcedureEvent,DuplicateProcedureTrack,
    UnresolvedIdentity,ScopeMismatch,ContextMismatch,Remedy(r::Error),Context(e::Error),Overflow}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Hold{UnconfirmedFrame,SmallCohort,SmallCell,NoKnown,Concentrated}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Output<T>{Held(Hold),Available(T)}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum State{Yes,No,Unknown}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Rate{pub yes:u32,pub no:u32,pub unknown:u32,pub known_only:(u32,u32),pub lower:(u32,u32),pub upper:(u32,u32)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AmountRate{pub known:u32,pub unknown:u32,pub matched_fen:i64,pub target_fen:i64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Aggregate{
    pub participants:u32,
    pub recruiter_recipient_different:Output<Rate>,
    pub base_below_promise:Output<Rate>,
    pub authorization_absent:Output<Rate>,
    pub service_not_delivered:Output<Rate>,
    pub joint_base_and_service:Output<Rate>,
    pub multiple_reviewed_routes:Output<Rate>,
    pub positive_observed_balance:Output<Rate>,
    pub target_met:Output<Rate>,
    pub closed_route_and_target_unmet:Output<Rate>,
    pub amount_fulfillment:Output<AmountRate>,
    pub public_release_authorized:bool,
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if token(source))}
fn get<T>(f:&e::Fact<T>)->Option<&T>{match f{e::Fact::Reviewed{value,source} if token(source)=>Some(value),_=>None}}
fn state(v:Option<bool>)->State{match v{Some(true)=>State::Yes,Some(false)=>State::No,None=>State::Unknown}}
fn and(a:State,b:State)->State{match(a,b){(State::No,_)|(_,State::No)=>State::No,(State::Yes,State::Yes)=>State::Yes,_=>State::Unknown}}
fn small(n:u32)->bool{n>0&&n<MIN_CELL as u32}
fn rate(v:impl Iterator<Item=State>)->Output<Rate>{
    let(mut y,mut n,mut u)=(0u32,0u32,0u32);
    for s in v{match s{State::Yes=>y+=1,State::No=>n+=1,State::Unknown=>u+=1}}
    if y+n==0{return Output::Held(Hold::NoKnown);}
    if y+n<MIN_COHORT as u32{return Output::Held(Hold::SmallCohort);}
    // Zero outcome cells also held; threshold alone does not establish anonymity.
    if y<MIN_CELL as u32||n<MIN_CELL as u32||small(u){return Output::Held(Hold::SmallCell);}
    Output::Available(Rate{yes:y,no:n,unknown:u,known_only:(y,y+n),lower:(y,y+n+u),upper:(y+u,y+n+u)})
}
#[derive(Debug)]
struct Measures{party:State,base:State,auth:State,service:State,routes:State,balance:State,met:State,closed_unmet:State,amount:Option<(i64,i64)>}
fn amount_rate(v:&[Measures])->Result<Output<AmountRate>,Error>{
    let known:Vec<_>=v.iter().filter_map(|m|m.amount).collect();
    let n=known.len() as u32;let u=v.len() as u32-n;
    if n==0{return Ok(Output::Held(Hold::NoKnown));}
    if n<MIN_COHORT as u32{return Ok(Output::Held(Hold::SmallCohort));}
    let positive=known.iter().filter(|(r,_)|*r>0).count() as u32;
    let unmet=known.iter().filter(|(r,t)|r<t).count() as u32;
    // Do not publish exact sums for rare positive/refund-gap contributions.
    if small(u)||positive<MIN_CELL as u32||unmet<MIN_CELL as u32{return Ok(Output::Held(Hold::SmallCell));}
    let mut paid=0i64;let mut target=0i64;
    for &(r,t) in &known{paid=paid.checked_add(r).ok_or(Error::Overflow)?;target=target.checked_add(t).ok_or(Error::Overflow)?;}
    // Simple dominance guard on target, paid, and remaining contributions. Internal only.
    let gap=target-paid;
    if known.iter().any(|&(r,t)| i128::from(t)*5>i128::from(target)||
        i128::from(r)*5>i128::from(paid)||i128::from(t-r)*5>i128::from(gap)){
        return Ok(Output::Held(Hold::Concentrated));
    }
    Ok(Output::Available(AmountRate{known:n,unknown:u,matched_fen:paid,target_fen:target}))
}
pub fn summarize(i:&Input)->Result<Output<Aggregate>,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
    if i.frame.start>i.frame.end||i.frame.end>i.frame.as_of{return Err(Error::InvalidFrame);}
    if i.rows.len()>MAX_ROWS{return Err(Error::Limit);}
    if !confirmed(&i.frame_review){return Ok(Output::Held(Hold::UnconfirmedFrame));}
    let mut people=BTreeSet::new();let mut cases=BTreeSet::new();let mut cash=BTreeSet::new();let mut funding=BTreeSet::new();let mut procedure=BTreeSet::new();let mut track_keys=BTreeSet::new();
    let mut measures=vec![];
    for row in &i.rows{
        if !token(&row.participant_key){return Err(Error::InvalidKey);}
        // Reject duplicate roster entries even when withdrawn, so an older consent cannot win.
        if !people.insert(row.participant_key.as_str()){return Err(Error::DuplicateParticipant);}
        if row.withdrawn||!confirmed(&row.consent){continue;}
        if !confirmed(&row.identity_and_selection){return Err(Error::UnresolvedIdentity);}
        let ri=&row.remedy;let graph=&ri.graph;
        if graph.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        if graph.as_of!=i.frame.as_of{return Err(Error::ScopeMismatch);}
        if !cases.insert(graph.case_id.as_str()){return Err(Error::DuplicateCase);}
        if !funding.insert(graph.funding_party.as_str()){return Err(Error::DuplicateParticipant);}
        // One fee per graph for v1; do not silently select a subset of multiple payments.
        if graph.events.iter().filter(|x|x.kind==g::Kind::Fee).count()!=1{return Err(Error::ScopeMismatch);}
        let fee=graph.events.iter().find(|x|x.id==ri.fee_id&&x.kind==g::Kind::Fee).ok_or(Error::ScopeMismatch)?;
        let date=get(&fee.date).ok_or(Error::UnresolvedIdentity)?;
        if *date<i.frame.start||*date>i.frame.end{return Err(Error::ScopeMismatch);}
        if get(&fee.identity).is_none(){return Err(Error::UnresolvedIdentity);}
        // Known canonical cash identities must be globally distinct. Unknown refund identity
        // remains unknown in remedy; cannot contribute to complete cash metrics.
        for x in graph.events.iter().filter(|x|matches!(x.kind,g::Kind::Fee|g::Kind::Refund)){
            if let Some(k)=get(&x.identity){
                if !token(k){return Err(Error::InvalidKey);}
                if !cash.insert(k.as_str()){return Err(Error::DuplicateCashEvent);}
            }
        }
        // Shared procedural decisions (e.g. collective cases) need a separate allocation model.
        // Do not treat the same canonical procedural record as independent across cases.
        for x in graph.events.iter().filter(|x|matches!(x.kind,g::Kind::Complaint|g::Kind::Decision|g::Kind::Execution)){
            if let Some(k)=get(&x.identity){if !token(k){return Err(Error::InvalidKey);}if !procedure.insert(k.as_str()){return Err(Error::DuplicateProcedureEvent);}}
        }
        for t in &ri.tracks{if let Some(k)=get(&t.canonical_id){if !token(k){return Err(Error::InvalidKey);}if !track_keys.insert(k.as_str()){return Err(Error::DuplicateProcedureTrack);}}}
        let rr=r::audit(ri).map_err(Error::Remedy)?;
        let(mut party,mut base,mut auth,mut service)=(State::Unknown,State::Unknown,State::Unknown,State::Unknown);
        if let Some(ctx)=&row.context{
            if confirmed(&ctx.binding){
                let a=&ctx.input;
                if ctx.revision!=graph.revision||a.case_id!=graph.case_id||a.mode!=Mode::Synthetic||
                    a.start!=graph.start||a.as_of!=graph.as_of{return Err(Error::ContextMismatch);}
                let p=get(&a.fee).ok_or(Error::ContextMismatch)?;
                let parties=get(&fee.parties).ok_or(Error::ContextMismatch)?;
                if p.id!=fee.id||p.date!=*date||p.recipient!=parties.to||parties.from!=graph.funding_party||
                    get(&fee.actual_cash_fen)!=Some(&p.amount_fen)||get(&a.subjects.fee_recipient)!=Some(&p.recipient){
                    return Err(Error::ContextMismatch);
                }
                let ar=e::audit(a).map_err(Error::Context)?;
                party=state(get(&a.subjects.recruiter).map(|v|v!=&p.recipient));
                base=state(ar.monthly_base_difference_fen.map(|d|d>0));
                auth=state(get(&a.recruitment_authorized).map(|v|!*v));
                service=state(get(&a.service_delivered).map(|v|!*v));
            }
        }
        let proc_complete=!rr.issues.contains(&r::Issue::ProcedureCoverageIncomplete);
        let routes=if proc_complete{state(Some(rr.tracks.iter().filter(|t|!t.reviewed_events.is_empty()).count()>=2))}
            else{State::Unknown};
        let closed=if rr.tracks.iter().any(|t|t.current==Some(r::Stage::Closed)){State::Yes}
            else if proc_complete&&rr.tracks.iter().all(|t|t.current.is_some()){State::No}else{State::Unknown};
        let met=match rr.progress{r::Progress::Met=>State::Yes,r::Progress::NoReceipt|r::Progress::Partial=>State::No,_=>State::Unknown};
        let unmet=match met{State::Yes=>State::No,State::No=>State::Yes,State::Unknown=>State::Unknown};
        let amount=match rr.progress{r::Progress::Met|r::Progress::Partial|r::Progress::NoReceipt=>
            rr.matched_to_target_fen.zip(rr.reviewed_cumulative_target_fen),_=>None};
        measures.push(Measures{party,base,auth,service,routes,balance:state(rr.observed_unreturned_fen.map(|x|x>0)),
            met,closed_unmet:and(closed,unmet),amount});
    }
    if measures.len()<MIN_COHORT{return Ok(Output::Held(Hold::SmallCohort));}
    let m=&measures;
    Ok(Output::Available(Aggregate{participants:m.len() as u32,
        recruiter_recipient_different:rate(m.iter().map(|x|x.party)),
        base_below_promise:rate(m.iter().map(|x|x.base)),
        authorization_absent:rate(m.iter().map(|x|x.auth)),
        service_not_delivered:rate(m.iter().map(|x|x.service)),
        joint_base_and_service:rate(m.iter().map(|x|and(x.base,x.service))),
        multiple_reviewed_routes:rate(m.iter().map(|x|x.routes)),
        positive_observed_balance:rate(m.iter().map(|x|x.balance)),
        target_met:rate(m.iter().map(|x|x.met)),
        closed_route_and_target_unmet:rate(m.iter().map(|x|x.closed_unmet)),
        amount_fulfillment:amount_rate(m)?,public_release_authorized:false}))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"fixture".into()}}
    fn f<T>(value:T)->e::Fact<T>{e::Fact::Reviewed{value,source:"fixture".into()}}
    fn event(id:&str,j:usize,k:g::Kind,day:u8,from:&str,to:&str)->g::Event{g::Event{id:id.into(),kind:k,identity:f(format!("event-{j}-{id}")),date:f(d(day)),parties:f(g::Parties{from:from.into(),to:to.into()}),actual_cash_fen:e::Fact::Unknown,refund_of:e::Fact::Unknown}}
    fn row(j:usize)->Row{
        let worker=format!("worker-{j}");let case_id=format!("case-{j}");
        let mut fee=event("fee",j,g::Kind::Fee,1,&worker,"B");fee.actual_cash_fen=f(2000000);
        let mut refund=event("refund",j,g::Kind::Refund,12,"B",&worker);refund.actual_cash_fen=f(if j%2==0{1500000}else{300000});refund.refund_of=f("fee".into());
        let mut tracks=vec![r::Track{id:"t".into(),canonical_id:f(format!("track-{j}")),channel:r::Channel::Civil,
            milestones:vec![r::Milestone{event_id:"decision".into(),stage:r::Stage::Decision,membership:c()}],current:f(r::Stage::Decision),current_event_id:Some("decision".into())}];
        let mut events=vec![fee,refund,event("decision",j,g::Kind::Decision,10,"C",&worker)];
        let mut links=vec![g::Link{from_event:"decision".into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:c()}];
        if j%2==1{
            events.push(event("close",j,g::Kind::Decision,13,"C",&worker));links.push(g::Link{from_event:"close".into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:c()});
            tracks[0].milestones.push(r::Milestone{event_id:"close".into(),stage:r::Stage::Closed,membership:c()});tracks[0].current=f(r::Stage::Closed);tracks[0].current_event_id=Some("close".into());
        }
        let salary=|fen|e::MonthlyBase{fen,basis:e::Basis::Gross,standard_minutes:9600};
        let context=e::Input{mode:Mode::Synthetic,case_id:case_id.clone(),start:d(1),as_of:d(15),
            subjects:e::Subjects{recruiter:f(if j%2==0{"A".into()}else{"B".into()}),fee_recipient:f("B".into()),contract_party:e::Fact::Unknown,actual_employer:e::Fact::Unknown},
            fee:f(e::Payment{id:"fee".into(),recipient:"B".into(),amount_fen:2000000,date:d(1)}),
            refunds:vec![],refund_inventory:Confirmation::Unknown,promised_base:f(salary(800000)),contract_base:f(salary(if j%2==0{400000}else{800000})),comparable_terms:c(),
            service_delivered:f(j%2==1),recruitment_authorized:f(j%2==1)};
        Row{participant_key:worker.clone(),consent:c(),withdrawn:false,identity_and_selection:c(),
            remedy:r::Input{graph:g::Input{mode:Mode::Synthetic,case_id,revision:1,funding_party:worker,start:d(1),as_of:d(15),events,links,fee_inventory:c(),refund_inventory:c()},
                fee_id:"fee".into(),tracks,handoffs:vec![],track_inventory:c(),target:f(r::Target{decision_event_id:"decision".into(),cumulative_refund_fen:1500000,current_effect:c(),cumulative_same_basis:c()})},
            context:Some(Context{revision:1,binding:c(),input:context})}
    }
    fn sample(n:usize)->Input{Input{mode:Mode::Synthetic,frame:Frame{start:d(1),end:d(7),as_of:d(15)},frame_review:c(),rows:(0..n).map(row).collect()}}
    fn agg(i:&Input)->Aggregate{match summarize(i).unwrap(){Output::Available(v)=>v,_=>panic!("held")}}
    fn value(v:Output<Rate>)->Rate{match v{Output::Available(v)=>v,_=>panic!("held")}}
    #[test]fn known_patterns_and_outcomes(){let a=agg(&sample(30));assert_eq!(value(a.base_below_promise).known_only,(15,30));assert_eq!(value(a.joint_base_and_service).yes,15);assert_eq!(value(a.target_met).yes,15);assert_eq!(value(a.closed_route_and_target_unmet).yes,15);assert!(!a.public_release_authorized);}
    #[test]fn amount_weighted_distinct_from_case_rate(){let a=agg(&sample(30));assert_eq!(a.amount_fulfillment,Output::Available(AmountRate{known:30,unknown:0,matched_fen:27000000,target_fen:45000000}));}
    #[test]fn unknown_bounds(){let mut i=sample(30);for row in &mut i.rows[..10]{row.context=None;}let a=agg(&i);let r=value(a.base_below_promise);assert_eq!((r.yes,r.no,r.unknown),(10,10,10));assert_eq!(r.lower,(10,30));assert_eq!(r.upper,(20,30));}
    #[test]fn consent_and_withdrawal_excluded_before_payload(){let mut i=sample(32);i.rows[30].withdrawn=true;i.rows[30].remedy.graph.mode=Mode::Real;i.rows[31].consent=Confirmation::Unknown;assert_eq!(agg(&i).participants,30);}
    #[test]fn withdrawal_duplicate_fails_closed(){let mut i=sample(30);let mut x=i.rows[0].clone();x.withdrawn=true;i.rows.push(x);assert_eq!(summarize(&i),Err(Error::DuplicateParticipant));}
    #[test]fn duplicate_case(){let mut i=sample(30);i.rows[1].remedy.graph.case_id=i.rows[0].remedy.graph.case_id.clone();assert_eq!(summarize(&i),Err(Error::DuplicateCase));}
    #[test]fn same_funding_party_not_two_people(){let mut i=sample(30);i.rows[1].remedy.graph.funding_party=i.rows[0].remedy.graph.funding_party.clone();assert_eq!(summarize(&i),Err(Error::DuplicateParticipant));}
    #[test]fn duplicate_cash_across_cases(){let mut i=sample(30);i.rows[1].remedy.graph.events[1].identity=i.rows[0].remedy.graph.events[1].identity.clone();assert_eq!(summarize(&i),Err(Error::DuplicateCashEvent));}
    #[test]fn missing_identity_not_silent_drop(){let mut i=sample(30);i.rows[0].identity_and_selection=Confirmation::Unknown;assert_eq!(summarize(&i),Err(Error::UnresolvedIdentity));}
    #[test]fn mismatched_context_rejected(){let mut i=sample(30);i.rows[0].context.as_mut().unwrap().revision=2;assert_eq!(summarize(&i),Err(Error::ContextMismatch));}
    #[test]fn wrong_fee_in_context_rejected(){let mut i=sample(30);if let e::Fact::Reviewed{value,..}=&mut i.rows[0].context.as_mut().unwrap().input.fee{value.amount_fen+=1;}assert_eq!(summarize(&i),Err(Error::ContextMismatch));}
    #[test]fn small_cohort_held(){assert_eq!(summarize(&sample(19)),Ok(Output::Held(Hold::SmallCohort)));}
    #[test]fn small_unknown_cell_held(){let mut i=sample(30);i.rows[0].context=None;assert_eq!(agg(&i).base_below_promise,Output::Held(Hold::SmallCell));}
    #[test]fn zero_outcome_cell_held(){assert_eq!(agg(&sample(30)).multiple_reviewed_routes,Output::Held(Hold::SmallCell));}
    #[test]fn unknown_target_not_failure(){let mut i=sample(30);for x in &mut i.rows[..10]{x.remedy.target=e::Fact::Unknown;}let r=value(agg(&i).target_met);assert_eq!((r.yes,r.no,r.unknown),(10,10,10));}
    #[test]fn unknown_cash_not_zero(){let mut i=sample(30);for x in &mut i.rows[..10]{x.remedy.graph.refund_inventory=Confirmation::Unknown;}let a=agg(&i);assert_eq!(value(a.target_met).unknown,10);assert!(matches!(a.amount_fulfillment,Output::Available(AmountRate{known:20,unknown:10,..})));}
    #[test]fn concentrated_amount_held(){let mut m:Vec<_>=(0..30).map(|_|Measures{party:State::Unknown,base:State::Unknown,auth:State::Unknown,service:State::Unknown,routes:State::Unknown,balance:State::Unknown,met:State::Unknown,closed_unmet:State::Unknown,amount:Some((10,20))}).collect();m[0].amount=Some((10000,20000));assert_eq!(amount_rate(&m),Ok(Output::Held(Hold::Concentrated)));}
    #[test]fn common_observation_date_required(){let mut i=sample(30);i.rows[0].remedy.graph.as_of=d(14);assert_eq!(summarize(&i),Err(Error::ScopeMismatch));}
    #[test]fn duplicate_procedure_event_across_cases(){let mut i=sample(30);i.rows[1].remedy.graph.events[2].identity=i.rows[0].remedy.graph.events[2].identity.clone();assert_eq!(summarize(&i),Err(Error::DuplicateProcedureEvent));}
    #[test]fn duplicate_procedure_track_across_cases(){let mut i=sample(30);i.rows[1].remedy.tracks[0].canonical_id=i.rows[0].remedy.tracks[0].canonical_id.clone();assert_eq!(summarize(&i),Err(Error::DuplicateProcedureTrack));}
    #[test]fn unbound_context_stays_unknown(){let mut i=sample(30);for x in &mut i.rows[..10]{x.context.as_mut().unwrap().binding=Confirmation::Unknown;}assert_eq!(value(agg(&i).base_below_promise).unknown,10);}
    #[test]fn positive_balance_not_target_failure(){let a=agg(&sample(30));assert_eq!(value(a.target_met).yes,15);assert_eq!(a.positive_observed_balance,Output::Held(Hold::SmallCell));}
    #[test]fn real_and_unconfirmed_frame(){let mut i=sample(30);i.frame_review=Confirmation::Unknown;assert_eq!(summarize(&i),Ok(Output::Held(Hold::UnconfirmedFrame)));i.mode=Mode::Real;assert_eq!(summarize(&i),Err(Error::RealDisabled));}
    #[test]fn conjunction_not_false_when_only_unknown(){assert_eq!(and(State::Yes,State::Unknown),State::Unknown);assert_eq!(and(State::No,State::Unknown),State::No);}
}
