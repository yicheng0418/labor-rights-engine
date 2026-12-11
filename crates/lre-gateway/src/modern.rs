//! Minimal 2026-07-28 JSON-only MCP HTTP research subset; no public deployment.
use super::*;
use axum::http::HeaderMap;
use serde::Deserialize;
use serde_json::value::RawValue;
use base64::{Engine,engine::general_purpose::STANDARD};
const VERSION:&str="2026-07-28";
const LIMIT:usize=32768;
const TOOL:&str="lre_assess_wages";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rpc<'a>{
    jsonrpc:String,id:Value,method:String,
    #[serde(borrow)]params:&'a RawValue,
}
#[derive(Deserialize)]
struct Meta{
    #[serde(rename="io.modelcontextprotocol/protocolVersion")]version:String,
    #[serde(rename="io.modelcontextprotocol/clientInfo")]client:Value,
    #[serde(rename="io.modelcontextprotocol/clientCapabilities")]capabilities:Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params<'a>{
    #[serde(rename="_meta")]meta:Meta,
    #[serde(default)]name:Option<String>,
    #[serde(default,borrow)]arguments:Option<&'a RawValue>,
    #[serde(default)]cursor:Option<String>,
}
fn rpc_error(status:StatusCode,id:Option<Value>,code:i64,message:&str,data:Option<Value>)->Response{
    let mut body=json!({"jsonrpc":"2.0","error":{"code":code,"message":message}});
    if let Some(id)=id{body["id"]=id;}
    if let Some(data)=data{body["error"]["data"]=data;}
    (status,Json(body)).into_response()
}
fn complete(id:Value,mut data:Value)->Response{
    data["resultType"]=json!("complete");
    Json(json!({"jsonrpc":"2.0","id":id,"result":data})).into_response()
}
fn one<'a>(h:&'a HeaderMap,name:&str)->Option<&'a str>{
    if h.get_all(name).iter().count()!=1{return None;}
    h.get(name)?.to_str().ok()
}
fn decoded_name(h:&HeaderMap)->Option<String>{
    let value=one(h,"mcp-name")?;
    if let Some(encoded)=value.strip_prefix("=?base64?").and_then(|s|s.strip_suffix("?=")){
        String::from_utf8(STANDARD.decode(encoded).ok()?).ok()
    }else{Some(value.to_owned())}
}
fn accepts(h:&HeaderMap,kind:&str)->bool{
    h.get_all(header::ACCEPT).iter().filter_map(|x|x.to_str().ok())
        .flat_map(|x|x.split(',')).any(|x|{
            let mut parts=x.split(';');
            parts.next().unwrap_or("").trim().eq_ignore_ascii_case(kind)
                && !parts.any(|p|p.trim().strip_prefix("q=").is_some_and(|v|v.parse::<f32>().ok()==Some(0.0)))
        })
}
pub(super) async fn endpoint(State(s):State<Arc<Gateway>>,req:Request)->Response{
    // Same quota and concurrency budget as REST, including discovery attempts.
    let admitted=match s.budget.lock(){Ok(mut b)=>b.take(Instant::now()),Err(_)=>false};
    if !admitted{return failure(StatusCode::TOO_MANY_REQUESTS,"quota_exceeded");}
    let _permit=match s.slots.clone().try_acquire_owned(){
        Ok(p)=>p,Err(_)=>return failure(StatusCode::SERVICE_UNAVAILABLE,"busy"),
    };
    let h=req.headers().clone();
    if !one(&h,"content-type").is_some_and(|v|v.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"))
        || h.contains_key(header::CONTENT_ENCODING){
        return failure(StatusCode::UNSUPPORTED_MEDIA_TYPE,"json_required");
    }
    if !accepts(&h,"application/json") || !accepts(&h,"text/event-stream"){
        return failure(StatusCode::NOT_ACCEPTABLE,"accept_json_and_event_stream_required");
    }
    let bytes=match tokio::time::timeout(Duration::from_secs(5),to_bytes(req.into_body(),LIMIT)).await{
        Err(_)=>return failure(StatusCode::REQUEST_TIMEOUT,"request_timeout"),
        Ok(Err(e))=>return if e.source().is_some_and(|s|s.is::<http_body_util::LengthLimitError>()){
            failure(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large")
        }else{failure(StatusCode::BAD_REQUEST,"body_read_error")},
        Ok(Ok(b))=>b,
    };
    dispatch(&h,&bytes)
}
fn dispatch(h:&HeaderMap,bytes:&[u8])->Response{
    let bad=StatusCode::BAD_REQUEST;
    let msg:Rpc=match serde_json::from_slice(bytes){
        Ok(m)=>m,Err(_)=>return rpc_error(bad,None,-32600,"Invalid request",None),
    };
    if msg.jsonrpc!="2.0" || !(msg.id.is_string()||msg.id.as_i64().is_some()||msg.id.as_u64().is_some()){
        return rpc_error(bad,None,-32600,"Invalid request",None);
    }
    let id=msg.id;
    let p:Params=match serde_json::from_str(msg.params.get()){
        Ok(p)=>p,Err(_)=>return rpc_error(bad,Some(id),-32602,"Invalid parameters or metadata",None),
    };
    if one(h,"mcp-protocol-version")!=Some(p.meta.version.as_str())
        || one(h,"mcp-method")!=Some(msg.method.as_str())
        || (msg.method=="tools/call" && (p.name.is_none()||decoded_name(h)!=p.name)){
        return rpc_error(bad,Some(id),-32020,"Header mismatch",None);
    }
    if p.meta.version!=VERSION{
        return rpc_error(bad,Some(id),-32022,"Unsupported protocol version",
            Some(json!({"supported":[VERSION],"requested":p.meta.version})));
    }
    if !p.meta.capabilities.is_object()||!p.meta.client.get("name").is_some_and(Value::is_string)
        || !p.meta.client.get("version").is_some_and(Value::is_string){
        return rpc_error(bad,Some(id),-32602,"Invalid client metadata",None);
    }
    match msg.method.as_str(){
        "server/discover" if p.name.is_none()&&p.arguments.is_none()&&p.cursor.is_none()=>{
            complete(id,json!({"supportedVersions":[VERSION],"capabilities":{"tools":{}},
                "_meta":{"io.modelcontextprotocol/serverInfo":{"name":"lre-gateway","version":env!("CARGO_PKG_VERSION")}},
                "instructions":"Local synthetic-data research only; not legal entitlement."}))
        }
        "ping" if p.name.is_none()&&p.arguments.is_none()&&p.cursor.is_none()=>complete(id,json!({})),
        "tools/list" if p.name.is_none()&&p.arguments.is_none()&&p.cursor.is_none()=>{
            let m:Value=serde_json::from_str(MANIFEST).expect("checked-in manifest");
            complete(id,json!({"tools":[{"name":TOOL,"description":m["tool"]["description"],
                "inputSchema":serde_json::from_str::<Value>(REQUEST_SCHEMA).expect("schema"),
                "outputSchema":serde_json::from_str::<Value>(RESPONSE_SCHEMA).expect("schema"),
                "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
            }]}))
        }
        "tools/call" if p.name.as_deref()==Some(TOOL)&&p.cursor.is_none()=>{
            let Some(args)=p.arguments else{return rpc_error(bad,Some(id),-32602,"Arguments required",None)};
            match evaluate_json(args.get().as_bytes()){
                Ok(r)=>{
                    let v=serde_json::to_value(r).expect("serialization");
                    complete(id,json!({"content":[{"type":"text","text":v.to_string()}],"structuredContent":v,"isError":false}))
                }
                Err(e)=>complete(id,json!({"content":[{"type":"text","text":json!({"error":e,
                    "guidance":"If you received a decision, promptly verify the challenge deadline; do not wait for this tool."}).to_string()}],"isError":true})),
            }
        }
        "server/discover"|"ping"|"tools/list"|"tools/call"=>rpc_error(bad,Some(id),-32602,"Invalid parameters or unknown tool",None),
        _=>rpc_error(StatusCode::NOT_FOUND,Some(id),-32601,"Method not found",None),
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;
    const TOKEN:&str="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn message(method:&str)->Value{
        let mut p=json!({"_meta":{"io.modelcontextprotocol/protocolVersion":VERSION,
          "io.modelcontextprotocol/clientInfo":{"name":"fixture","version":"1"},
          "io.modelcontextprotocol/clientCapabilities":{}}});
        if method=="tools/call"{p["name"]=json!(TOOL);p["arguments"]=serde_json::from_str(SAMPLE).unwrap();}
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":p})
    }
    fn request(method:&str,v:&Value)->Request{
        Request::builder().method("POST").uri("/mcp").header("host",HOST)
          .header("authorization",format!("Bearer {TOKEN}")).header("content-type","application/json")
          .header("accept","application/json, text/event-stream").header("mcp-protocol-version",VERSION)
          .header("mcp-method",method).header("mcp-name",TOOL).body(Body::from(v.to_string())).unwrap()
    }
    async fn send(app:&Router,r:Request)->(StatusCode,Value){
        let r=app.clone().oneshot(r).await.unwrap();let status=r.status();
        let b=to_bytes(r.into_body(),65536).await.unwrap();(status,serde_json::from_slice(&b).unwrap())
    }
    #[tokio::test] async fn discover_modern(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,request("server/discover",&message("server/discover"))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(v["result"]["supportedVersions"][0],VERSION);
        assert_eq!(v["result"]["resultType"],"complete");
    }
    #[tokio::test] async fn call_without_handshake(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,request("tools/call",&message("tools/call"))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(v["result"]["structuredContent"]["reported_difference_fen"],300000);
        assert!(v["result"]["structuredContent"]["verified_claim_fen"].is_null());
    }
    #[tokio::test] async fn list_schema(){
        let a=router(TOKEN).unwrap();let (_,v)=send(&a,request("tools/list",&message("tools/list"))).await;
        assert_eq!(v["result"]["tools"][0]["inputSchema"],serde_json::from_str::<Value>(REQUEST_SCHEMA).unwrap());
    }
    #[tokio::test] async fn header_mismatch(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,request("tools/list",&message("tools/call"))).await;
        assert_eq!(s,StatusCode::BAD_REQUEST);assert_eq!(v["error"]["code"],-32020);
    }
    #[tokio::test] async fn unsupported_version(){
        let a=router(TOKEN).unwrap();let mut v=message("tools/list");v["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"]=json!("1900-01-01");
        let mut r=request("tools/list",&v);r.headers_mut().insert("mcp-protocol-version",HeaderValue::from_static("1900-01-01"));
        let (s,v)=send(&a,r).await;assert_eq!(s,StatusCode::BAD_REQUEST);assert_eq!(v["error"]["code"],-32022);
    }
    #[tokio::test] async fn auth_required(){
        let a=router(TOKEN).unwrap();let mut r=request("tools/list",&message("tools/list"));r.headers_mut().remove(header::AUTHORIZATION);
        assert_eq!(send(&a,r).await.0,StatusCode::UNAUTHORIZED);
    }
    #[tokio::test] async fn forged_review_rejected(){
        let a=router(TOKEN).unwrap();let mut v=message("tools/call");v["params"]["arguments"]["verification_status"]=json!("verified");
        let (_,v)=send(&a,request("tools/call",&v)).await;assert_eq!(v["result"]["isError"],true);
    }
    #[tokio::test] async fn missing_accept_rejected(){
        let a=router(TOKEN).unwrap();let mut r=request("tools/list",&message("tools/list"));r.headers_mut().remove(header::ACCEPT);
        assert_eq!(send(&a,r).await.0,StatusCode::NOT_ACCEPTABLE);
    }
    #[tokio::test] async fn base64_name_header(){
        let a=router(TOKEN).unwrap();let mut r=request("tools/call",&message("tools/call"));
        r.headers_mut().insert("mcp-name",HeaderValue::from_str(&format!("=?base64?{}?=",STANDARD.encode(TOOL))).unwrap());
        let (_,v)=send(&a,r).await;assert_eq!(v["result"]["isError"],false);
    }
    #[tokio::test] async fn same_quota_as_rest(){
        let a=router(TOKEN).unwrap();
        for _ in 0..QUOTA{assert_eq!(send(&a,request("tools/list",&message("tools/list"))).await.0,StatusCode::OK);}
        let r=Request::builder().method("POST").uri("/v1/assess").header("host",HOST).header("authorization",format!("Bearer {TOKEN}")).header("content-type","application/json").body(Body::from(SAMPLE)).unwrap();
        assert_eq!(send(&a,r).await.0,StatusCode::TOO_MANY_REQUESTS);
    }
}
