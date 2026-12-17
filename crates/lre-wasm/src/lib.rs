//! Browser-local adapter. Same untrusted JSON interface as REST and MCP.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;
use serde_json::json;

/// Synthetic research inputs only. No network, storage or model inference.
/// Error messages never echo the supplied payload.
#[wasm_bindgen]
pub fn assess_reported_json(request: &str) -> String {
    match lre_api::evaluate_json(request.as_bytes()) {
        Ok(report) => json!({"ok":true,"report":report}).to_string(),
        Err(code) => json!({"ok":false,"error":code,
            "guidance":"If you have received a decision, promptly verify the applicable challenge deadline; do not wait for this tool."
        }).to_string(),
    }
}

/// Select a fixed fictional fixture; no user facts, network or storage.
#[wasm_bindgen]
pub fn demo_shield_json(request:&str)->String{
    match lre_api::shield_fixture::evaluate_json(request.as_bytes()){
        Ok(report)=>json!({"ok":true,"report":report}).to_string(),
        Err(code)=>json!({"ok":false,"error":code,"guidance":"Fixed fictional fixtures only; do not submit personal data."}).to_string(),
    }
}

/// Deterministic Chinese report for a fixed synthetic fixture.
#[wasm_bindgen]
pub fn demo_shield_chinese_json(request:&str)->String{
    match lre_api::shield_explain::chinese_json(request.as_bytes()){
        Ok(report)=>json!({"ok":true,"report":report}).to_string(),
        Err(code)=>json!({"ok":false,"error":code}).to_string(),
    }
}
/// Fixed fictional recruitment/remedy journey. No caller facts or storage.
#[wasm_bindgen]
pub fn demo_expose_json(request:&str)->String{
    match lre_api::expose_fixture::evaluate_json(request.as_bytes()){
        Ok(report)=>json!({"ok":true,"report":report}).to_string(),
        Err(code)=>json!({"ok":false,"error":code}).to_string(),
    }
}
/// Fixed reviewed fictional worker journey; no user facts or real authorizations.
#[wasm_bindgen]
pub fn demo_worker_journey_json(request:&str)->String{
    match lre_api::worker_journey_fixture::evaluate_json(request.as_bytes()){
        Ok(report)=>json!({"ok":true,"report":report}).to_string(),
        Err(code)=>json!({"ok":false,"error":code}).to_string(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    #[test]fn expose_matches_native(){
        let req=r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial_refund"}"#;
        let r:Value=serde_json::from_str(&demo_expose_json(req)).unwrap();
        assert_eq!(r["report"],serde_json::to_value(lre_api::expose_fixture::evaluate_json(req.as_bytes()).unwrap()).unwrap());
    }
    #[test]fn expose_rejects_private_fields_without_echo(){
        let req=r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial_refund","name":"private-marker"}"#;
        let r=demo_expose_json(req);assert!(!r.contains("private-marker"));assert_eq!(serde_json::from_str::<Value>(&r).unwrap()["ok"],false);
    }
    #[test]fn worker_journey_matches_native_and_rejects_private_fields(){
        for scenario in ["partial","unverified","met"]{
            let req=json!({"schema_version":"1","mode":"synthetic_fixture","scenario":scenario}).to_string();
            let result:Value=serde_json::from_str(&demo_worker_journey_json(&req)).unwrap();
            assert_eq!(result["report"],serde_json::to_value(lre_api::worker_journey_fixture::evaluate_json(req.as_bytes()).unwrap()).unwrap());
        }
        let invalid=demo_worker_journey_json(r#"{"schema_version":"1","mode":"synthetic_fixture","scenario":"partial","name":"private-marker"}"#);
        assert!(!invalid.contains("private-marker"));assert_eq!(serde_json::from_str::<Value>(&invalid).unwrap()["ok"],false);
    }
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn run(v:&str)->Value{serde_json::from_str(&assess_reported_json(v)).unwrap()}
    #[test]fn shield_chinese_matches_native(){
        let sample=include_str!("../../../interfaces/examples/shield-fixture-request-v1.json");
        let actual:Value=serde_json::from_str(&demo_shield_chinese_json(sample)).unwrap();
        assert_eq!(actual["report"],serde_json::to_value(lre_api::shield_explain::chinese_json(sample.as_bytes()).unwrap()).unwrap());
    }
    #[test]fn chinese_real_mode_rejected(){
        let actual:Value=serde_json::from_str(&demo_shield_chinese_json(r#"{"schema_version":"1","mode":"real","scenario":"deadline_conflict"}"#)).unwrap();
        assert_eq!(actual["ok"],false);
    }
    #[test]fn shield_matches_native_api(){
        let sample=include_str!("../../../interfaces/examples/shield-fixture-request-v1.json");
        let actual:Value=serde_json::from_str(&demo_shield_json(sample)).unwrap();
        assert_eq!(actual["ok"],true);
        assert_eq!(actual["report"],serde_json::to_value(lre_api::shield_fixture::evaluate_json(sample.as_bytes()).unwrap()).unwrap());
    }
    #[test]fn shield_real_rejected(){let actual:Value=serde_json::from_str(&demo_shield_json(r#"{"schema_version":"1","mode":"real","scenario":"deadline_conflict"}"#)).unwrap();assert_eq!(actual["ok"],false);assert_eq!(actual["error"],"synthetic_mode_required");}
    #[test] fn same_as_native_api(){
        let actual=run(SAMPLE);
        let expected=serde_json::to_value(lre_api::evaluate_json(SAMPLE.as_bytes()).unwrap()).unwrap();
        assert_eq!(actual["ok"],true);assert_eq!(actual["report"],expected);
    }
    #[test] fn unknown_not_zero(){
        let mut v:Value=serde_json::from_str(SAMPLE).unwrap();
        v["reported_paid_fen"]=Value::Null;
        let r=run(&v.to_string());assert!(r["report"]["reported_difference_fen"].is_null());
    }
    #[test] fn no_verified_override(){
        let mut v:Value=serde_json::from_str(SAMPLE).unwrap();
        v["verification_status"]=json!("verified");
        let r=run(&v.to_string());assert_eq!(r["ok"],false);
        assert_eq!(r["error"],"invalid_json_or_shape");
    }
    #[test] fn urgent_review_without_amount(){
        let mut v:Value=serde_json::from_str(SAMPLE).unwrap();
        v["reported_due_fen"]=Value::Null;v["stage"]=json!("award_received");
        let r=run(&v.to_string());assert!(r["report"]["actions"].as_array().unwrap().contains(&json!("review_award_deadline_immediately")));
    }
    #[test] fn fixed_error_no_echo(){
        let r=run("synthetic-private-marker");assert_eq!(r["ok"],false);
        assert!(!r.to_string().contains("synthetic-private-marker"));
    }
}
