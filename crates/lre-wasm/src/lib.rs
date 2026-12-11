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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn run(v:&str)->Value{serde_json::from_str(&assess_reported_json(v)).unwrap()}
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
