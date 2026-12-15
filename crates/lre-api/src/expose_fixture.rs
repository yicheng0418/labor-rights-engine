//! EXPOSE-006B: fixed fictional user journey. No user data or legal determination.
use lre_core::{cohort::Mode,expose as e,expose_graph as g,remedy as r,procedure::Date,shield::Confirmation};
use lre_human::{Check,expose_investigation as inv};
use serde::{Deserialize,Serialize};
pub const MAX_BYTES:usize=512;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Scenario{RecruitmentFee,PayPromise,RefundUnverified,PartialRefund,TargetMet}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request{schema_version:String,mode:String,scenario:Scenario}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Error{RequestTooLarge,InvalidJsonOrShape,UnsupportedVersion,SyntheticModeRequired,FixtureFailure}
#[derive(Debug,PartialEq,Eq,Serialize)]
pub struct Response{
    pub scenario:Scenario,pub synthetic_only:bool,pub legal_determination:bool,
    pub real_service_authorized:bool,pub verified_claim_fen:Option<i64>,
    pub fee_fen:Option<i64>,pub observed_unreturned_fen:Option<i64>,
    pub monthly_base_difference_fen:Option<i64>,pub target_fen:Option<i64>,
    pub matched_to_target_fen:Option<i64>,pub target_remaining_fen:Option<i64>,
    pub progress:&'static str,pub procedure_closed:bool,
    pub evidence_to_review:Vec<&'static str>,pub text:String,
}
fn d(n:u8)->Date{Date::new(2026,12,n).expect("fixture date")}
fn c()->Confirmation{Confirmation::Confirmed{source:"fixture".into()}}
fn f<T>(value:T)->e::Fact<T>{e::Fact::Reviewed{value,source:"fixture".into()}}
fn event(id:&str,kind:g::Kind,day:u8,from:&str,to:&str)->g::Event{
    g::Event{id:id.into(),kind,identity:f(format!("fictional-{id}")),date:f(d(day)),
        parties:f(g::Parties{from:from.into(),to:to.into()}),actual_cash_fen:e::Fact::Unknown,refund_of:e::Fact::Unknown}
}
fn link(id:&str)->g::Link{g::Link{from_event:id.into(),to_event:"fee".into(),relation:g::Relation::Concerns,review:c()}}
fn label(k:inv::QuestionKind)->&'static str{
    use inv::QuestionKind::*;
    match k{
        EventIdentity=>"核对是否为同一笔交易或事件",EventDate=>"核对材料日期",EventParties=>"核对实际付款、收款及合同主体",
        ActualTransfer=>"核对实际银行到账或支付凭证",RefundAllocation=>"核对退款对应哪一笔原收费",
        FeeInventory=>"核对收费记录是否齐全",RefundInventory=>"核对退款记录是否齐全",OverRefund=>"核对超额退款及资金归属",
        DirectRelationship|FocusRelationship=>"核对收费与劳动合同的直接关系",FocusBalance=>"核对完整收费与退款记录",
        RecruitmentAuthorization=>"核对招聘方是否获得相关委托",ServiceDelivered=>"核对收费对应服务是否实际交付",
        ComparableTerms=>"核对同岗位、同工时、同口径的工资承诺与合同",
    }
}
fn money(v:Option<i64>)->String{
    match v{None=>"待核实（不是零）".into(),Some(n)=>format!("{}{}.{:02}元",if n<0{"-"}else{""},n.abs()/100,n.abs()%100)}
}
pub fn evaluate_json(bytes:&[u8])->Result<Response,Error>{
    if bytes.len()>MAX_BYTES{return Err(Error::RequestTooLarge);}
    let req:Request=serde_json::from_slice(bytes).map_err(|_|Error::InvalidJsonOrShape)?;
    if req.schema_version!="1"{return Err(Error::UnsupportedVersion);}
    if req.mode!="synthetic_fixture"{return Err(Error::SyntheticModeRequired);}
    evaluate(req.scenario)
}
fn evaluate(s:Scenario)->Result<Response,Error>{
    let unknown=s==Scenario::RefundUnverified;
    let has_decision=matches!(s,Scenario::RefundUnverified|Scenario::PartialRefund|Scenario::TargetMet);
    let receipt=if s==Scenario::TargetMet{1_500_000}else{300_000};
    let mut fee=event("fee",g::Kind::Fee,2,"worker","B");fee.actual_cash_fen=f(2_000_000);
    let mut events=vec![fee,event("contract",g::Kind::Contract,4,"C","worker")];
    let mut links=vec![];
    if s!=Scenario::RecruitmentFee{links.push(link("contract"));}
    let(mut tracks,mut refunds)=(vec![],vec![]);
    let target=if has_decision{
        events.extend([event("submit",g::Kind::Complaint,6,"worker","D"),event("decision",g::Kind::Decision,10,"D","worker"),event("close",g::Kind::Decision,11,"D","worker")]);
        links.extend([link("submit"),link("decision"),link("close")]);
        tracks.push(r::Track{id:"track".into(),canonical_id:f("fictional-track".into()),channel:r::Channel::Civil,
            milestones:vec![r::Milestone{event_id:"submit".into(),stage:r::Stage::Submitted,membership:c()},
            r::Milestone{event_id:"decision".into(),stage:r::Stage::Decision,membership:c()},
            r::Milestone{event_id:"close".into(),stage:r::Stage::Closed,membership:c()}],
            current:f(r::Stage::Closed),current_event_id:Some("close".into())});
        let mut refund=event("refund",g::Kind::Refund,12,"B","worker");
        refund.actual_cash_fen=if unknown{e::Fact::Reported(receipt)}else{f(receipt)};refund.refund_of=f("fee".into());events.push(refund);
        refunds.push(e::Refund{id:"refund".into(),original_payment_id:"fee".into(),amount_fen:receipt,date:d(12),attribution:c(),
            receipt:if unknown{Confirmation::Unknown}else{c()}});
        f(r::Target{decision_event_id:"decision".into(),cumulative_refund_fen:1_500_000,current_effect:c(),cumulative_same_basis:c()})
    }else{e::Fact::Unknown};
    let coverage=if unknown{Confirmation::Unknown}else{c()};
    let graph=g::Input{mode:Mode::Synthetic,case_id:"fictional-case".into(),revision:1,funding_party:"worker".into(),start:d(1),as_of:d(15),events,links,
        fee_inventory:c(),refund_inventory:coverage.clone()};
    let salary=|fen|e::MonthlyBase{fen,basis:e::Basis::Gross,standard_minutes:9600};
    let context=e::Input{mode:Mode::Synthetic,case_id:graph.case_id.clone(),start:d(1),as_of:d(15),
        subjects:e::Subjects{recruiter:f("A".into()),fee_recipient:f("B".into()),contract_party:f("C".into()),actual_employer:e::Fact::Unknown},
        fee:f(e::Payment{id:"fee".into(),recipient:"B".into(),amount_fen:2_000_000,date:d(2)}),refunds,refund_inventory:coverage,
        promised_base:if s==Scenario::PayPromise{f(salary(800_000))}else{e::Fact::Unknown},
        contract_base:if s==Scenario::PayPromise{f(salary(400_000))}else{e::Fact::Unknown},
        comparable_terms:if s==Scenario::PayPromise{c()}else{Confirmation::Unknown},
        service_delivered:e::Fact::Unknown,recruitment_authorized:e::Fact::Unknown};
    let a=e::audit(&context).map_err(|_|Error::FixtureFailure)?;
    use inv::QuestionKind::*;
    let q=inv::plan(&inv::Input{graph:graph.clone(),grant_case_id:graph.case_id.clone(),grant_revision:1,graph_use:Check::Confirmed,
        fee_id:"fee".into(),contract_id:"contract".into(),
        grants:[EventIdentity,EventDate,EventParties,ActualTransfer,RefundAllocation,FeeInventory,RefundInventory,OverRefund,DirectRelationship,FocusRelationship,FocusBalance,RecruitmentAuthorization,ServiceDelivered,ComparableTerms].into_iter().map(|kind|inv::Grant{
            kind,permission:Check::Confirmed,necessary:Check::Confirmed,minimized:Check::Confirmed,minutes:10}).collect()}).map_err(|_|Error::FixtureFailure)?;
    let rr=r::audit(&r::Input{graph,fee_id:"fee".into(),tracks,handoffs:vec![],track_inventory:c(),target}).map_err(|_|Error::FixtureFailure)?;
    if rr.observed_unreturned_fen!=a.observed_unreturned_fee_fen{return Err(Error::FixtureFailure);}
    let mut evidence=vec![];
    for item in q.questions{
        if item.availability==inv::Availability::ReadyForRequest{
            let l=label(item.kind);if !evidence.contains(&l){evidence.push(l);}
        }
    }
    if !evidence.contains(&"保留已有处理文书及送达记录")&&has_decision{evidence.push("保留已有处理文书及送达记录");}
    let(progress,status)=match rr.progress{
        r::Progress::Unknown=>("unknown","退款目标兑现情况待核实"),r::Progress::NoReceipt=>("no_receipt","完整核查下尚无匹配到账"),
        r::Progress::Partial=>("partial","部分达到退款目标"),r::Progress::Met=>("met","达到本次累计退款目标"),
        r::Progress::AboveTarget=>("above_target","超出目标，需重新核对归属"),
    };
    let closed=rr.tracks.iter().any(|t|t.current==Some(r::Stage::Closed));
    let mut text=format!("虚构案例 · 不填写个人资料\n\n一、目前能确认什么（仅限本例假设）\n原始收费：{}\n原收费观察未返还额：{}\n同口径月基薪差额：{}\n累计退款目标：{}\n匹配目标的实际到账：{}\n目标尚未匹配金额：{}\n程序：{}；{}。\n\n二、接下来核查什么\n",
        money(rr.original_fee_fen),money(rr.observed_unreturned_fen),money(a.monthly_base_difference_fen),
        money(rr.reviewed_cumulative_target_fen),money(rr.matched_to_target_fen),money(rr.target_remaining_fen),
        if closed{"本例有办结记录"}else{"本例未提供办结记录"},status);
    for (j,l) in evidence.iter().enumerate(){text.push_str(&format!("{}. {}。\n",j+1,l));}
    text.push_str("\n三、这些数字不代表什么\n未返还费用不等于依法应退金额；月基薪差额不等于实际欠薪。两个余额不能相加。办结不等于到账，达到退款目标也不等于全部损失获赔。未认定违法或债权。请勿上传资料；真实争议尤其涉及已收到文书时，请及时寻求独立专业帮助并核查期限，不要等待本演示。");
    Ok(Response{scenario:s,synthetic_only:true,legal_determination:false,real_service_authorized:false,verified_claim_fen:None,
        fee_fen:rr.original_fee_fen,observed_unreturned_fen:rr.observed_unreturned_fen,monthly_base_difference_fen:a.monthly_base_difference_fen,
        target_fen:rr.reviewed_cumulative_target_fen,matched_to_target_fen:rr.matched_to_target_fen,target_remaining_fen:rr.target_remaining_fen,
        progress,procedure_closed:closed,evidence_to_review:evidence,text})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn run(s:Scenario)->Response{evaluate(s).unwrap()}
    #[test]fn five_scenarios_stay_synthetic(){for s in [Scenario::RecruitmentFee,Scenario::PayPromise,Scenario::RefundUnverified,Scenario::PartialRefund,Scenario::TargetMet]{let r=run(s);assert!(r.synthetic_only&&!r.legal_determination&&!r.real_service_authorized);assert_eq!(r.verified_claim_fen,None);assert!(r.text.contains("未认定违法"));}}
    #[test]fn missing_relation_requests_evidence(){assert!(run(Scenario::RecruitmentFee).evidence_to_review.contains(&"核对收费与劳动合同的直接关系"));}
    #[test]fn salary_gap_not_claim(){let r=run(Scenario::PayPromise);assert_eq!(r.monthly_base_difference_fen,Some(400_000));assert!(r.text.contains("不等于实际欠薪"));}
    #[test]fn unknown_refund_not_zero(){let r=run(Scenario::RefundUnverified);assert_eq!(r.observed_unreturned_fen,None);assert_eq!(r.matched_to_target_fen,None);assert_eq!(r.progress,"unknown");assert!(r.evidence_to_review.contains(&"核对实际银行到账或支付凭证"));}
    #[test]fn closure_not_fulfillment(){let r=run(Scenario::PartialRefund);assert!(r.procedure_closed);assert_eq!(r.target_remaining_fen,Some(1_200_000));assert_eq!(r.observed_unreturned_fen,Some(1_700_000));assert_eq!(r.progress,"partial");}
    #[test]fn met_not_total_recovery(){let r=run(Scenario::TargetMet);assert_eq!(r.progress,"met");assert_eq!(r.target_remaining_fen,Some(0));assert_eq!(r.observed_unreturned_fen,Some(500_000));}
    #[test]fn strict_boundary(){for s in [r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial_refund","name":"private"}"#,r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial_refund","scenario":"target_met"}"#,r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"unknown"}"#]{assert_eq!(evaluate_json(s.as_bytes()),Err(Error::InvalidJsonOrShape));}}
    #[test]fn real_mode_rejected(){assert_eq!(evaluate_json(br#"{"schema_version":"1","mode":"real","scenario":"partial_refund"}"#),Err(Error::SyntheticModeRequired));}
    #[test]fn size_and_version(){assert_eq!(evaluate_json(&[b' ';513]),Err(Error::RequestTooLarge));assert_eq!(evaluate_json(br#"{"schema_version":"2","mode":"synthetic_fixture","scenario":"partial_refund"}"#),Err(Error::UnsupportedVersion));}
}
