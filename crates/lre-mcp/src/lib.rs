//! Minimal local stdio MCP research adapter for the 2025-11-25 lifecycle.
//! No network, filesystem access, tool-side AI calls, or verified fact creation.
#![forbid(unsafe_code)]
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value};
use std::io::{self, BufRead, Write};

pub const PROTOCOL: &str = "2025-11-25";
pub const MAX_LINE_BYTES: usize = 32768;
const TOOL: &str = "lre_assess_wages";
const SHIELD_TOOL:&str="lre_demo_shield_audit";
const SHIELD_REQUEST:&str=include_str!("../../../interfaces/schemas/shield-fixture-request-v1.json");
const SHIELD_RESPONSE:&str=include_str!("../../../interfaces/schemas/shield-fixture-response-v1.json");
const AGENT_MANIFEST: &str = include_str!("../../../interfaces/agent-tool.json");
const REQUEST_SCHEMA: &str = include_str!("../../../interfaces/schemas/reported-wage-request-v1.json");
const RESPONSE_SCHEMA: &str = include_str!("../../../interfaces/schemas/reported-wage-response-v1.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message<'a> {
    jsonrpc: String,
    #[serde(default, borrow)]
    id: Option<&'a RawValue>,
    method: String,
    #[serde(default, borrow)]
    params: Option<&'a RawValue>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Call<'a> {
    name: String,
    #[serde(borrow)]
    arguments: &'a RawValue,
    #[serde(default, rename="_meta")]
    _meta: Option<Value>,
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
struct Initialize {
    protocol_version: String,
    capabilities: Value,
    client_info: Value,
}

#[derive(Default)]
pub struct Session { state: u8 }
fn result(id: Value, value: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":value})
}
fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn schema(raw:&str)->Value { serde_json::from_str(raw).expect("checked-in schema") }
fn tool()->Value {
    json!({
        "name":TOOL,
        "description":schema(AGENT_MANIFEST)["tool"]["description"],
        "inputSchema":schema(REQUEST_SCHEMA),
        "outputSchema":schema(RESPONSE_SCHEMA),
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
    })
}

fn shield_tool()->Value{
    json!({"name":SHIELD_TOOL,"description":"Run a fixed fictional Shield audit fixture. Never input real worker data or treat results as real evidence or legal findings.",
        "inputSchema":schema(SHIELD_REQUEST),"outputSchema":schema(SHIELD_RESPONSE),
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}})
}
impl Session {
    pub fn handle(&mut self, line: &[u8]) -> Option<Value> {
        if line.len()>MAX_LINE_BYTES {return Some(error(Value::Null,-32600,"Message too large"));}
        // Typed envelope and RawValue arguments avoid silently collapsing duplicate keys.
        if serde_json::from_slice::<&RawValue>(line).is_err() {
            return Some(error(Value::Null,-32700,"Parse error"));
        }
        let m:Message=match serde_json::from_slice(line) {
            Ok(m)=>m,Err(_)=>return Some(error(Value::Null,-32600,"Invalid request")),
        };
        let id=m.id.map(|x|serde_json::from_str::<Value>(x.get()).expect("valid raw value"));
        if m.jsonrpc!="2.0" || id.as_ref().is_some_and(|v| !(v.is_string() || v.as_i64().is_some() || v.as_u64().is_some())) {
            return Some(error(Value::Null,-32600,"Invalid request"));
        }
        let Some(id)=id else {
            if m.method=="notifications/initialized" && self.state==1 {self.state=2;}
            // Never execute tools or reply to notifications.
            return None;
        };
        if m.method=="ping" {return Some(result(id,json!({})));}
        if m.method=="initialize" {
            if self.state!=0 {return Some(error(id,-32600,"Already initialized"));}
            let init:Initialize=match m.params.and_then(|p|serde_json::from_str(p.get()).ok()) {
                Some(p)=>p,None=>return Some(error(id,-32602,"Invalid initialize parameters")),
            };
            if init.protocol_version.is_empty() || !init.capabilities.is_object()
                || !init.client_info.get("name").is_some_and(Value::is_string)
                || !init.client_info.get("version").is_some_and(Value::is_string) {
                return Some(error(id,-32602,"Invalid initialize parameters"));
            }
            self.state=1;
            return Some(result(id,json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{}},
                "serverInfo":{"name":"lre-mcp","version":env!("CARGO_PKG_VERSION")},
                "instructions":"Local synthetic-data research only. Never present reported amounts as verified claims."})));
        }
        if m.method!="tools/list" && m.method!="tools/call" {
            return Some(error(id,-32601,"Method not found"));
        }
        if self.state!=2 {return Some(error(id,-32002,"Initialization incomplete"));}
        match m.method.as_str() {
            "tools/list"=>Some(result(id,json!({"tools":[tool(),shield_tool()]}))),
            "tools/call"=>{
                let c:Call=match m.params.and_then(|p|serde_json::from_str(p.get()).ok()){
                    Some(c)=>c,None=>return Some(error(id,-32602,"Invalid tool parameters")),
                };
                if c.name==SHIELD_TOOL{
                    return Some(match lre_api::shield_fixture::evaluate_json(c.arguments.get().as_bytes()){
                        Ok(r)=>{
                            let structured=serde_json::to_value(r).expect("fixture serialization");
                            result(id,json!({"content":[{"type":"text","text":structured.to_string()}],
                                "structuredContent":structured,"isError":false}))
                        }
                        Err(e)=>result(id,json!({"content":[{"type":"text","text":json!({"error":e,
                            "guidance":"Fixed fictional fixtures only; do not submit personal data."}).to_string()}],"isError":true})),
                    });
                }
                if c.name!=TOOL{return Some(error(id,-32602,"Unknown tool"));}
                match lre_api::evaluate_json(c.arguments.get().as_bytes()){
                    Ok(r)=>{
                        let structured=serde_json::to_value(r).expect("response serialization");
                        Some(result(id,json!({"content":[{"type":"text","text":structured.to_string()}],
                            "structuredContent":structured,"isError":false})))
                    }
                    Err(e)=>Some(result(id,json!({"content":[{"type":"text","text":json!({
                        "error":e,"guidance":"If you have received a decision, promptly verify the applicable challenge deadline; do not wait for this tool."
                    }).to_string()}],"isError":true}))),
                }
            }
            _=>unreachable!(),
        }
    }
}

