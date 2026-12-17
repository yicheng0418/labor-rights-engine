//! EXPOSE-007A: worker-facing synthetic remedy journey over existing audit modules.
//! No inference from model candidates into reviewed cash; no filing or legal advice.
use crate::{Check,expose_investigation as inv,review};
use lre_core::{cohort::Mode,remedy as r,expose_graph as g,procedure::Date};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Next{VerifyCash,VerifyTargetOrProcedure,FollowUpUnmetTarget,ReviewExcess,TargetMet}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct View{
    pub case_id:String,pub revision:u32,pub as_of:Date,pub fee_fen:Option<i64>,
    pub matched_receipts_fen:Option<i64>,pub observed_unreturned_fen:Option<i64>,
    pub target_fen:Option<i64>,pub remaining_target_fen:Option<i64>,
    pub progress:r::Progress,pub next:Next,pub closed_route:bool,
    pub questions:Vec<inv::Question>,pub issues:Vec<r::Issue>,
    pub legal_entitlement_fen:Option<i64>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error{RealDisabled,Permission,Stale,Invalid,Unreviewed,Investigation(inv::Error),Remedy(r::Error),Review(review::Error)}
fn token(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
/// Inputs are frozen inside session; review scope binds case and graph revision.
pub struct Session{input:r::Input,investigation:inv::Input,author:String,submitted:Date,reviewed:bool,withdrawn:bool}
impl Session{
    pub fn new(input:r::Input,investigation:inv::Input,author:&str,submitted:Date)->Result<Self,Error>{
        if input.graph.mode!=Mode::Synthetic||investigation.graph.mode!=Mode::Synthetic{return Err(Error::RealDisabled);}
        if investigation.graph_use!=Check::Confirmed{return Err(Error::Permission);}
        if investigation.graph!=input.graph||investigation.grant_case_id!=input.graph.case_id||investigation.grant_revision!=input.graph.revision||investigation.fee_id!=input.fee_id{return Err(Error::Stale);}
        if !token(author)||submitted<input.graph.as_of{return Err(Error::Invalid);}
        // Validate both paths before exposing a review task.
        inv::plan(&investigation).map_err(Error::Investigation)?;
        r::audit(&input).map_err(Error::Remedy)?;
        Ok(Self{input,investigation,author:author.into(),submitted,reviewed:false,withdrawn:false})
    }
    pub fn agreement(&self)->review::Agreement{
        review::Agreement{task_id:self.input.graph.case_id.clone(),revision:"journey-v1".into(),author_id:self.author.clone(),
            confirmed:Check::Confirmed,criteria:[
            ("sources","核对证据来源及独立核验状态，不将陈述或候选当成到账"),
            ("basis","核对原始收费、累计退款目标、实际到账及各自口径"),
            ("unknowns","保留未核实事实、未决程序与资料缺口，不作法律认定"),
        ].into_iter().map(|(id,requirement)|review::Criterion{id:id.into(),requirement:requirement.into()}).collect()}
    }
    pub fn submission(&self)->review::Submission{
        review::Submission{task_id:self.input.graph.case_id.clone(),agreement_revision:"journey-v1".into(),
            artifact_revision:format!("graph-{}",self.input.graph.revision),author_id:self.author.clone(),submitted_on:self.submitted}
    }
    /// Review evaluates correct treatment of unknowns, NOT whether all underlying facts are known.
    pub fn accept_review(&mut self,a:&review::Assessment,as_of:Date)->Result<(),Error>{
        if self.withdrawn{return Err(Error::Permission);}
        if self.reviewed{return Err(Error::Invalid);}
        let outcome=review::assess(&self.agreement(),&self.submission(),a,as_of).map_err(Error::Review)?;
        if outcome.delivery!=review::Delivery::Accepted{return Err(Error::Unreviewed);}
        self.reviewed=true;Ok(())
    }
    pub fn withdraw(&mut self){self.withdrawn=true;self.reviewed=false;}
    /// Replace with a strictly newer complete snapshot. No inherited review.
    pub fn replace(&mut self,input:r::Input,investigation:inv::Input,submitted:Date)->Result<(),Error>{
        if self.withdrawn{return Err(Error::Permission);}
        if input.graph.case_id!=self.input.graph.case_id||input.graph.revision<=self.input.graph.revision||input.graph.as_of<self.input.graph.as_of||submitted<self.submitted{return Err(Error::Stale);}
        let next=Self::new(input,investigation,&self.author,submitted)?;*self=next;Ok(())
    }
    pub fn view(&self)->Result<View,Error>{
        if self.withdrawn{return Err(Error::Permission);}
        if !self.reviewed{return Err(Error::Unreviewed);}
        let q=inv::plan(&self.investigation).map_err(Error::Investigation)?;
        let a=r::audit(&self.input).map_err(Error::Remedy)?;
        let next=match a.progress{
            r::Progress::Unknown if a.observed_unreturned_fen.is_none()=>Next::VerifyCash,
            r::Progress::Unknown=>Next::VerifyTargetOrProcedure,
            r::Progress::NoReceipt|r::Progress::Partial=>Next::FollowUpUnmetTarget,
            r::Progress::Met=>Next::TargetMet,
            r::Progress::AboveTarget=>Next::ReviewExcess,
        };
        Ok(View{case_id:a.case_id,revision:a.revision,as_of:a.as_of,fee_fen:a.original_fee_fen,
            matched_receipts_fen:a.matched_receipt_subtotal_fen,observed_unreturned_fen:a.observed_unreturned_fen,
            target_fen:a.reviewed_cumulative_target_fen,remaining_target_fen:a.target_remaining_fen,
            progress:a.progress,next,closed_route:a.tracks.iter().any(|x|x.current==Some(r::Stage::Closed)),
            questions:q.questions,issues:a.issues,legal_entitlement_fen:None})
    }
}
impl View{
    pub fn render_zh(&self)->String{
        fn money(v:Option<i64>)->String{v.map(|x|format!("{}.{:02}元",x/100,x%100)).unwrap_or("尚未核实".into())}
        let step=match self.next{
            Next::VerifyCash=>"先核对实际转账及其归属，未核实不等于未收到。",
            Next::VerifyTargetOrProcedure=>"先核对当前退款目标及程序记录，不能自行推定金额。",
            Next::FollowUpUnmetTarget=>"退款目标尚未兑现，保留资料并由专业人员核对后续路径。",
            Next::ReviewExcess=>"实际匹配款超过退款目标，须核对口径，不自行认定多收。",
            Next::TargetMet=>"本笔经审核的退款目标已由匹配到账覆盖；不代表所有权利已解决。",
        };
        format!("虚构案例｜仅供研究\n原始收费：{}\n已匹配到账小计：{}（不保证完整）\n原收费未返还余额：{}\n经审核累计退款目标：{}\n目标未兑现差额：{}\n{}\n{}\n不认定法律应得金额，不自动启动程序。",
            money(self.fee_fen),money(self.matched_receipts_fen),money(self.observed_unreturned_fen),money(self.target_fen),money(self.remaining_target_fen),
            if self.closed_route{"存在已结案程序；结案不等于实际到账。"}else{"未确认存在已结案程序。"},step)
    }
}
