//! Untrusted public JSON boundary. No external caller can attest verified facts.
#![forbid(unsafe_code)]
pub mod shield_fixture;
pub mod shield_explain;
pub mod shield_benchmark;
pub mod fact_ingest;
pub mod expose_fixture;
pub mod worker_journey_fixture;
use lre_core::{assessment as a, procedure as p};
use serde::{Deserialize, Serialize};

pub const MAX_REQUEST_BYTES: usize = 8192;
pub const MAX_AMOUNT_FEN: i64 = 1_000_000_000_000;

#[derive(Debug, Clone, Copy, Deserialize)]
pub enum Region {
    #[serde(rename = "CN-SH")]
    Shanghai,
    #[serde(rename = "other")]
    Other,
    #[serde(rename = "unknown")]
    Unknown,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage { BeforeArbitration, ArbitrationPending, AwardReceived, EffectiveInstrumentUnpaid, Unknown }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub schema_version: String,
    pub jurisdiction: Region,
    pub currency: String,
    pub period_start: String,
    pub period_end: String,
    pub as_of: String,
    pub stage: Stage,
    pub reported_due_fen: Option<i64>,
    pub reported_paid_fen: Option<i64>,
    /// Caller says amounts refer to same period and basis; not verified.
    pub reported_same_basis: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode { RequestTooLarge, InvalidJsonOrShape, UnsupportedVersion, UnsupportedCurrency, InvalidDate, InvalidPeriod, AmountOutOfRange }

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Response {
    pub schema_version: &'static str,
    pub engine_version: &'static str,
    pub status: &'static str,
    pub currency: &'static str,
    /// Signed reported arithmetic difference, before any separate deductions.
    pub reported_difference_fen: Option<i64>,
    pub verified_claim_fen: Option<i64>,
    pub legal_determination: bool,
    pub issues: Vec<&'static str>,
    pub evidence_to_review: Vec<&'static str>,
    pub actions: Vec<&'static str>,
}

fn date(s: &str) -> Result<p::Date, ErrorCode> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' ||
        b.iter().enumerate().any(|(i,x)| i != 4 && i != 7 && !x.is_ascii_digit()) {
        return Err(ErrorCode::InvalidDate);
    }
    p::Date::new(
        s[..4].parse().map_err(|_| ErrorCode::InvalidDate)?,
        s[5..7].parse().map_err(|_| ErrorCode::InvalidDate)?,
        s[8..].parse().map_err(|_| ErrorCode::InvalidDate)?,
    ).ok_or(ErrorCode::InvalidDate)
}