/// Bound memory before a newline; oversized lines terminate the transport.
/// stdout is protocol only. Do not log input or expose raw parser errors.
pub fn serve<R:BufRead,W:Write>(mut input:R,mut output:W)->io::Result<()>{
    let mut session=Session::default();
    let mut line=Vec::new();
    loop{
        line.clear();
        let n=std::io::Read::take(&mut input,(MAX_LINE_BYTES+2) as u64).read_until(b'\n',&mut line)?;
        if n==0{return Ok(());}
        if line.last()==Some(&b'\n'){line.pop();}
        if line.last()==Some(&b'\r'){line.pop();}
        if line.len()>MAX_LINE_BYTES {
            serde_json::to_writer(&mut output,&error(Value::Null,-32600,"Message too large"))?;
            output.write_all(b"\n")?;output.flush()?;return Ok(());
        }
        if let Some(r)=session.handle(&line){
            serde_json::to_writer(&mut output,&r)?;
            output.write_all(b"\n")?;output.flush()?;
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn send(s:&mut Session,v:Value)->Value{s.handle(v.to_string().as_bytes()).unwrap()}
    fn init()->Value{json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL,"capabilities":{},"clientInfo":{"name":"test","version":"1"}}})}
    fn ready()->Session{
        let mut s=Session::default();
        assert_eq!(send(&mut s,init())["result"]["protocolVersion"],PROTOCOL);
        assert!(s.handle(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());s
    }
    fn call(a:Value)->Value{json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":TOOL,"arguments":a}})}
    fn sample()->Value{serde_json::from_str(SAMPLE).unwrap()}
    fn shield_call(a:Value)->Value{json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":SHIELD_TOOL,"arguments":a}})}
    fn fixture()->Value{json!({"schema_version":"1","mode":"synthetic_fixture","scenario":"deadline_conflict"})}
    #[test]fn shield_discovery(){let r=send(&mut ready(),json!({"jsonrpc":"2.0","id":4,"method":"tools/list"}));
        assert_eq!(r["result"]["tools"][1]["name"],SHIELD_TOOL);assert_eq!(r["result"]["tools"][1]["inputSchema"],schema(SHIELD_REQUEST));}
    #[test]fn shield_call_matches_api(){let a=fixture();let r=send(&mut ready(),shield_call(a.clone()));
        assert_eq!(r["result"]["isError"],false);assert_eq!(r["result"]["structuredContent"],serde_json::to_value(lre_api::shield_fixture::evaluate_json(a.to_string().as_bytes()).unwrap()).unwrap());}
    #[test]fn shield_forged_review_rejected(){let mut a=fixture();a["reviewed"]=json!(true);let r=send(&mut ready(),shield_call(a));assert_eq!(r["result"]["isError"],true);assert!(r["result"].get("structuredContent").is_none());}
    #[test]fn shield_duplicate_argument_rejected(){let raw=shield_call(fixture()).to_string().replacen("\"mode\":\"synthetic_fixture\"","\"mode\":\"synthetic_fixture\",\"mode\":\"synthetic_fixture\"",1);
        assert_eq!(raw.matches("\"mode\"").count(),2);assert_eq!(ready().handle(raw.as_bytes()).unwrap()["result"]["isError"],true);}
    #[test]fn handshake_and_list(){
        let mut s=ready();
        let r=send(&mut s,json!({"jsonrpc":"2.0","id":"list","method":"tools/list"}));
        assert_eq!(r["id"],"list");assert_eq!(r["result"]["tools"][0]["name"],TOOL);
        assert_eq!(r["result"]["tools"][0]["inputSchema"],schema(REQUEST_SCHEMA));
    }
    #[test] fn call_before_ready_rejected(){
        assert_eq!(send(&mut Session::default(),call(sample()))["error"]["code"],-32002);
    }
    #[test] fn reported_result_only(){
        let r=send(&mut ready(),call(sample()));
        let v=&r["result"]["structuredContent"];
        assert_eq!(v["reported_difference_fen"],300000);
        assert!(v["verified_claim_fen"].is_null());assert_eq!(v["legal_determination"],false);
        assert_eq!(r["result"]["isError"],false);
    }
    #[test] fn forged_review_error(){
        let mut a=sample();a["verification_status"]=json!("verified");
        let r=send(&mut ready(),call(a));assert_eq!(r["result"]["isError"],true);
        assert!(r["result"].get("structuredContent").is_none());
    }
    #[test] fn duplicate_argument_rejected(){
        let raw=call(sample()).to_string().replacen("\"currency\":\"CNY\"", "\"currency\":\"CNY\",\"currency\":\"CNY\"",1);
        assert!(serde_json::from_str::<Value>(&raw).is_ok());
        assert_eq!(raw.matches("\"currency\"").count(),2);
        let r=ready().handle(raw.as_bytes()).unwrap();assert_eq!(r["result"]["isError"],true);
    }
    #[test] fn unknown_tool(){
        let mut c=call(sample());c["params"]["name"]=json!("not_a_tool");
        assert_eq!(send(&mut ready(),c)["error"]["code"],-32602);
    }
    #[test] fn notification_no_execution_or_response(){
        let mut c=call(sample());c.as_object_mut().unwrap().remove("id");
        assert!(ready().handle(c.to_string().as_bytes()).is_none());
    }
    #[test] fn award_warning_survives_missing_amount(){
        let mut a=sample();a["reported_due_fen"]=Value::Null;a["stage"]=json!("award_received");
        let r=send(&mut ready(),call(a));
        assert!(r["result"]["structuredContent"]["actions"].as_array().unwrap().contains(&json!("review_award_deadline_immediately")));
    }
    #[test] fn malformed_no_raw_echo(){
        let r=ready().handle(b"private-invalid-content").unwrap();
        assert_eq!(r["error"]["code"],-32700);assert!(!r.to_string().contains("private-invalid-content"));
    }
    #[test] fn stdio_bounded_and_protocol_only(){
        let mut bytes=Vec::new();
        serve(std::io::Cursor::new(vec![b'x';MAX_LINE_BYTES+10]),&mut bytes).unwrap();
        let v:Value=serde_json::from_slice(&bytes).unwrap();assert_eq!(v["error"]["code"],-32600);
    }
}
