//! EXPOSE-005: deterministic synthetic research report and independent internal release gate.
//! No real data, public publication, identity authentication or legal determination.
use crate::Check;
use lre_core::{cohort::Mode,expose_cohort as c,procedure::Date};
use std::rc::Rc;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
enum Role{Custodian,Author,Methods,Legal,Privacy,Release}
pub struct Access{session:Rc<()>,role:Role}
pub struct Authorities{pub custodian:Access,pub author:Access,pub methods:Access,pub legal:Access,pub privacy:Access,pub release:Access}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReviewRole{Methods,Legal,Privacy}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Verdict{Approved,Blocked}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Review{
    pub version:u64,pub verdict:Verdict,pub reviewed_on:Date,pub valid_through:Date,
    pub evidence_ref:String,pub human:Check,pub qualified:Check,pub independent:Check,
    /// Role-specific checklist, externally attested. No actual professional authentication.
    pub scope_checked:Check,pub contrary_evidence_checked:Check,pub limitations_checked:Check,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Release{
    pub version:u64,pub released_on:Date,pub rights:Check,pub source_current:Check,
    pub response_opportunity_assessed:Check,pub correction_route_checked:Check,
    pub release_ref:String,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{Ready,Draft,InternalApproved,Stopped}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Cohort(c::Error),Held(c::Hold),Foreign,Forbidden,WrongState,Stale,InvalidReview,DuplicateReview,NotApproved,Expired,InvalidDate,InvalidRelease,RecheckRequired,Overflow}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Metric{pub code:&'static str,pub name:&'static str,pub value:c::Output<c::Rate>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ResearchReport{
    pub version:u64,pub frame:c::Frame,pub participants:u32,pub metrics:Vec<Metric>,
    pub amount:c::Output<c::AmountRate>,
    pub synthetic_only:bool,pub public_release_authorized:bool,
}
impl ResearchReport{
    /// Fixed wording and exact numerator/denominator, no caller-provided narrative.
    /// A returned copy cannot be remotely recalled; the session must recheck on reuse.
    pub fn render_zh(&self)->String{
        fn day(d:Date)->String{let(y,m,d)=d.parts();format!("{y:04}-{m:02}-{d:02}")}
        let mut s=format!("# 合成权益机制研究（内部研究，禁止直接公开）\n\n版本：{}；收费日期窗口：{} 至 {}；观察日：{}。\n样本：{} 位自愿合成参与者，每人一笔收费。\n统计协议：EXPOSE-004 v0.1；报告协议：EXPOSE-005 v0.1。\n\n## 一、事实与统计结果\n",self.version,day(self.frame.start),day(self.frame.end),day(self.frame.as_of),self.participants);
        for m in &self.metrics{
            match &m.value{
                c::Output::Available(v)=>s.push_str(&format!("{} {}：确认存在{}、确认不存在{}、未知{}；已知比例{}/{}；未知敏感性范围{}/{}至{}/{}。\n",m.code,m.name,v.yes,v.no,v.unknown,v.known_only.0,v.known_only.1,v.lower.0,v.lower.1,v.upper.0,v.upper.1)),
                c::Output::Held(_)=>s.push_str(&format!("{} {}：抑制输出，不解释为零或不存在。\n",m.code,m.name)),
            }
        }
        match &self.amount{
            c::Output::Available(v)=>s.push_str(&format!("M10 同口径累计退款目标金额兑现：{}/{}（分）；已知{}例、未知{}例。\n",v.matched_fen,v.target_fen,v.known,v.unknown)),
            c::Output::Held(_)=>s.push_str("M10 金额兑现：抑制输出，不解释为零。\n"),
        }
        s.push_str("\n## 二、反证与研究限制\n否定样本和未知样本必须保留；主体差异可有合法解释，薪资差异不等于欠薪，多程序不等于救济失灵。退款目标达成不等于全部损失追回；程序办结不等于到账。未知敏感性范围不是置信区间；选择偏差、不同跟踪长度、身份及来源外部核查限制仍在。不能外推社会发生率、认定违法、排名机构或推断因果。\n");
        s.push_str("\n## 三、待论证的制度研究问题\n核查招聘授权和服务交付是否可追溯；研究收费承诺与合同口径是否可核验；研究救济信息衔接和实际到账是否可分开评价。以上为待研究问题，非已证实政策效果或法律意见。\n");
        s.push_str("\n## 四、发布边界\n仅合成研究；不含真实案例结论。须独立核查方法、法律、隐私、答复机会及纠错路径。即使内部审核通过，也不授权对外发布。\n");
        s
    }
}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
fn all(v:&[Check])->bool{v.iter().all(|x|*x==Check::Confirmed)}
fn metric(code:&'static str,name:&'static str,value:c::Output<c::Rate>)->Metric{Metric{code,name,value}}
fn build(i:&c::Input,version:u64)->Result<ResearchReport,Error>{
    let a=match c::summarize(i).map_err(Error::Cohort)?{c::Output::Held(h)=>return Err(Error::Held(h)),c::Output::Available(a)=>a};
    let metrics=vec![
        metric("M01","招聘与收费主体不同",a.recruiter_recipient_different),
        metric("M02","同口径合同月基薪低于承诺",a.base_below_promise),
        metric("M03","经核查招聘授权不存在",a.authorization_absent),
        metric("M04","经核查收费服务未交付",a.service_not_delivered),
        metric("M05","M02与M04同时出现",a.joint_base_and_service),
        metric("M06","至少两条已核实事件的救济轨迹",a.multiple_reviewed_routes),
        metric("M07","原收费存在正观察余额",a.positive_observed_balance),
        metric("M08","累计退款目标达成",a.target_met),
        metric("M09","存在已办结轨迹且退款目标未达成",a.closed_route_and_target_unmet),
    ];
    Ok(ResearchReport{version,frame:i.frame.clone(),participants:a.participants,metrics,amount:a.amount_fulfillment,synthetic_only:true,public_release_authorized:false})
}
struct Draft{report:ResearchReport,created_on:Date,methods:Option<Review>,legal:Option<Review>,privacy:Option<Review>,release:Option<Release>}
/// Session owns input and frozen report. Any replacement invalidates all previous approvals,
/// even if aggregate counts are identical. Host must distribute role handles separately.
pub struct Session{identity:Rc<()>,input:c::Input,version:u64,state:State,draft:Option<Draft>,last_change:Date}
impl Session{
    pub fn new(input:c::Input,on:Date)->Result<(Self,Authorities),Error>{
        if input.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        if on<input.frame.as_of{return Err(Error::InvalidDate);}
        let identity=Rc::new(());let a=|role|Access{session:identity.clone(),role};
        let auth=Authorities{custodian:a(Role::Custodian),author:a(Role::Author),methods:a(Role::Methods),legal:a(Role::Legal),privacy:a(Role::Privacy),release:a(Role::Release)};
        Ok((Self{identity,input,version:1,state:State::Ready,draft:None,last_change:on},auth))
    }
    fn authorize(&self,a:&Access,roles:&[Role])->Result<(),Error>{
        if !Rc::ptr_eq(&a.session,&self.identity){return Err(Error::Foreign);}
        if !roles.contains(&a.role){return Err(Error::Forbidden);}
        Ok(())
    }
    fn time(&self,on:Date)->Result<(),Error>{if on<self.last_change{Err(Error::InvalidDate)}else{Ok(())}}
    pub fn state(&self)->State{self.state}
    pub fn version(&self)->u64{self.version}
    /// Replacement may reflect withdrawal, correction, or a different fixed frame.
    /// No old review can be reused. Stopped sessions cannot resume.
    pub fn replace(&mut self,a:&Access,input:c::Input,on:Date)->Result<(),Error>{
        self.authorize(a,&[Role::Custodian])?;self.time(on)?;
        if self.state==State::Stopped{return Err(Error::WrongState);}
        if input.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        if input.frame.as_of>on{return Err(Error::InvalidDate);}
        let next=self.version.checked_add(1).ok_or(Error::Overflow)?;
        self.input=input;self.version=next;self.draft=None;self.state=State::Ready;self.last_change=on;Ok(())
    }
    pub fn draft(&mut self,a:&Access,on:Date)->Result<(),Error>{
        self.authorize(a,&[Role::Author])?;self.time(on)?;
        if self.state!=State::Ready{return Err(Error::WrongState);}
        let report=build(&self.input,self.version)?;
        self.draft=Some(Draft{report,created_on:on,methods:None,legal:None,privacy:None,release:None});
        self.state=State::Draft;self.last_change=on;Ok(())
    }
    /// Internal reviewers see exactly the frozen structured report, not raw inputs.
    pub fn preview(&self,a:&Access)->Result<&ResearchReport,Error>{
        self.authorize(a,&[Role::Author,Role::Methods,Role::Legal,Role::Privacy,Role::Release])?;
        if self.state!=State::Draft{return Err(Error::WrongState);}
        Ok(&self.draft.as_ref().ok_or(Error::WrongState)?.report)
    }
    pub fn review(&mut self,a:&Access,role:ReviewRole,v:Review,on:Date)->Result<(),Error>{
        let expected=match role{ReviewRole::Methods=>Role::Methods,ReviewRole::Legal=>Role::Legal,ReviewRole::Privacy=>Role::Privacy};
        self.authorize(a,&[expected])?;self.time(on)?;
        if self.state!=State::Draft{return Err(Error::WrongState);}
        if v.version!=self.version{return Err(Error::Stale);}
        let d=self.draft.as_mut().ok_or(Error::WrongState)?;
        if v.reviewed_on<d.created_on||v.reviewed_on>on||v.valid_through<on{return Err(Error::InvalidDate);}
        if !token(&v.evidence_ref)||!all(&[v.human,v.qualified,v.independent])||
            (v.verdict==Verdict::Approved&&!all(&[v.scope_checked,v.contrary_evidence_checked,v.limitations_checked])){
            return Err(Error::InvalidReview);
        }
        let slot=match role{ReviewRole::Methods=>&mut d.methods,ReviewRole::Legal=>&mut d.legal,ReviewRole::Privacy=>&mut d.privacy};
        if slot.is_some(){return Err(Error::DuplicateReview);}
        *slot=Some(v);self.last_change=on;Ok(())
    }
    fn approved(d:&Draft,on:Date)->Result<(),Error>{
        for r in [&d.methods,&d.legal,&d.privacy]{
            let r=r.as_ref().filter(|r|r.verdict==Verdict::Approved).ok_or(Error::NotApproved)?;
            if r.reviewed_on>on||r.valid_through<on{return Err(Error::Expired);}
        }Ok(())
    }
    pub fn approve_internal(&mut self,a:&Access,v:Release,on:Date)->Result<(),Error>{
        self.authorize(a,&[Role::Release])?;self.time(on)?;
        if self.state!=State::Draft{return Err(Error::WrongState);}
        if v.version!=self.version{return Err(Error::Stale);}
        if v.released_on!=on||!token(&v.release_ref)||!all(&[v.rights,v.source_current,v.response_opportunity_assessed,v.correction_route_checked]){
            return Err(Error::InvalidRelease);
        }
        let d=self.draft.as_mut().ok_or(Error::WrongState)?;
        Self::approved(d,on)?;
        d.release=Some(v);self.state=State::InternalApproved;self.last_change=on;Ok(())
    }
    /// Read only with fresh source/consent/rights checks, from trusted host.
    pub fn internal_report(&mut self,a:&Access,version:u64,on:Date,recheck:Check)->Result<&ResearchReport,Error>{
        self.authorize(a,&[Role::Release,Role::Methods,Role::Legal,Role::Privacy])?;self.time(on)?;
        // Monotonic observed date even if an authorized read is held or expired.
        self.last_change=on;
        if self.state!=State::InternalApproved{return Err(Error::WrongState);}
        if version!=self.version{return Err(Error::Stale);}
        if recheck!=Check::Confirmed{return Err(Error::RecheckRequired);}
        let d=self.draft.as_ref().ok_or(Error::WrongState)?;
        Self::approved(d,on)?;
        Ok(&d.report)
    }
    /// Any independent reviewer, custodian or release authority may stop internal access.
    /// This is not physical deletion or recall of reports already copied out.
    pub fn stop(&mut self,a:&Access,on:Date)->Result<(),Error>{
        self.authorize(a,&[Role::Custodian,Role::Methods,Role::Legal,Role::Privacy,Role::Release])?;self.time(on)?;
        self.state=State::Stopped;self.draft=None;self.last_change=on;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use lre_core::{expose as e,expose_graph as g,remedy as r,shield::Confirmation};
    fn d(n:u8)->Date{Date::new(2026,12,n).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"fixture".into()}}
    fn f<T>(value:T)->e::Fact<T>{e::Fact::Reviewed{value,source:"fixture".into()}}
    fn input(n:usize)->c::Input{
        let rows=(0..n).map(|j|{
            let w=format!("w{j}");let case_id=format!("case{j}");
            let event=|id:&str,k,day,from:String,to:String|g::Event{id:id.into(),kind:k,identity:f(format!("e{j}-{id}")),date:f(d(day)),parties:f(g::Parties{from,to}),actual_cash_fen:e::Fact::Unknown,refund_of:e::Fact::Unknown};
            let mut fee=event("fee",g::Kind::Fee,1,w.clone(),"B".into());fee.actual_cash_fen=f(2000000);
            let mut refund=event("refund",g::Kind::Refund,12,"B".into(),w.clone());refund.actual_cash_fen=f(if j%2==0{1500000}else{300000});refund.refund_of=f("fee".into());
            let decision=event("decision",g::Kind::Decision,10,"C".into(),w.clone());
            c::Row{participant_key:w.clone(),consent:c(),withdrawn:false,identity_and_selection:c(),context:None,
                remedy:r::Input{graph:g::Input{mode:Mode::Synthetic,case_id,revision:1,funding_party:w,start:d(1),as_of:d(15),events:vec![fee,refund,decision],
                    links:vec![g::Link{from_event:"decision".into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:c()}],fee_inventory:c(),refund_inventory:c()},
                    fee_id:"fee".into(),tracks:vec![r::Track{id:"t".into(),canonical_id:f(format!("track{j}")),channel:r::Channel::Civil,
                    milestones:vec![r::Milestone{event_id:"decision".into(),stage:r::Stage::Decision,membership:c()}],current:f(r::Stage::Decision),current_event_id:Some("decision".into())}],
                    handoffs:vec![],track_inventory:c(),target:f(r::Target{decision_event_id:"decision".into(),cumulative_refund_fen:1500000,current_effect:c(),cumulative_same_basis:c()})}}
        }).collect();
        c::Input{mode:Mode::Synthetic,frame:c::Frame{start:d(1),end:d(7),as_of:d(15)},frame_review:c(),rows}
    }
    fn sample()->(Session,Authorities){Session::new(input(30),d(15)).unwrap()}
    fn review(version:u64)->Review{Review{version,verdict:Verdict::Approved,reviewed_on:d(15),valid_through:d(20),evidence_ref:"check".into(),
        human:Check::Confirmed,qualified:Check::Confirmed,independent:Check::Confirmed,scope_checked:Check::Confirmed,contrary_evidence_checked:Check::Confirmed,limitations_checked:Check::Confirmed}}
    fn release(version:u64)->Release{Release{version,released_on:d(15),rights:Check::Confirmed,source_current:Check::Confirmed,response_opportunity_assessed:Check::Confirmed,correction_route_checked:Check::Confirmed,release_ref:"release".into()}}
    fn approvals(s:&mut Session,a:&Authorities){
        s.review(&a.methods,ReviewRole::Methods,review(s.version()),d(15)).unwrap();
        s.review(&a.legal,ReviewRole::Legal,review(s.version()),d(15)).unwrap();
        s.review(&a.privacy,ReviewRole::Privacy,review(s.version()),d(15)).unwrap();
    }
    fn approved()->(Session,Authorities){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();approvals(&mut s,&a);s.approve_internal(&a.release,release(1),d(15)).unwrap();(s,a)}
    #[test]fn deterministic_report_exact_counts(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();let r=s.preview(&a.methods).unwrap();assert_eq!(r.metrics.len(),9);assert_eq!(r.amount,c::Output::Available(c::AmountRate{known:30,unknown:0,matched_fen:27000000,target_fen:45000000}));let text=r.render_zh();assert!(text.contains("确认存在15、确认不存在15、未知0"));assert!(text.contains("27000000/45000000"));assert!(!text.contains("case0"));assert!(!r.public_release_authorized);}
    #[test]fn suppressed_metrics_not_zero(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();assert!(s.preview(&a.author).unwrap().render_zh().contains("M01 招聘与收费主体不同：抑制输出，不解释为零或不存在"));}
    #[test]fn small_frame_never_drafts(){let(mut s,a)=Session::new(input(19),d(15)).unwrap();assert_eq!(s.draft(&a.author,d(15)),Err(Error::Held(c::Hold::SmallCohort)));assert_eq!(s.state(),State::Ready);}
    #[test]fn author_cannot_review(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();assert_eq!(s.review(&a.author,ReviewRole::Methods,review(1),d(15)),Err(Error::Forbidden));}
    #[test]fn no_single_reviewer_can_fill_all_roles(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();assert_eq!(s.review(&a.methods,ReviewRole::Privacy,review(1),d(15)),Err(Error::Forbidden));}
    #[test]fn cross_session_access_denied(){let(mut s,_)=sample();let(_,b)=sample();assert_eq!(s.draft(&b.author,d(15)),Err(Error::Foreign));}
    #[test]fn release_requires_all_reviews(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();assert_eq!(s.approve_internal(&a.release,release(1),d(15)),Err(Error::NotApproved));}
    #[test]fn blocked_review_not_overwritten(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();let mut v=review(1);v.verdict=Verdict::Blocked;s.review(&a.methods,ReviewRole::Methods,v,d(15)).unwrap();assert_eq!(s.review(&a.methods,ReviewRole::Methods,review(1),d(15)),Err(Error::DuplicateReview));assert_eq!(s.approve_internal(&a.release,release(1),d(15)),Err(Error::NotApproved));}
    #[test]fn counterevidence_check_required(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();let mut v=review(1);v.contrary_evidence_checked=Check::Unknown;assert_eq!(s.review(&a.methods,ReviewRole::Methods,v,d(15)),Err(Error::InvalidReview));}
    #[test]fn response_and_correction_gate(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();approvals(&mut s,&a);let mut v=release(1);v.response_opportunity_assessed=Check::Unknown;assert_eq!(s.approve_internal(&a.release,v,d(15)),Err(Error::InvalidRelease));let mut v=release(1);v.correction_route_checked=Check::Refuted;assert_eq!(s.approve_internal(&a.release,v,d(15)),Err(Error::InvalidRelease));}
    #[test]fn internal_approval_is_not_public_release(){let(mut s,a)=approved();let r=s.internal_report(&a.release,1,d(15),Check::Confirmed).unwrap();assert!(!r.public_release_authorized);assert!(r.synthetic_only);}
    #[test]fn expired_review_blocks_use(){let(mut s,a)=approved();assert_eq!(s.internal_report(&a.release,1,d(21),Check::Confirmed),Err(Error::Expired));}
    #[test]fn fresh_recheck_required(){let(mut s,a)=approved();assert_eq!(s.internal_report(&a.release,1,d(15),Check::Unknown),Err(Error::RecheckRequired));}
    #[test]fn replace_same_aggregate_invalidates_every_review(){let(mut s,a)=approved();s.replace(&a.custodian,input(30),d(15)).unwrap();assert_eq!(s.state(),State::Ready);s.draft(&a.author,d(15)).unwrap();assert_eq!(s.review(&a.methods,ReviewRole::Methods,review(1),d(15)),Err(Error::Stale));assert_eq!(s.approve_internal(&a.release,release(2),d(15)),Err(Error::NotApproved));}
    #[test]fn withdrawal_replacement_recalculates(){let(mut s,a)=approved();let mut i=input(30);for r in &mut i.rows[..11]{r.withdrawn=true;}s.replace(&a.custodian,i,d(15)).unwrap();assert_eq!(s.draft(&a.author,d(15)),Err(Error::Held(c::Hold::SmallCohort)));}
    #[test]fn stop_monotonic(){let(mut s,a)=approved();s.stop(&a.privacy,d(15)).unwrap();assert_eq!(s.internal_report(&a.release,1,d(15),Check::Confirmed),Err(Error::WrongState));assert_eq!(s.replace(&a.custodian,input(30),d(15)),Err(Error::WrongState));}
    #[test]fn reviewer_can_block_when_evidence_missing(){let(mut s,a)=sample();s.draft(&a.author,d(15)).unwrap();let mut v=review(1);v.verdict=Verdict::Blocked;v.contrary_evidence_checked=Check::Unknown;v.scope_checked=Check::Refuted;s.review(&a.methods,ReviewRole::Methods,v,d(15)).unwrap();assert_eq!(s.approve_internal(&a.release,release(1),d(15)),Err(Error::NotApproved));}
    #[test]fn expired_read_cannot_be_backdated(){let(mut s,a)=approved();assert_eq!(s.internal_report(&a.release,1,d(21),Check::Confirmed),Err(Error::Expired));assert_eq!(s.internal_report(&a.release,1,d(15),Check::Confirmed),Err(Error::InvalidDate));}
    #[test]fn real_rejected(){let mut i=input(30);i.mode=Mode::Real;assert!(matches!(Session::new(i,d(15)),Err(Error::RealDisabled)));}
    #[test]fn backdated_mutation_rejected(){let(mut s,a)=sample();assert_eq!(s.draft(&a.author,d(14)),Err(Error::InvalidDate));}
}
