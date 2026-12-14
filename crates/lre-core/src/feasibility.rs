//! SHIELD-003: bounded exact time-window feasibility audit.
//! Conditional certificates over externally attested synthetic model inputs.
//! No dispatch, speed advice, legal liability, or physical safety certification.
use crate::shield::Confirmation;
use std::collections::BTreeSet;

pub const MAX_STOPS:usize=12;
pub const MAX_SECONDS:u32=172800;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Bound {
    /// Inclusive seconds; None is unknown, not zero.
    pub lower:Option<u32>,pub upper:Option<u32>,pub review:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Stop {
    pub id:String,
    /// Earliest service start and latest service completion, seconds from batch start.
    pub open:u32,pub close:u32,pub service:Bound,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input {
    pub batch_id:String,pub stops:Vec<Stop>,pub deadline:u32,
    /// Directed matrix: 0=start, 1..=n=stops, n+1=required end.
    /// Bounds must cover all allowed ways to move between these nodes.
    pub travel:Vec<Vec<Bound>>,
    /// Confirms workload, start/end, windows, one serial worker and all admissible
    /// orders represented; lower bounds are universal under the audited conditions.
    pub lower_model_review:Confirmation,
    /// Confirms upper bounds can hold jointly and all required safety/rest,
    /// existing workload and other obligations are represented for this witness.
    pub upper_model_review:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {InvalidBatch,TooManyStops,InvalidWindow(String),DuplicateStop(String),
    InvalidMatrix,InvalidBound,Overflow}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Decision {ConditionallyInfeasible,ConditionallyFeasible,Undetermined}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Issue {LowerModelUnconfirmed,UpperModelUnconfirmed,MissingLowerBound,
    MissingUpperBound,NoLowerWindowSchedule,NoUpperWitness,DeadlineBetweenBounds}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Visit {pub stop_id:String,pub start:u64,pub finish:u64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Witness {pub visits:Vec<Visit>,pub end_at:u64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report {
    pub batch_id:String,pub decision:Decision,pub issues:Vec<Issue>,
    /// Earliest optimistic finish respecting per-stop windows, ignoring batch deadline.
    /// None may mean unknown inputs or no optimistic schedule; issues distinguish.
    pub lower_finish:Option<u64>,
    /// Best found conservative witness respecting per-stop windows, regardless of batch deadline.
    pub upper_witness:Option<Witness>,
    /// Only global deadline changes; fixed per-stop deadlines remain unchanged.
    pub necessary_deadline_extension:Option<u64>,
    pub sufficient_deadline_extension:Option<u64>,
    pub lower_states:usize,pub upper_states:usize,
}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if !source.trim().is_empty())}
fn bound(b:&Bound,upper:bool)->Option<u64>{
    if !confirmed(&b.review){return None;}
    (if upper{b.upper}else{b.lower}).map(u64::from)
}
fn validate(b:&Bound)->Result<(),Error>{
    if b.lower.is_some_and(|v|v>MAX_SECONDS)||b.upper.is_some_and(|v|v>MAX_SECONDS)
        ||matches!((b.lower,b.upper),(Some(l),Some(u)) if l>u){Err(Error::InvalidBound)}else{Ok(())}
}
fn relevant(n:usize,a:usize,b:usize)->bool{
    a!=b && a<=n && b>0 && b<=n+1 && !(a==0&&b==n+1)
}
fn plus(a:u64,b:u64)->Result<u64,Error>{a.checked_add(b).ok_or(Error::Overflow)}
#[derive(Clone,Copy)]
struct Cell{finish:u64,prev:Option<usize>,start:u64}
/// Earliest-finish dominance: with static durations, waiting permitted, and
/// only windows/serial visits, an earlier arrival at (mask,last) never hurts.
fn solve(i:&Input,upper:bool)->Result<(Option<Witness>,usize),Error>{
    let n=i.stops.len();let size=1usize<<n;
    let mut dp=vec![None::<Cell>;size*n];
    let visit=|at:u64,j:usize|->Result<Option<(u64,u64)>,Error>{
        let s=&i.stops[j];
        let Some(service)=bound(&s.service,upper) else{return Ok(None);};
        let start=at.max(u64::from(s.open));let finish=plus(start,service)?;
        Ok((finish<=u64::from(s.close)).then_some((start,finish)))
    };
    for j in 0..n{
        if let Some(t)=bound(&i.travel[0][j+1],upper){
            if let Some((start,finish))=visit(t,j)?{dp[(1<<j)*n+j]=Some(Cell{finish,prev:None,start});}
        }
    }
    for mask in 1..size{
        for last in 0..n{
            let Some(c)=dp[mask*n+last] else{continue;};
            for j in 0..n{
                if mask&(1<<j)!=0{continue;}
                let Some(t)=bound(&i.travel[last+1][j+1],upper) else{continue;};
                if let Some((start,finish))=visit(plus(c.finish,t)?,j)?{
                    let idx=(mask|(1<<j))*n+j;
                    if dp[idx].is_none_or(|old|finish<old.finish){
                        dp[idx]=Some(Cell{finish,prev:Some(last),start});
                    }
                }
            }
        }
    }
    let states=dp.iter().filter(|c|c.is_some()).count();
    let full=size-1;let mut best=None::<(u64,usize)>;
    for j in 0..n{
        if let (Some(c),Some(t))=(dp[full*n+j],bound(&i.travel[j+1][n+1],upper)){
            let end=plus(c.finish,t)?;
            if best.is_none_or(|(old,_)|end<old){best=Some((end,j));}
        }
    }
    let Some((end_at,mut last))=best else{return Ok((None,states));};
    let mut mask=full;let mut visits=Vec::with_capacity(n);
    loop{
        // Every predecessor was stored by a strictly smaller subset.
        let c=dp[mask*n+last].expect("reachable DP predecessor");
        visits.push(Visit{stop_id:i.stops[last].id.clone(),start:c.start,finish:c.finish});
        mask^=1<<last;
        match c.prev{Some(p)=>last=p,None=>break}
    }
    visits.reverse();Ok((Some(Witness{visits,end_at}),states))
}
pub fn audit(i:&Input)->Result<Report,Error>{
    let n=i.stops.len();
    if i.batch_id.trim().is_empty()||n==0||i.deadline>MAX_SECONDS{return Err(Error::InvalidBatch);}
    if n>MAX_STOPS{return Err(Error::TooManyStops);}
    if i.travel.len()!=n+2||i.travel.iter().any(|row|row.len()!=n+2){return Err(Error::InvalidMatrix);}
    let mut ids=BTreeSet::new();
    for s in &i.stops{
        if s.id.trim().is_empty()||s.open>s.close||s.close>MAX_SECONDS{return Err(Error::InvalidWindow(s.id.clone()));}
        if !ids.insert(s.id.as_str()){return Err(Error::DuplicateStop(s.id.clone()));}
        validate(&s.service)?;
    }
    for row in &i.travel{for b in row{validate(b)?;}}
    let known=|upper|i.stops.iter().all(|s|bound(&s.service,upper).is_some())
        &&(0..n+2).all(|a|(0..n+2).all(|b|!relevant(n,a,b)||bound(&i.travel[a][b],upper).is_some()));
    let lower_complete=known(false);let upper_complete=known(true);
    let lower_ready=confirmed(&i.lower_model_review)&&lower_complete;
    let upper_ready=confirmed(&i.upper_model_review)&&confirmed(&i.lower_model_review);
    let mut issues=Vec::new();
    if !confirmed(&i.lower_model_review){issues.push(Issue::LowerModelUnconfirmed);}
    if !confirmed(&i.upper_model_review){issues.push(Issue::UpperModelUnconfirmed);}
    if !lower_complete{issues.push(Issue::MissingLowerBound);}
    if !upper_complete{issues.push(Issue::MissingUpperBound);}
    let (lo,lower_states)=if lower_ready{solve(i,false)?}else{(None,0)};
    // Missing upper edges are excluded, not assumed impossible in reality.
    // A complete witness using known upper bounds remains valid.
    let (hi,upper_states)=if upper_ready{solve(i,true)?}else{(None,0)};
    if lower_ready&&lo.is_none(){issues.push(Issue::NoLowerWindowSchedule);}
    if upper_ready&&hi.is_none(){issues.push(Issue::NoUpperWitness);}
    let deadline=u64::from(i.deadline);
    let lower_finish=lo.as_ref().map(|w|w.end_at);
    let impossible=lower_ready&&lower_finish.is_none_or(|t|t>deadline);
    let possible=hi.as_ref().is_some_and(|w|w.end_at<=deadline);
    let decision=if impossible{Decision::ConditionallyInfeasible}
        else if possible{Decision::ConditionallyFeasible}else{Decision::Undetermined};
    if lower_finish.is_some_and(|t|t<=deadline)&&hi.as_ref().is_some_and(|w|w.end_at>deadline){
        issues.push(Issue::DeadlineBetweenBounds);
    }
    Ok(Report{batch_id:i.batch_id.clone(),decision,issues,lower_finish,
        necessary_deadline_extension:lower_finish.map(|t|t.saturating_sub(deadline)),
        sufficient_deadline_extension:hi.as_ref().map(|w|w.end_at.saturating_sub(deadline)),
        upper_witness:hi,lower_states,upper_states})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic-reviewed".into()}}
    fn b(l:u32,u:u32)->Bound{Bound{lower:Some(l),upper:Some(u),review:c()}}
    fn sample()->Input{Input{batch_id:"batch".into(),deadline:3600,
        stops:(0..3).map(|j|Stop{id:format!("s{j}"),open:0,close:10000,service:b(900,1200)}).collect(),
        travel:vec![vec![b(300,450);5];5],lower_model_review:c(),upper_model_review:c()}}
    #[test]fn impossible_even_optimistic(){let mut i=sample();i.deadline=3600;let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::ConditionallyInfeasible);assert_eq!(r.lower_finish,Some(3900));assert_eq!(r.necessary_deadline_extension,Some(300));}
    #[test]fn feasible_upper_witness(){let mut i=sample();i.deadline=5400;let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::ConditionallyFeasible);assert_eq!(r.upper_witness.unwrap().end_at,5400);}
    #[test]fn interval_ambiguity(){let mut i=sample();i.deadline=4800;let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::Undetermined);assert_eq!(r.necessary_deadline_extension,Some(0));assert_eq!(r.sufficient_deadline_extension,Some(600));}
    #[test]fn exact_deadline_is_allowed(){let mut i=sample();i.deadline=3900;for s in &mut i.stops{s.service=b(900,900);}i.travel=vec![vec![b(300,300);5];5];assert_eq!(audit(&i).unwrap().decision,Decision::ConditionallyFeasible);}
    #[test]fn window_order_requires_search(){let mut i=sample();i.deadline=10000;i.stops[2].close=1800;let r=audit(&i).unwrap();assert_eq!(r.upper_witness.unwrap().visits[0].stop_id,"s2");}
    #[test]fn local_window_infeasible_even_long_batch(){let mut i=sample();i.deadline=10000;i.stops[0].close=100;let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::ConditionallyInfeasible);assert_eq!(r.necessary_deadline_extension,None);assert!(r.issues.contains(&Issue::NoLowerWindowSchedule));}
    #[test]fn waiting_is_counted(){let mut i=sample();i.stops.truncate(1);i.travel=vec![vec![b(300,300);3];3];i.stops[0].open=2000;i.stops[0].service=b(900,900);i.deadline=3200;let r=audit(&i).unwrap();let w=r.upper_witness.unwrap();assert_eq!(w.visits[0].start,2000);assert_eq!(w.end_at,3200);}
    #[test]fn directed_costs_not_symmetric(){let mut i=sample();i.deadline=10000;i.travel[0][1]=b(5000,5000);let w=audit(&i).unwrap().upper_witness.unwrap();assert_ne!(w.visits[0].stop_id,"s0");}
    #[test]fn required_end_leg_counts(){let mut i=sample();for j in 1..=3{i.travel[j][4]=b(1800,1800);}let r=audit(&i).unwrap();assert_eq!(r.lower_finish,Some(5400));}
    #[test]fn missing_lower_never_proves_impossible(){let mut i=sample();i.travel[0][1].lower=None;i.upper_model_review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().decision,Decision::Undetermined);}
    #[test]fn missing_upper_never_proves_impossible(){let mut i=sample();i.deadline=5400;for j in 1..=3{i.travel[0][j].upper=None;}let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::Undetermined);assert!(r.issues.contains(&Issue::NoUpperWitness));}
    #[test]fn partial_upper_can_witness(){let mut i=sample();i.deadline=5400;i.travel[0][1].upper=None;assert_eq!(audit(&i).unwrap().decision,Decision::ConditionallyFeasible);}
    #[test]fn lower_model_unconfirmed_blocks_both(){let mut i=sample();i.deadline=10000;i.lower_model_review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().decision,Decision::Undetermined);}
    #[test]fn upper_model_unconfirmed_not_feasible(){let mut i=sample();i.deadline=10000;i.upper_model_review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().decision,Decision::Undetermined);}
    #[test]fn no_upper_review_still_lower_proof(){let mut i=sample();i.upper_model_review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().decision,Decision::ConditionallyInfeasible);}
    #[test]fn unreviewed_duration_is_unknown(){let mut i=sample();i.stops[0].service.review=Confirmation::Unknown;assert_eq!(audit(&i).unwrap().decision,Decision::Undetermined);}
    #[test]fn blank_review_source_not_confirmed(){let mut i=sample();i.lower_model_review=Confirmation::Confirmed{source:" ".into()};assert_eq!(audit(&i).unwrap().decision,Decision::Undetermined);}
    #[test]fn contradictory_bounds_rejected(){let mut i=sample();i.stops[0].service=b(1000,999);assert_eq!(audit(&i),Err(Error::InvalidBound));}
    #[test]fn empty_not_clearance(){let mut i=sample();i.stops.clear();assert_eq!(audit(&i),Err(Error::InvalidBatch));}
    #[test]fn oversized_rejected_before_allocation(){let mut i=sample();i.stops=vec![i.stops[0].clone();13];assert_eq!(audit(&i),Err(Error::TooManyStops));}
    #[test]fn invalid_matrix(){let mut i=sample();i.travel.pop();assert_eq!(audit(&i),Err(Error::InvalidMatrix));}
    #[test]fn duplicate_stops(){let mut i=sample();i.stops[1].id=i.stops[0].id.clone();assert_eq!(audit(&i),Err(Error::DuplicateStop("s0".into())));}
    #[test]fn invalid_window(){let mut i=sample();i.stops[0].open=10001;assert_eq!(audit(&i),Err(Error::InvalidWindow("s0".into())));}
    #[test]fn zero_duration_requires_review(){let mut i=sample();i.travel=vec![vec![b(0,0);5];5];for s in &mut i.stops{s.service=b(0,0);}i.deadline=0;assert_eq!(audit(&i).unwrap().decision,Decision::ConditionallyFeasible);}
    #[test]fn upper_window_failure_not_lower_proof(){let mut i=sample();i.deadline=10000;i.stops[0].close=1200;let r=audit(&i).unwrap();assert_eq!(r.decision,Decision::Undetermined);assert!(r.lower_finish.is_some());assert!(r.upper_witness.is_none());}
    #[test]fn witness_matches_windows_and_unique_visits(){let mut i=sample();i.deadline=10000;i.stops[1].open=2000;let w=audit(&i).unwrap().upper_witness.unwrap();let mut time=0;let mut last=0;let mut seen=BTreeSet::new();for v in &w.visits{let j=i.stops.iter().position(|s|s.id==v.stop_id).unwrap();assert!(seen.insert(j));assert!(v.start>=time+u64::from(i.travel[last][j+1].upper.unwrap()));assert!(v.start>=u64::from(i.stops[j].open));assert_eq!(v.finish-v.start,u64::from(i.stops[j].service.upper.unwrap()));assert!(v.finish<=u64::from(i.stops[j].close));time=v.finish;last=j+1;}assert_eq!(seen.len(),3);assert_eq!(w.end_at,time+u64::from(i.travel[last][4].upper.unwrap()));}
    // Independent exhaustive permutation oracle for small synthetic models.
    fn brute(i:&Input,upper:bool,mask:usize,last:usize,time:u64)->Option<u64>{
        let n=i.stops.len();if mask==(1<<n)-1{return bound(&i.travel[last][n+1],upper).map(|t|time+t);}
        (0..n).filter(|j|mask&(1<<j)==0).filter_map(|j|{
            let t=bound(&i.travel[last][j+1],upper)?;let s=&i.stops[j];
            let end=(time+t).max(u64::from(s.open))+bound(&s.service,upper)?;
            if end>u64::from(s.close){None}else{brute(i,upper,mask|(1<<j),j+1,end)}
        }).min()
    }
    #[test]fn exact_dp_matches_exhaustive_oracle(){
        for seed in 0..64u32{let mut i=sample();i.deadline=10000;
            for (j,s) in i.stops.iter_mut().enumerate(){let k=j as u32;s.open=(seed*31+k*83)%1500;s.close=s.open+700+(seed*71+k*107)%4000;s.service=b(100+(seed+k*11)%400,600+(seed+k*13)%500);}
            for a in 0..5{for z in 0..5{let k=(a*17+z*29) as u32;i.travel[a][z]=b((seed*13+k)%500,500+(seed*19+k)%600);}}
            let r=audit(&i).unwrap();assert_eq!(r.lower_finish,brute(&i,false,0,0,0));assert_eq!(r.upper_witness.map(|w|w.end_at),brute(&i,true,0,0,0));
        }
    }
    #[test]fn max_stops_exact_state_space(){let mut i=sample();i.stops=(0..MAX_STOPS).map(|j|Stop{id:format!("s{j}"),open:0,close:10000,service:b(1,1)}).collect();i.travel=vec![vec![b(1,1);MAX_STOPS+2];MAX_STOPS+2];i.deadline=25;let r=audit(&i).unwrap();assert_eq!(r.lower_finish,Some(25));assert_eq!(r.decision,Decision::ConditionallyFeasible);assert_eq!(r.lower_states,MAX_STOPS*(1<<(MAX_STOPS-1)));}
}
