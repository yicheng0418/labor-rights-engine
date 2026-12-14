//! SHIELD-004: synthetic-only cohort statistics, NOT anonymization or publication.
//! One worker-period contributes once. No individual rankings, causal claims or legal findings.
use crate::procedure::Date;
use crate::shield::Confirmation;
use std::collections::{BTreeMap,BTreeSet};

pub const MIN_COHORT:usize=20;
pub const MIN_CELL:usize=5;
pub const MAX_ROWS:usize=100_000;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Mode{Synthetic,Real}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Cohort{
    pub region:String,pub work_model:String,pub metric_version:String,
    pub rule_version:String,pub start:Date,pub end:Date,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Measure<T>{Reviewed{value:T,source:String},Unknown,Disputed}
impl<T> Measure<T>{
    fn get(&self)->Option<&T>{match self{Self::Reviewed{value,source} if !source.trim().is_empty()=>Some(value),_=>None}}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CashTime{pub net_received_fen:i64,pub own_cost_fen:i64,pub minutes:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PenaltyCounts{
    /// Complete inventory, distinct penalties. Unknown includes unresolved net amounts.
    pub positive_net:u32,pub zero_net:u32,pub unknown:u32,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct TaskCounts{pub infeasible:u32,pub feasible:u32,pub unknown:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct RefundCounts{pub unmatched:u32,pub matched:u32,pub unknown:u32}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct WorkerPeriod{
    /// Stable local pseudonym for paired analysis. Never returned by aggregate reports.
    pub worker_key:String,pub cohort:Cohort,pub consent:Confirmation,
    /// Withdrawal is an explicit external state; prior approval cannot override it.
    pub withdrawn:bool,
    pub cash_time:Measure<CashTime>,pub penalties:Measure<PenaltyCounts>,
    pub tasks:Measure<TaskCounts>,pub refunds:Measure<RefundCounts>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input{pub mode:Mode,pub cohort:Cohort,pub population_review:Confirmation,pub rows:Vec<WorkerPeriod>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{RealDataDisabled,InvalidCohort,TooManyRows,ScopeMismatch,DuplicateWorker,InvalidWorker,InvalidMeasure,IncomparablePeriods,Overflow}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum State{Yes,No,Unknown,NotApplicable}
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub struct Counts{pub yes:u32,pub no:u32,pub unknown:u32,pub not_applicable:u32}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Suppression{SmallCohort,SmallCell,NoKnownValues,UnconfirmedPopulation,PanelMismatch}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Output<T>{Held(Suppression),Available(T)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Rate{
    pub counts:Counts,
    /// Exact fractions. Known-only rate is descriptive, not population prevalence.
    pub known_only:(u32,u32),
    /// Sensitivity bounds over known + unknown; excludes explicitly not applicable.
    pub lower:(u32,u32),pub upper:(u32,u32),
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Hourly{
    pub known:u32,pub unknown:u32,
    /// Middle two order statistics in integer fen/hour (floor); equal for odd n.
    /// No minimum, maximum or individual values returned.
    pub middle_low_fen:i128,pub middle_high_fen:i128,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Aggregate{
    pub cohort:Cohort,pub participants:u32,
    pub hourly:Output<Hourly>,pub penalty_exposure:Output<Rate>,
    pub task_exposure:Output<Rate>,pub refund_exposure:Output<Rate>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PairReport{
    pub before:Cohort,pub after:Cohort,
    /// Same consenting panel, with missing metric values retained; descriptive, not causal.
    pub matched_workers:u32,pub hourly_change:Output<Hourly>,
    /// Improvement in floored fen/hour, known only with reviewed values in both periods.
    pub improvement:Output<Rate>,
}
fn confirmed(c:&Confirmation)->bool{matches!(c,Confirmation::Confirmed{source} if !source.trim().is_empty())}
fn valid(c:&Cohort)->bool{c.start<=c.end&&[&c.region,&c.work_model,&c.metric_version,&c.rule_version].iter().all(|s|!s.trim().is_empty())}
fn count(n:usize)->Result<u32,Error>{u32::try_from(n).map_err(|_|Error::Overflow)}
fn small(n:u32)->bool{n>0&&n<MIN_CELL as u32}
fn checked_rows(i:&Input)->Result<BTreeMap<&str,&WorkerPeriod>,Error>{
    if i.mode!=Mode::Synthetic{return Err(Error::RealDataDisabled);}
    if !valid(&i.cohort){return Err(Error::InvalidCohort);}
    if i.rows.len()>MAX_ROWS{return Err(Error::TooManyRows);}
    let mut seen=BTreeSet::new();let mut rows=BTreeMap::new();
    for r in &i.rows{
        if r.worker_key.trim().is_empty(){return Err(Error::InvalidWorker);}
        if r.cohort!=i.cohort{return Err(Error::ScopeMismatch);}
        if !seen.insert(r.worker_key.as_str()){return Err(Error::DuplicateWorker);}
        if r.withdrawn||!confirmed(&r.consent){continue;}
        if let Some(v)=r.cash_time.get(){
            if v.net_received_fen<0||v.own_cost_fen<0||v.minutes==0{return Err(Error::InvalidMeasure);}
        }
        rows.insert(r.worker_key.as_str(),r);
    }
    Ok(rows)
}
fn hourly(r:&WorkerPeriod)->Option<i128>{
    let v=r.cash_time.get()?;
    Some(((i128::from(v.net_received_fen)-i128::from(v.own_cost_fen))*60).div_euclid(i128::from(v.minutes)))
}
fn exposure(v:Option<(u32,u32,u32)>)->State{
    match v{
        Some((y,_,_)) if y>0=>State::Yes,
        Some((0,_,u)) if u>0=>State::Unknown,
        Some((0,n,0)) if n>0=>State::No,
        Some((0,0,0))=>State::NotApplicable,
        _=>State::Unknown,
    }
}
fn rate(states:impl Iterator<Item=State>)->Output<Rate>{
    let mut c=Counts::default();
    for s in states{match s{State::Yes=>c.yes+=1,State::No=>c.no+=1,State::Unknown=>c.unknown+=1,State::NotApplicable=>c.not_applicable+=1}}
    let n=c.yes+c.no;
    if n==0{return Output::Held(Suppression::NoKnownValues);}
    if n<MIN_COHORT as u32{return Output::Held(Suppression::SmallCohort);}
    // Suppression heuristic only. Zero outcomes and tiny complements are held.
    if c.yes<MIN_CELL as u32||c.no<MIN_CELL as u32||small(c.unknown)||small(c.not_applicable){
        return Output::Held(Suppression::SmallCell);
    }
    let all=n+c.unknown;
    Output::Available(Rate{counts:c,known_only:(c.yes,n),lower:(c.yes,all),upper:(c.yes+c.unknown,all)})
}
fn distribution(values:impl Iterator<Item=Option<i128>>)->Output<Hourly>{
    let mut known=Vec::new();let mut unknown=0u32;
    for v in values{if let Some(x)=v{known.push(x);}else{unknown+=1;}}
    if known.is_empty(){return Output::Held(Suppression::NoKnownValues);}
    if known.len()<MIN_COHORT{return Output::Held(Suppression::SmallCohort);}
    if small(unknown){return Output::Held(Suppression::SmallCell);}
    known.sort_unstable();let n=known.len();
    Output::Available(Hourly{known:n as u32,unknown,middle_low_fen:known[(n-1)/2],middle_high_fen:known[n/2]})
}
pub fn summarize(i:&Input)->Result<Output<Aggregate>,Error>{
    let rows=checked_rows(i)?;
    if !confirmed(&i.population_review){return Ok(Output::Held(Suppression::UnconfirmedPopulation));}
    if rows.len()<MIN_COHORT{return Ok(Output::Held(Suppression::SmallCohort));}
    Ok(Output::Available(Aggregate{cohort:i.cohort.clone(),participants:count(rows.len())?,
        hourly:distribution(rows.values().map(|r|hourly(r))),
        penalty_exposure:rate(rows.values().map(|r|exposure(r.penalties.get().map(|v|(v.positive_net,v.zero_net,v.unknown))))),
        task_exposure:rate(rows.values().map(|r|exposure(r.tasks.get().map(|v|(v.infeasible,v.feasible,v.unknown))))),
        refund_exposure:rate(rows.values().map(|r|exposure(r.refunds.get().map(|v|(v.unmatched,v.matched,v.unknown))))),
    }))
}
pub fn compare(before:&Input,after:&Input)->Result<Output<PairReport>,Error>{
    let a=checked_rows(before)?;let b=checked_rows(after)?;
    let x=&before.cohort;let y=&after.cohort;
    if x.region!=y.region||x.work_model!=y.work_model||x.metric_version!=y.metric_version||x.end>=y.start{
        return Err(Error::IncomparablePeriods);
    }
    if !confirmed(&before.population_review)||!confirmed(&after.population_review){
        return Ok(Output::Held(Suppression::UnconfirmedPopulation));
    }
    // Conservative: exact same consenting panel, no silent exclusion of attrition.
    if !a.keys().eq(b.keys()){return Ok(Output::Held(Suppression::PanelMismatch));}
    if a.len()<MIN_COHORT{return Ok(Output::Held(Suppression::SmallCohort));}
    let changes:Vec<Option<i128>>=a.iter().map(|(id,r)|Some(hourly(b.get(id).copied()?)?-hourly(r)?)).collect();
    let improvement=rate(changes.iter().map(|v|match v{Some(x) if *x>0=>State::Yes,Some(_)=>State::No,None=>State::Unknown}));
    Ok(Output::Available(PairReport{before:x.clone(),after:y.clone(),matched_workers:count(a.len())?,
        hourly_change:distribution(changes.into_iter()),improvement}))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic".into()}}
    fn m<T>(value:T)->Measure<T>{Measure::Reviewed{value,source:"synthetic".into()}}
    fn cohort()->Cohort{Cohort{region:"SYNTHETIC".into(),work_model:"parcel".into(),metric_version:"1".into(),rule_version:"r1".into(),start:d(1),end:d(7)}}
    fn sample(n:usize)->Input{let co=cohort();Input{mode:Mode::Synthetic,cohort:co.clone(),population_review:c(),rows:(0..n).map(|j|WorkerPeriod{
        worker_key:format!("w{j}"),cohort:co.clone(),consent:c(),withdrawn:false,
        cash_time:m(CashTime{net_received_fen:20000+j as i64*100,own_cost_fen:2000,minutes:600}),
        penalties:m(PenaltyCounts{positive_net:u32::from(j%2==0),zero_net:u32::from(j%2!=0),unknown:0}),
        tasks:m(TaskCounts{infeasible:u32::from(j%2==0),feasible:u32::from(j%2!=0),unknown:0}),
        refunds:m(RefundCounts{unmatched:u32::from(j%2==0),matched:u32::from(j%2!=0),unknown:0}),
    }).collect()}}
    fn available<T>(o:Output<T>)->T{match o{Output::Available(v)=>v,_=>panic!("held")}}
    fn next(i:&Input)->Input{let mut b=i.clone();b.cohort.start=d(8);b.cohort.end=d(14);b.cohort.rule_version="r2".into();for r in &mut b.rows{r.cohort=b.cohort.clone();}b}
    #[test]fn equal_worker_weight(){let mut i=sample(20);i.rows[0].tasks=m(TaskCounts{infeasible:100,feasible:0,unknown:0});let a=available(summarize(&i).unwrap());assert_eq!(available(a.task_exposure).known_only,(10,20));}
    #[test]fn missingness_bounds(){let mut i=sample(30);for r in &mut i.rows[20..]{r.tasks=Measure::Unknown;}let a=available(summarize(&i).unwrap());let r=available(a.task_exposure);assert_eq!(r.known_only,(10,20));assert_eq!(r.lower,(10,30));assert_eq!(r.upper,(20,30));}
    #[test]fn no_task_is_not_no_risk(){let mut i=sample(25);for r in &mut i.rows[20..]{r.tasks=m(TaskCounts{infeasible:0,feasible:0,unknown:0});}let r=available(available(summarize(&i).unwrap()).task_exposure);assert_eq!(r.counts.not_applicable,5);assert_eq!(r.lower,(10,20));}
    #[test]fn unknown_task_blocks_negative(){assert_eq!(exposure(Some((0,4,1))),State::Unknown);assert_eq!(exposure(Some((1,4,1))),State::Yes);}
    #[test]fn unknown_refund_not_zero(){let mut i=sample(25);for r in &mut i.rows[20..]{r.refunds=m(RefundCounts{unmatched:0,matched:0,unknown:1});}assert_eq!(available(available(summarize(&i).unwrap()).refund_exposure).counts.unknown,5);}
    #[test]fn small_cohort_held(){assert_eq!(summarize(&sample(19)).unwrap(),Output::Held(Suppression::SmallCohort));}
    #[test]fn tiny_positive_cell_held(){let mut i=sample(20);for r in &mut i.rows[2..]{r.tasks=m(TaskCounts{infeasible:0,feasible:1,unknown:0});}assert_eq!(available(summarize(&i).unwrap()).task_exposure,Output::Held(Suppression::SmallCell));}
    #[test]fn all_positive_or_negative_held(){let mut i=sample(20);for r in &mut i.rows{r.tasks=m(TaskCounts{infeasible:1,feasible:0,unknown:0});}assert_eq!(available(summarize(&i).unwrap()).task_exposure,Output::Held(Suppression::SmallCell));}
    #[test]fn small_unknown_cell_held(){let mut i=sample(21);i.rows[20].tasks=Measure::Unknown;assert_eq!(available(summarize(&i).unwrap()).task_exposure,Output::Held(Suppression::SmallCell));}
    #[test]fn known_denominator_threshold(){let mut i=sample(25);for r in &mut i.rows[19..]{r.tasks=Measure::Unknown;}assert_eq!(available(summarize(&i).unwrap()).task_exposure,Output::Held(Suppression::SmallCohort));}
    #[test]fn all_unknown_not_zero(){let mut i=sample(20);for r in &mut i.rows{r.tasks=Measure::Unknown;}assert_eq!(available(summarize(&i).unwrap()).task_exposure,Output::Held(Suppression::NoKnownValues));}
    #[test]fn withdrawn_excluded(){let mut i=sample(21);i.rows[20].withdrawn=true;assert_eq!(available(summarize(&i).unwrap()).participants,20);}
    #[test]fn no_consent_excluded(){let mut i=sample(20);i.rows[0].consent=Confirmation::Unknown;assert_eq!(summarize(&i).unwrap(),Output::Held(Suppression::SmallCohort));}
    #[test]fn duplicate_even_if_withdrawn(){let mut i=sample(20);let mut x=i.rows[0].clone();x.withdrawn=true;i.rows.push(x);assert_eq!(summarize(&i),Err(Error::DuplicateWorker));}
    #[test]fn mixed_version_rejected(){let mut i=sample(20);i.rows[0].cohort.rule_version="r2".into();assert_eq!(summarize(&i),Err(Error::ScopeMismatch));}
    #[test]fn real_data_disabled(){let mut i=sample(20);i.mode=Mode::Real;assert_eq!(summarize(&i),Err(Error::RealDataDisabled));}
    #[test]fn population_not_confirmed(){let mut i=sample(20);i.population_review=Confirmation::Unknown;assert_eq!(summarize(&i).unwrap(),Output::Held(Suppression::UnconfirmedPopulation));}
    #[test]fn hourly_middle_and_unknown(){let mut i=sample(25);for r in &mut i.rows[20..]{r.cash_time=Measure::Unknown;}let h=available(available(summarize(&i).unwrap()).hourly);assert_eq!((h.middle_low_fen,h.middle_high_fen,h.unknown),(1890,1900,5));}
    #[test]fn negative_economic_return_retained(){let mut i=sample(20);for r in &mut i.rows{r.cash_time=m(CashTime{net_received_fen:10,own_cost_fen:20,minutes:180});}assert_eq!(available(available(summarize(&i).unwrap()).hourly).middle_low_fen,-4);}
    #[test]fn invalid_minutes_rejected(){let mut i=sample(20);i.rows[0].cash_time=m(CashTime{net_received_fen:10,own_cost_fen:0,minutes:0});assert_eq!(summarize(&i),Err(Error::InvalidMeasure));}
    #[test]fn empty_source_is_unknown(){let mut i=sample(25);for r in &mut i.rows[20..]{r.cash_time=Measure::Reviewed{value:CashTime{net_received_fen:0,own_cost_fen:0,minutes:0},source:" ".into()};}assert_eq!(available(available(summarize(&i).unwrap()).hourly).unknown,5);}
    #[test]fn paired_change_not_composition(){let a=sample(20);let mut b=next(&a);for (j,r) in b.rows.iter_mut().enumerate(){if let Measure::Reviewed{value,..}=&mut r.cash_time{value.net_received_fen+=if j<10{1000}else{-500};}}let p=available(compare(&a,&b).unwrap());let h=available(p.hourly_change);assert_eq!((h.middle_low_fen,h.middle_high_fen),(-50,100));assert_eq!(available(p.improvement).known_only,(10,20));}
    #[test]fn different_panel_held(){let a=sample(20);let mut b=next(&a);b.rows[0].worker_key="other".into();assert_eq!(compare(&a,&b).unwrap(),Output::Held(Suppression::PanelMismatch));}
    #[test]fn paired_withdrawal_held(){let a=sample(21);let mut b=next(&a);b.rows[0].withdrawn=true;assert_eq!(compare(&a,&b).unwrap(),Output::Held(Suppression::PanelMismatch));}
    #[test]fn overlapping_period_rejected(){let a=sample(20);assert_eq!(compare(&a,&a),Err(Error::IncomparablePeriods));}
    #[test]fn paired_unknown_values_retained(){let a=sample(25);let mut b=next(&a);for (j,r) in b.rows.iter_mut().enumerate(){if j>=20{r.cash_time=Measure::Unknown;}else if let Measure::Reviewed{value,..}=&mut r.cash_time{value.net_received_fen+=if j<10{1000}else{-500};}}let p=available(compare(&a,&b).unwrap());assert_eq!(available(p.hourly_change).unknown,5);assert_eq!(available(p.improvement).lower,(10,25));}
    #[test]fn small_identical_panel_held(){let a=sample(19);let b=next(&a);assert_eq!(compare(&a,&b).unwrap(),Output::Held(Suppression::SmallCohort));}
    #[test]fn metric_definition_change_rejected(){let a=sample(20);let mut b=next(&a);b.cohort.metric_version="2".into();for r in &mut b.rows{r.cohort=b.cohort.clone();}assert_eq!(compare(&a,&b),Err(Error::IncomparablePeriods));}
}