pub fn evaluate(r: Request) -> Result<Response, ErrorCode> {
    if r.schema_version != "1" { return Err(ErrorCode::UnsupportedVersion); }
    if r.currency != "CNY" { return Err(ErrorCode::UnsupportedCurrency); }
    let (start,end,as_of) = (date(&r.period_start)?,date(&r.period_end)?,date(&r.as_of)?);
    if start > end || end > as_of { return Err(ErrorCode::InvalidPeriod); }
    for amount in [r.reported_due_fen,r.reported_paid_fen].into_iter().flatten() {
        if !(0..=MAX_AMOUNT_FEN).contains(&amount) { return Err(ErrorCode::AmountOutOfRange); }
    }
    let jurisdiction = match r.jurisdiction {
        Region::Shanghai => a::Jurisdiction::Shanghai, Region::Other => a::Jurisdiction::Other,
        Region::Unknown => a::Jurisdiction::Unknown,
    };
    let stage = match r.stage {
        Stage::BeforeArbitration => p::Stage::BeforeArbitration,
        Stage::ArbitrationPending => p::Stage::ArbitrationPending,
        Stage::AwardReceived => p::Stage::AwardReceived,
        Stage::EffectiveInstrumentUnpaid => p::Stage::EffectiveInstrumentUnpaid,
        Stage::Unknown => p::Stage::Unknown,
    };
    // Only construct unreviewed facts at the public boundary. No verified entries.
    let input = a::Input {
        scope: a::Scope {case_id:"request".into(), worker_id:"worker".into(), payer_id:"payer".into(),
            jurisdiction:a::Fact::Reported(jurisdiction),period_start:start,period_end:end,as_of},
        common_basis_confirmed:r.reported_same_basis.map(a::Fact::Reported).unwrap_or(a::Fact::Unknown),
        ledger_complete:a::Fact::Unknown,entries:vec![],procedure_applies:a::Fact::Unknown,
        unpaid_remuneration_category:a::Fact::Unknown,relationship:a::Fact::Unknown,
        no_interruption_or_suspension:a::Fact::Unknown,stage:a::Fact::Reported(stage),
        writing_difficult:a::Fact::Unknown,advance_category:a::Fact::Unknown,
        rights_obligations_clear:a::Fact::Unknown,serious_livelihood_impact:a::Fact::Unknown,
        evidence_items:vec![],
    };
    let core = a::assess(&input);
    let difference = match (r.reported_same_basis,r.reported_due_fen,r.reported_paid_fen) {
        (Some(true),Some(d),Some(p)) => Some(d-p), // bounded amounts; subtraction cannot overflow
        _ => None,
    };
    let mut issues = vec!["facts_not_independently_verified","legal_applicability_unreviewed","deductions_not_assessed"];
    if r.reported_due_fen.is_none() { issues.push("reported_due_missing"); }
    if r.reported_paid_fen.is_none() { issues.push("reported_payment_missing"); }
    if r.reported_same_basis != Some(true) { issues.push("same_basis_not_confirmed_by_caller"); }
    if !matches!(r.jurisdiction,Region::Shanghai) { issues.push("jurisdiction_outside_initial_scope_or_unknown"); }
    let actions = core.procedure.actions.into_iter().map(|x| match x {
        p::Action::SeekPromptProfessionalReview => "seek_prompt_professional_review",
        p::Action::VerifyProcedureApplicability => "verify_procedure_applicability",
        p::Action::PreserveClaimAndDateEvidence => "preserve_claim_and_date_evidence",
        p::Action::VerifyJurisdictionAndFiling => "verify_jurisdiction_and_filing",
        p::Action::ExplainArbitrationFeeFree => "explain_arbitration_fee_free",
        p::Action::ExplainOralApplication => "explain_oral_application",
        p::Action::ReviewInterruptionSuspension => "review_interruption_suspension",
        p::Action::ReviewAdvanceExecutionApplication => "review_advance_execution_application",
        p::Action::ReviewAwardServiceAndChallengeDeadlineImmediately => "review_award_deadline_immediately",
        p::Action::ReviewEnforcementOfEffectiveInstrument => "review_enforcement_of_effective_instrument",
    }).collect();
    Ok(Response {
        schema_version:"1",engine_version:env!("CARGO_PKG_VERSION"),status:"requires_verification",
        currency:"CNY",reported_difference_fen:difference,verified_claim_fen:None,legal_determination:false,
        issues,evidence_to_review:vec!["wage_agreement","payment_records","deduction_details","work_records"],
        actions,
    })
}

