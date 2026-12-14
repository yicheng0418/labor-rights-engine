//! SHIELD-002: worker-side penalty evidence audit, not a legality classifier.
//! Only local references and externally reviewed facts; no external actions.
use crate::shield::{self,Confirmation,Entry,Kind,Status};
use crate::procedure::Date;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Fact { Yes{source:String}, No{source:String}, Unknown, Disputed }
impl Fact {
    fn value(&self)->Option<bool>{
        match self {Self::Yes{source} if !source.trim().is_empty()=>Some(true),
            Self::No{source} if !source.trim().is_empty()=>Some(false),_=>None}
    }
}
fn confirmed(c:&Confirmation)->bool{
    matches!(c,Confirmation::Confirmed{source} if !source.trim().is_empty())
}
fn nonblank(s:&str)->bool{!s.trim().is_empty()}
fn reviewed(e:&Entry)->Option<i64>{
    if e.status==Status::Reviewed&&nonblank(&e.source){e.amount_fen}else{None}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Complaint { NotComplaint, Complaint, Unknown }
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Appeal {
    Unknown, NotFiled, Pending, Rejected,
    RefundApproved{amount_fen:Option<i64>,decided_on:Date,review:Confirmation},
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Rule {
    pub applied_version:Option<String>,pub applied_review:Confirmation,
    /// Independent review of the version relevant to this event, not latest version.
    pub applicable_version:Option<String>,pub applicability_review:Confirmation,
    pub basis_documented:Fact,pub notice_before_event:Fact,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Penalty {
    pub id:String,
    /// Shared underlying incident, not the financial event ID. Local opaque key.
    pub incident_id:Option<String>,pub incident_link:Confirmation,
    pub scope:shield::Scope,pub incident_on:Date,pub decided_on:Date,
    pub deduction_entry_id:Option<String>,pub reason:Option<String>,
    pub rule:Rule,pub complaint:Complaint,pub complaint_checked_before_decision:Fact,
    pub appeal_access:Fact,pub appeal:Appeal,
    /// External review of all refund allocations through ledger.as_of.
    pub refund_coverage:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Refund {
    pub penalty_id:String,pub adjustment_entry_id:String,
    /// Externally verified actual cash receipt or effective ledger reversal,
    /// with no double counting against any other refund allocation.
    pub realized_and_attributed:Confirmation,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Input {pub ledger:shield::Input,pub penalties:Vec<Penalty>,pub refunds:Vec<Refund>}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Error {
    Ledger(shield::Error), InvalidPenalty(String), ScopeMismatch(String),
    DuplicatePenalty(String), DuplicateDeductionLink(String), InvalidDeductionLink(String),
    InvalidRefund(String), DuplicateRefundAllocation(String), Overflow,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum Code {
    MissingPenaltyDetail, MissingDeductionRecord, DeductionUnreviewed,
    IncidentLinkUnconfirmed, MultipleDeductionsSameIncident, PossibleSharedIncident,
    ReasonMissing, RuleVersionUnconfirmed, RuleVersionMismatch,
    BasisNotDocumented, BasisUnknown, NoticeNotEstablished, NoticeUnknown,
    ComplaintTypeUnknown, ComplaintNotChecked, ComplaintCheckUnknown,
    AppealAccessAbsent, AppealAccessUnknown, AppealStatusUnknown,
    RefundApprovalUnconfirmed, RefundCoverageIncomplete, RefundUnverified,
    RefundExceedsDeduction, ApprovedRefundNotFullyRealized, ApprovedRefundExceedsDeduction,
    UnallocatedAdjustment, RefundBasisUnconfirmed,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Finding {
    pub code:Code,pub penalty_ids:Vec<String>,pub ledger_entry_ids:Vec<String>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Line {
    pub penalty_id:String,pub deduction_entry_id:Option<String>,
    pub reviewed_deduction_fen:Option<i64>,
    pub verified_refund_subtotal_fen:i64,pub verified_refund_count:usize,
    pub unresolved_refund_count:usize,
    /// Remaining observed deduction after verified reversals, NOT a legal claim.
    /// Only if all allocations are reviewed and coverage is confirmed.
    pub net_observed_deduction_fen:Option<i64>,
    /// Approved amount not matched by reviewed realization; no legal due-date inference.
    pub approved_refund_unmatched_fen:Option<i64>,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Report {
    pub as_of:Date,pub lines:Vec<Line>,pub findings:Vec<Finding>,
    /// Independent ledger result. Audit never mutates or credits the wage ledger.
    pub ledger:shield::Report,
}
pub fn audit(i:&Input)->Result<Report,Error>{
    let ledger=shield::assess(&i.ledger).map_err(Error::Ledger)?;
    let s=&i.ledger.scope;let now=i.ledger.as_of;
    let entries:BTreeMap<&str,&Entry>=i.ledger.entries.iter().map(|e|(e.id.as_str(),e)).collect();
    let mut penalties=BTreeMap::new();let mut linked=BTreeSet::new();
    let mut groups:BTreeMap<&str,Vec<&Penalty>>=BTreeMap::new();
    let mut findings=Vec::new();
    for p in &i.penalties{
        if &p.scope!=s{return Err(Error::ScopeMismatch(p.id.clone()));}
        if !nonblank(&p.id)||p.incident_on<s.period_start||p.incident_on>s.period_end
            ||p.decided_on<p.incident_on||p.decided_on>now
            ||p.incident_id.as_ref().is_some_and(|v|!nonblank(v))
            ||(p.incident_id.is_none()&&confirmed(&p.incident_link)){
            return Err(Error::InvalidPenalty(p.id.clone()));
        }
        if let Appeal::RefundApproved{amount_fen,decided_on,..}=&p.appeal{
            if amount_fen.is_some_and(|v|v<0)||*decided_on<p.decided_on||*decided_on>now{
                return Err(Error::InvalidPenalty(p.id.clone()));
            }
        }
        if penalties.insert(p.id.as_str(),p).is_some(){return Err(Error::DuplicatePenalty(p.id.clone()));}
        if let Some(id)=&p.deduction_entry_id{
            let e=entries.get(id.as_str()).filter(|e|e.kind==Kind::ActualDeduction)
                .ok_or_else(||Error::InvalidDeductionLink(id.clone()))?;
            if !linked.insert(id.as_str()){return Err(Error::DuplicateDeductionLink(id.clone()));}
            if let Some(g)=&p.incident_id{
                // Only recorded positive deductions enter a potential repeated-penalty group.
                if p.incident_link!=Confirmation::Refuted && e.amount_fen.is_some_and(|v|v>0){groups.entry(g.as_str()).or_default().push(p);}
            }
        }
    }
    let mut used_refunds=BTreeSet::new();
    let mut refunds:BTreeMap<&str,Vec<(&Refund,&Entry)>>=BTreeMap::new();
    for r in &i.refunds{
        let p=penalties.get(r.penalty_id.as_str()).ok_or_else(||Error::InvalidRefund(r.adjustment_entry_id.clone()))?;
        let e=entries.get(r.adjustment_entry_id.as_str()).filter(|e|e.kind==Kind::Adjustment)
            .ok_or_else(||Error::InvalidRefund(r.adjustment_entry_id.clone()))?;
        if p.deduction_entry_id.is_none()||e.recorded_on<p.decided_on{return Err(Error::InvalidRefund(e.id.clone()));}
        if !used_refunds.insert(e.id.as_str()){return Err(Error::DuplicateRefundAllocation(e.id.clone()));}
        refunds.entry(p.id.as_str()).or_default().push((r,*e));
    }
    for e in &i.ledger.entries{
        let code=match e.kind{
            Kind::ActualDeduction if !linked.contains(e.id.as_str())=>Some(Code::MissingPenaltyDetail),
            Kind::Adjustment if !used_refunds.contains(e.id.as_str())=>Some(Code::UnallocatedAdjustment),
            _=>None,
        };
        if let Some(code)=code{findings.push(Finding{code,penalty_ids:vec![],ledger_entry_ids:vec![e.id.clone()]});}
    }
    for group in groups.values(){
        if group.len()<2{continue;}
        let all_verified=group.iter().all(|p|confirmed(&p.incident_link)&&
            p.deduction_entry_id.as_ref().and_then(|id|entries.get(id.as_str())).and_then(|e|reviewed(e)).is_some());
        findings.push(Finding{code:if all_verified{Code::MultipleDeductionsSameIncident}else{Code::PossibleSharedIncident},
            penalty_ids:group.iter().map(|p|p.id.clone()).collect(),
            ledger_entry_ids:group.iter().filter_map(|p|p.deduction_entry_id.clone()).collect()});
    }
    // An unallocated adjustment makes refund coverage unsafe for all lines in this scope.
    let unallocated=findings.iter().any(|f|f.code==Code::UnallocatedAdjustment);
    let mut lines=Vec::new();
    for p in &i.penalties{
        let ids:Vec<String>=p.deduction_entry_id.iter().cloned().collect();
        let mut add=|code|findings.push(Finding{code,penalty_ids:vec![p.id.clone()],ledger_entry_ids:ids.clone()});
        let deduction=p.deduction_entry_id.as_ref().and_then(|id|entries.get(id.as_str())).and_then(|e|reviewed(e));
        if p.deduction_entry_id.is_none(){add(Code::MissingDeductionRecord);}
        else if deduction.is_none(){add(Code::DeductionUnreviewed);}
        if !confirmed(&p.incident_link){add(Code::IncidentLinkUnconfirmed);}
        if p.reason.as_ref().is_none_or(|v|!nonblank(v)){add(Code::ReasonMissing);}
        let versions=match (&p.rule.applied_version,&p.rule.applicable_version){
            (Some(a),Some(b)) if nonblank(a)&&nonblank(b)&&confirmed(&p.rule.applied_review)&&confirmed(&p.rule.applicability_review)=>Some(a==b),_=>None
        };
        match versions{Some(false)=>add(Code::RuleVersionMismatch),None=>add(Code::RuleVersionUnconfirmed),_=>{}}
        match p.rule.basis_documented.value(){Some(false)=>add(Code::BasisNotDocumented),None=>add(Code::BasisUnknown),_=>{}}
        match p.rule.notice_before_event.value(){Some(false)=>add(Code::NoticeNotEstablished),None=>add(Code::NoticeUnknown),_=>{}}
        match p.complaint{
            Complaint::Complaint=>match p.complaint_checked_before_decision.value(){
                Some(false)=>add(Code::ComplaintNotChecked),None=>add(Code::ComplaintCheckUnknown),_=>{}
            },
            Complaint::Unknown=>add(Code::ComplaintTypeUnknown),_=>{}
        }
        match p.appeal_access.value(){Some(false)=>add(Code::AppealAccessAbsent),None=>add(Code::AppealAccessUnknown),_=>{}}
        if p.appeal==Appeal::Unknown{add(Code::AppealStatusUnknown);}
        let mut verified=0_i64;let mut verified_count=0;let mut unresolved=0;
        let mut refund_findings=Vec::new();
        if let Some(rs)=refunds.get(p.id.as_str()){
            for (r,e) in rs{
                match (confirmed(&r.realized_and_attributed),reviewed(e)){
                    (true,Some(v))=>{
                        verified=verified.checked_add(v).ok_or(Error::Overflow)?;verified_count+=1;
                    },
                    _=>{unresolved+=1;refund_findings.push(Finding{code:Code::RefundUnverified,
                        penalty_ids:vec![p.id.clone()],ledger_entry_ids:vec![e.id.clone()]});}
                }
            }
        }
        let basis=confirmed(&i.ledger.coverage.common_basis)&&s.basis!=shield::Basis::Unknown;
        if !basis{add(Code::RefundBasisUnconfirmed);}
        let coverage=confirmed(&p.refund_coverage)&&!unallocated;
        if !coverage{add(Code::RefundCoverageIncomplete);}
        let exceeds=basis&&deduction.is_some_and(|d|verified>d);
        if exceeds{add(Code::RefundExceedsDeduction);}
        let net=if basis&&coverage&&unresolved==0&&!exceeds{deduction.map(|d|d-verified)}else{None};
        let mut approved_unmatched=None;
        if let Appeal::RefundApproved{amount_fen,review,..}=&p.appeal{
            if !confirmed(review)||amount_fen.is_none(){add(Code::RefundApprovalUnconfirmed);}
            else if let Some(a)=amount_fen{
                match deduction{
                    Some(d) if basis&&*a>d=>add(Code::ApprovedRefundExceedsDeduction),
                    Some(_) if net.is_some()=>{
                        let gap=(*a-verified).max(0);
                        approved_unmatched=Some(gap);
                        if gap>0{add(Code::ApprovedRefundNotFullyRealized);}
                    },
                    _=>{}
                }
            }
        }
        findings.extend(refund_findings);
        lines.push(Line{penalty_id:p.id.clone(),deduction_entry_id:p.deduction_entry_id.clone(),
            reviewed_deduction_fen:deduction,verified_refund_subtotal_fen:verified,
            verified_refund_count:verified_count,unresolved_refund_count:unresolved,
            net_observed_deduction_fen:net,approved_refund_unmatched_fen:approved_unmatched});
    }
    Ok(Report{as_of:now,lines,findings,ledger})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::shield::{Basis,Currency,Coverage,Scope};
    fn d(day:u8)->Date{Date::new(2026,12,day).unwrap()}
    fn c()->Confirmation{Confirmation::Confirmed{source:"synthetic".into()}}
    fn yes()->Fact{Fact::Yes{source:"synthetic".into()}}
    fn no()->Fact{Fact::No{source:"synthetic".into()}}
    fn scope()->Scope{Scope{ledger_id:"l".into(),worker_id:"w".into(),payer_id:"p".into(),
        period_start:d(1),period_end:d(7),cycle_id:"week".into(),jurisdiction:"SYNTHETIC".into(),
        rule_version:Some("pay-v1".into()),currency:Currency::Cny,basis:Basis::Net}}
    fn e(id:&str,k:Kind,v:i64)->Entry{Entry{id:id.into(),event_id:id.into(),scope:scope(),kind:k,
        amount_fen:Some(v),status:Status::Reviewed,source:"synthetic".into(),recorded_on:d(9)}}
    fn p(id:&str,entry:&str)->Penalty{Penalty{id:id.into(),incident_id:Some("incident".into()),incident_link:c(),
        scope:scope(),incident_on:d(3),decided_on:d(5),deduction_entry_id:Some(entry.into()),reason:Some("synthetic".into()),
        rule:Rule{applied_version:Some("pen-v1".into()),applied_review:c(),applicable_version:Some("pen-v1".into()),
            applicability_review:c(),basis_documented:yes(),notice_before_event:yes()},
        complaint:Complaint::Complaint,complaint_checked_before_decision:yes(),appeal_access:yes(),
        appeal:Appeal::NotFiled,refund_coverage:c()}}
    fn sample()->Input{Input{ledger:shield::Input{scope:scope(),as_of:d(14),
        coverage:Coverage{common_basis:c(),earnings:c(),deductions:c(),receipts:c()},
        entries:vec![e("w",Kind::Dispatch,30000),e("a",Kind::ActualDeduction,5000),e("r",Kind::Receipt,25000)],labor:None},
        penalties:vec![p("p1","a")],refunds:vec![]}}
    fn has(r:&Report,code:Code)->bool{r.findings.iter().any(|f|f.code==code)}
    fn add_refund(i:&mut Input,id:&str,v:i64){i.ledger.entries.push(e(id,Kind::Adjustment,v));i.refunds.push(Refund{
        penalty_id:"p1".into(),adjustment_entry_id:id.into(),realized_and_attributed:c()});}
    fn approve(i:&mut Input,v:i64){i.penalties[0].appeal=Appeal::RefundApproved{amount_fen:Some(v),decided_on:d(8),review:c()};}
    #[test]fn clean_metadata_not_legal_conclusion(){let r=audit(&sample()).unwrap();assert!(r.findings.is_empty());assert_eq!(r.lines[0].net_observed_deduction_fen,Some(5000));assert_eq!(r.ledger.reviewed_net_due_fen,None);}
    #[test]fn repeated_incident_distinct_deductions(){let mut i=sample();i.ledger.entries.push(e("b",Kind::ActualDeduction,3000));i.penalties.push(p("p2","b"));assert!(has(&audit(&i).unwrap(),Code::MultipleDeductionsSameIncident));}
    #[test]fn unconfirmed_group_only_possible(){let mut i=sample();i.ledger.entries.push(e("b",Kind::ActualDeduction,3000));let mut x=p("p2","b");x.incident_link=Confirmation::Unknown;i.penalties.push(x);let r=audit(&i).unwrap();assert!(has(&r,Code::PossibleSharedIncident));assert!(!has(&r,Code::MultipleDeductionsSameIncident));}
    #[test]fn different_incidents_not_grouped(){let mut i=sample();i.ledger.entries.push(e("b",Kind::ActualDeduction,3000));let mut x=p("p2","b");x.incident_id=Some("other".into());i.penalties.push(x);assert!(!has(&audit(&i).unwrap(),Code::MultipleDeductionsSameIncident));}
    #[test]fn same_money_cannot_be_linked_twice(){let mut i=sample();i.penalties.push(p("p2","a"));assert_eq!(audit(&i),Err(Error::DuplicateDeductionLink("a".into())));}
    #[test]fn duplicate_penalty_id_rejected(){let mut i=sample();i.penalties.push(i.penalties[0].clone());assert_eq!(audit(&i),Err(Error::DuplicatePenalty("p1".into())));}
    #[test]fn missing_penalty_metadata(){let mut i=sample();i.penalties.clear();assert!(has(&audit(&i).unwrap(),Code::MissingPenaltyDetail));}
    #[test]fn missing_money_record(){let mut i=sample();i.penalties[0].deduction_entry_id=None;let r=audit(&i).unwrap();assert!(has(&r,Code::MissingDeductionRecord));assert_eq!(r.lines[0].net_observed_deduction_fen,None);}
    #[test]fn wrong_entry_kind_rejected(){let mut i=sample();i.penalties[0].deduction_entry_id=Some("r".into());assert_eq!(audit(&i),Err(Error::InvalidDeductionLink("r".into())));}
    #[test]fn verified_rule_version_mismatch(){let mut i=sample();i.penalties[0].rule.applied_version=Some("pen-v2".into());assert!(has(&audit(&i).unwrap(),Code::RuleVersionMismatch));}
    #[test]fn unreviewed_version_not_mismatch(){let mut i=sample();i.penalties[0].rule.applied_version=Some("pen-v2".into());i.penalties[0].rule.applicability_review=Confirmation::Unknown;let r=audit(&i).unwrap();assert!(has(&r,Code::RuleVersionUnconfirmed));assert!(!has(&r,Code::RuleVersionMismatch));}
    #[test]fn complaint_unknown_distinct_from_unchecked(){let mut i=sample();i.penalties[0].complaint_checked_before_decision=Fact::Unknown;let r=audit(&i).unwrap();assert!(has(&r,Code::ComplaintCheckUnknown));assert!(!has(&r,Code::ComplaintNotChecked));i.penalties[0].complaint_checked_before_decision=no();assert!(has(&audit(&i).unwrap(),Code::ComplaintNotChecked));}
    #[test]fn noncomplaint_not_flagged(){let mut i=sample();i.penalties[0].complaint=Complaint::NotComplaint;i.penalties[0].complaint_checked_before_decision=Fact::Unknown;assert!(!has(&audit(&i).unwrap(),Code::ComplaintCheckUnknown));}
    #[test]fn procedure_and_basis_distinct(){let mut i=sample();let x=&mut i.penalties[0];x.reason=None;x.rule.basis_documented=no();x.rule.notice_before_event=Fact::Unknown;x.appeal_access=no();x.appeal=Appeal::Unknown;let r=audit(&i).unwrap();for code in [Code::ReasonMissing,Code::BasisNotDocumented,Code::NoticeUnknown,Code::AppealAccessAbsent,Code::AppealStatusUnknown]{assert!(has(&r,code));}}
    #[test]fn approved_not_refunded(){let mut i=sample();approve(&mut i,5000);let r=audit(&i).unwrap();assert_eq!(r.lines[0].approved_refund_unmatched_fen,Some(5000));assert!(has(&r,Code::ApprovedRefundNotFullyRealized));}
    #[test]fn partial_refund(){let mut i=sample();approve(&mut i,5000);add_refund(&mut i,"f",2000);let r=audit(&i).unwrap();assert_eq!(r.lines[0].net_observed_deduction_fen,Some(3000));assert_eq!(r.lines[0].approved_refund_unmatched_fen,Some(3000));}
    #[test]fn full_refund_does_not_credit_ledger(){let mut i=sample();approve(&mut i,5000);add_refund(&mut i,"f",5000);let r=audit(&i).unwrap();assert_eq!(r.lines[0].net_observed_deduction_fen,Some(0));assert_eq!(r.lines[0].approved_refund_unmatched_fen,Some(0));assert_eq!(r.ledger.receipts.reviewed_fen,25000);assert_eq!(r.ledger.reconciled_difference_fen,None);}
    #[test]fn unverified_refund_abstains(){let mut i=sample();add_refund(&mut i,"f",5000);i.refunds[0].realized_and_attributed=Confirmation::Unknown;let r=audit(&i).unwrap();assert!(has(&r,Code::RefundUnverified));assert_eq!(r.lines[0].verified_refund_subtotal_fen,0);assert_eq!(r.lines[0].net_observed_deduction_fen,None);}
    #[test]fn incomplete_coverage_no_zero_assumption(){let mut i=sample();approve(&mut i,5000);i.penalties[0].refund_coverage=Confirmation::Unknown;let r=audit(&i).unwrap();assert_eq!(r.lines[0].net_observed_deduction_fen,None);assert_eq!(r.lines[0].approved_refund_unmatched_fen,None);}
    #[test]fn multiple_refunds_distinct_ids(){let mut i=sample();add_refund(&mut i,"f1",1000);add_refund(&mut i,"f2",2000);assert_eq!(audit(&i).unwrap().lines[0].net_observed_deduction_fen,Some(2000));}
    #[test]fn same_refund_allocation_rejected(){let mut i=sample();add_refund(&mut i,"f",2000);i.refunds.push(i.refunds[0].clone());assert_eq!(audit(&i),Err(Error::DuplicateRefundAllocation("f".into())));}
    #[test]fn unallocated_adjustment_blocks_net(){let mut i=sample();i.ledger.entries.push(e("f",Kind::Adjustment,5000));let r=audit(&i).unwrap();assert!(has(&r,Code::UnallocatedAdjustment));assert_eq!(r.lines[0].net_observed_deduction_fen,None);}
    #[test]fn excessive_refund_not_clamped(){let mut i=sample();add_refund(&mut i,"f",6000);let r=audit(&i).unwrap();assert!(has(&r,Code::RefundExceedsDeduction));assert_eq!(r.lines[0].net_observed_deduction_fen,None);}
    #[test]fn excessive_approval_requires_review(){let mut i=sample();approve(&mut i,6000);let r=audit(&i).unwrap();assert!(has(&r,Code::ApprovedRefundExceedsDeduction));assert_eq!(r.lines[0].approved_refund_unmatched_fen,None);}
    #[test]fn unknown_approval_no_claim(){let mut i=sample();approve(&mut i,5000);if let Appeal::RefundApproved{review,..}=&mut i.penalties[0].appeal{*review=Confirmation::Unknown;}let r=audit(&i).unwrap();assert!(has(&r,Code::RefundApprovalUnconfirmed));assert_eq!(r.lines[0].approved_refund_unmatched_fen,None);}
    #[test]fn cross_scope_rejected(){let mut i=sample();i.penalties[0].scope.payer_id="other".into();assert_eq!(audit(&i),Err(Error::ScopeMismatch("p1".into())));}
    #[test]fn invalid_dates_rejected(){let mut i=sample();i.penalties[0].decided_on=d(2);assert_eq!(audit(&i),Err(Error::InvalidPenalty("p1".into())));}
    #[test]fn unknown_refund_target_rejected(){let mut i=sample();add_refund(&mut i,"f",1000);i.refunds[0].penalty_id="unknown".into();assert_eq!(audit(&i),Err(Error::InvalidRefund("f".into())));}
    #[test]fn refund_basis_unknown_abstains(){let mut i=sample();approve(&mut i,5000);add_refund(&mut i,"f",2000);i.ledger.coverage.common_basis=Confirmation::Unknown;let r=audit(&i).unwrap();assert!(has(&r,Code::RefundBasisUnconfirmed));assert_eq!(r.lines[0].net_observed_deduction_fen,None);assert_eq!(r.lines[0].approved_refund_unmatched_fen,None);}
    #[test]fn refuted_incident_not_grouped(){let mut i=sample();i.ledger.entries.push(e("b",Kind::ActualDeduction,3000));let mut x=p("p2","b");x.incident_link=Confirmation::Refuted;i.penalties.push(x);let r=audit(&i).unwrap();assert!(!has(&r,Code::MultipleDeductionsSameIncident));assert!(!has(&r,Code::PossibleSharedIncident));}
    #[test]fn empty_ledger_is_not_clearance(){let mut i=sample();i.ledger.entries.clear();i.penalties.clear();let r=audit(&i).unwrap();assert!(r.lines.is_empty());assert_eq!(r.ledger.reconciled_difference_fen,None);}
}
