//! Exercise the actual MCP binary via a separate client process.
use serde_json::{json, Value};
use std::{io::Write, process::{Command, Stdio}};

const SAMPLE: &str = include_str!("../../../interfaces/examples/reported-wage-request.json");
const MANIFEST: &str = include_str!("../../../interfaces/agent-tool.json");

#[test]
fn process_discovery_and_tool_call() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    let sample: Value = serde_json::from_str(SAMPLE).unwrap();
    let mut unknown = sample.clone();
    unknown["reported_paid_fen"] = Value::Null;
    unknown["stage"] = json!("award_received");
    let mut forged = sample.clone();
    forged["verification_status"] = json!("verified");
    let mut child = Command::new(env!("CARGO_BIN_EXE_lre-mcp"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().unwrap();
    let messages = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"lre-independent-smoke","version":"0.1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"lre_assess_wages","arguments":sample}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"lre_assess_wages","arguments":unknown}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"lre_assess_wages","arguments":forged}}),
    ];
    {
        let mut stdin = child.stdin.take().unwrap();
        for msg in messages { writeln!(stdin,"{}",msg).unwrap(); }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    let replies: Vec<Value> = text.lines().map(|line|serde_json::from_str(line).unwrap()).collect();
    assert_eq!(replies.len(),5);
    for (idx,r) in replies.iter().enumerate(){assert_eq!(r["id"],idx+1);}
    assert_eq!(replies[0]["result"]["protocolVersion"],manifest["transport"]["protocol_version"]);
    let tool = &replies[1]["result"]["tools"][0];
    assert_eq!(tool["name"],manifest["tool"]["name"]);
    assert_eq!(tool["description"],manifest["tool"]["description"]);
    let result = &replies[2]["result"]["structuredContent"];
    assert_eq!(result["reported_difference_fen"],300000);
    assert!(result["verified_claim_fen"].is_null());
    assert_eq!(result["legal_determination"],false);
    let missing = &replies[3]["result"]["structuredContent"];
    assert!(missing["reported_difference_fen"].is_null());
    assert!(missing["actions"].as_array().unwrap().contains(&json!("review_award_deadline_immediately")));
    assert_eq!(replies[4]["result"]["isError"],true);
}