pub fn evaluate_json(bytes: &[u8]) -> Result<Response, ErrorCode> {
    if bytes.len() > MAX_REQUEST_BYTES { return Err(ErrorCode::RequestTooLarge); }
    let r:Request = serde_json::from_slice(bytes).map_err(|_| ErrorCode::InvalidJsonOrShape)?;
    evaluate(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json,Value};
    fn request()->Value {
        json!({"schema_version":"1","jurisdiction":"CN-SH","currency":"CNY",
          "period_start":"2026-11-01","period_end":"2026-11-30","as_of":"2026-12-11",
          "stage":"before_arbitration","reported_due_fen":800000,
          "reported_paid_fen":500000,"reported_same_basis":true})
    }
    fn run(v:Value)->Result<Response,ErrorCode>{evaluate_json(&serde_json::to_vec(&v).unwrap())}
    #[test] fn reported_arithmetic_only(){
        let r=run(request()).unwrap();
        assert_eq!(r.reported_difference_fen,Some(300000));
        assert_eq!(r.verified_claim_fen,None);assert!(!r.legal_determination);
    }
    #[test] fn unknown_payment_is_not_zero(){
        let mut v=request();v["reported_paid_fen"]=Value::Null;
        assert_eq!(run(v).unwrap().reported_difference_fen,None);
    }
    #[test] fn explicit_zero_payment(){
        let mut v=request();v["reported_paid_fen"]=json!(0);
        assert_eq!(run(v).unwrap().reported_difference_fen,Some(800000));
    }
    #[test] fn mixed_basis_abstains(){
        let mut v=request();v["reported_same_basis"]=json!(false);
        assert_eq!(run(v).unwrap().reported_difference_fen,None);
    }
    #[test] fn signed_difference_not_clamped(){
        let mut v=request();v["reported_paid_fen"]=json!(900000);
        assert_eq!(run(v).unwrap().reported_difference_fen,Some(-100000));
    }
    #[test] fn forged_review_rejected(){
        let mut v=request();v["verification_status"]=json!("verified");
        assert_eq!(run(v),Err(ErrorCode::InvalidJsonOrShape));
    }
    #[test] fn forged_ledger_rejected(){
        let mut v=request();v["entries"]=json!([{"evidence":"Verified","fen":800000}]);
        assert_eq!(run(v),Err(ErrorCode::InvalidJsonOrShape));
    }
    #[test] fn negative_and_huge_amounts_rejected(){
        let mut v=request();v["reported_due_fen"]=json!(-1);
        assert_eq!(run(v.clone()),Err(ErrorCode::AmountOutOfRange));
        v["reported_due_fen"]=json!(MAX_AMOUNT_FEN+1);
        assert_eq!(run(v),Err(ErrorCode::AmountOutOfRange));
    }
    #[test] fn fractional_amount_rejected(){
        let mut v=request();v["reported_due_fen"]=json!(800000.5);
        assert_eq!(run(v),Err(ErrorCode::InvalidJsonOrShape));
    }
    #[test] fn invalid_or_non_ascii_date_rejected(){
        for s in ["2026-02-29","２０２６-11-01","2026-1-01"]{
            let mut v=request();v["period_start"]=json!(s);
            assert_eq!(run(v),Err(ErrorCode::InvalidDate));
        }
    }
    #[test] fn future_period_rejected(){
        let mut v=request();v["period_end"]=json!("2027-01-01");
        assert_eq!(run(v),Err(ErrorCode::InvalidPeriod));
    }
    #[test] fn unknown_version_and_currency(){
        let mut v=request();v["schema_version"]=json!("2");
        assert_eq!(run(v.clone()),Err(ErrorCode::UnsupportedVersion));
        v["schema_version"]=json!("1");v["currency"]=json!("USD");
        assert_eq!(run(v),Err(ErrorCode::UnsupportedCurrency));
    }
    #[test] fn award_warning_despite_missing_amount_and_region(){
        let mut v=request();v["jurisdiction"]=json!("unknown");v["stage"]=json!("award_received");
        v["reported_due_fen"]=Value::Null;
        let r=run(v).unwrap();assert_eq!(r.reported_difference_fen,None);
        assert!(r.actions.contains(&"review_award_deadline_immediately"));
    }
    #[test] fn enforcement_review(){
        let mut v=request();v["stage"]=json!("effective_instrument_unpaid");
        assert!(run(v).unwrap().actions.contains(&"review_enforcement_of_effective_instrument"));
    }
    #[test] fn oversized_and_duplicate_field_rejected(){
        assert_eq!(evaluate_json(&vec![b' ';MAX_REQUEST_BYTES+1]),Err(ErrorCode::RequestTooLarge));
        let raw=serde_json::to_string(&request()).unwrap();
        let duplicate=format!("{{\"currency\":\"CNY\",{}", &raw[1..]);
        assert_eq!(evaluate_json(duplicate.as_bytes()),Err(ErrorCode::InvalidJsonOrShape));
    }
}
