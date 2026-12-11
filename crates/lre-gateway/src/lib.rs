//! Authenticated loopback REST and modern MCP HTTP pre-release gateway.
#![forbid(unsafe_code)]
mod modern;
use axum::{
    body::to_bytes, extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next}, response::{IntoResponse, Response},
    routing::{get, post}, Json, Router,
};
use lre_api::{evaluate_json, ErrorCode, MAX_REQUEST_BYTES};
use serde_json::{json,Value};
use std::{error::Error, sync::{Arc,Mutex},time::{Duration,Instant}};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

pub const PORT:u16=8766;
const HOST:&str="127.0.0.1:8766";
const TOKEN_LEN:usize=64;
const WINDOW:Duration=Duration::from_secs(60);
const QUOTA:u32=60;
const MANIFEST:&str=include_str!("../../../interfaces/agent-tool.json");
const REQUEST_SCHEMA:&str=include_str!("../../../interfaces/schemas/reported-wage-request-v1.json");
const RESPONSE_SCHEMA:&str=include_str!("../../../interfaces/schemas/reported-wage-response-v1.json");

/// A local shared secret, not user identity or OAuth. Never log it.
struct Secret([u8;TOKEN_LEN]);
impl Secret {
    fn parse(token:&str)->Result<Self,&'static str>{
        if token.len()!=TOKEN_LEN || !token.bytes().all(|b|b.is_ascii_hexdigit()){
            return Err("gateway token must contain exactly 64 hexadecimal characters");
        }
        let mut value=[0;TOKEN_LEN];value.copy_from_slice(token.as_bytes());Ok(Self(value))
    }
    fn matches(&self,token:&str)->bool{
        token.len()==TOKEN_LEN && bool::from(self.0.as_slice().ct_eq(token.as_bytes()))
    }
}

struct Budget { start:Instant, used:u32 }
impl Budget {
    fn take(&mut self,now:Instant)->bool{
        if now.saturating_duration_since(self.start)>=WINDOW{
            self.start=now;self.used=0;
        }
        if self.used>=QUOTA{return false;}
        self.used+=1;true
    }
}
struct Gateway { secret:Secret, budget:Mutex<Budget>, slots:Arc<Semaphore> }

fn failure(status:StatusCode,code:&str)->Response{
    let mut r=(status,Json(json!({"error":code,
        "guidance":"If you have received a decision, promptly verify the applicable challenge deadline; do not wait for this tool."
    }))).into_response();
    if status==StatusCode::UNAUTHORIZED{
        r.headers_mut().insert(header::WWW_AUTHENTICATE,HeaderValue::from_static("Bearer"));
    }
    if status==StatusCode::TOO_MANY_REQUESTS{
        r.headers_mut().insert(header::RETRY_AFTER,HeaderValue::from_static("60"));
    }
    r
}

async fn protect(State(s):State<Arc<Gateway>>,req:Request,next:Next)->Response{
    let h=req.headers();
    let local=h.get_all(header::HOST).iter().count()==1
        && h.get(header::HOST).and_then(|v|v.to_str().ok())==Some(HOST)
        && !h.contains_key(header::ORIGIN);
    let authorized=h.get_all(header::AUTHORIZATION).iter().count()==1
        && h.get(header::AUTHORIZATION).and_then(|v|v.to_str().ok())
            .and_then(|v|v.strip_prefix("Bearer ")).is_some_and(|t|s.secret.matches(t));
    let mut res=if !local{failure(StatusCode::FORBIDDEN,"local_origin_required")}
        else if !authorized{failure(StatusCode::UNAUTHORIZED,"authorization_required")}
        else{next.run(req).await};
    res.headers_mut().insert(header::CACHE_CONTROL,HeaderValue::from_static("no-store"));
    res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS,HeaderValue::from_static("nosniff"));
    res
}
async fn health()->impl IntoResponse{
    Json(json!({"status":"ok","mode":"local_research_only","remote_mcp":false,"local_mcp_http":true,
        "legal_validation":false,"version":env!("CARGO_PKG_VERSION")}))
}
async fn tools()->impl IntoResponse{
    let m:Value=serde_json::from_str(MANIFEST).expect("checked-in manifest");
    Json(json!({"status":"local_research_only","tools":[{
        "name":m["tool"]["name"],"description":m["tool"]["description"],
        "inputSchema":serde_json::from_str::<Value>(REQUEST_SCHEMA).expect("checked-in schema"),
        "outputSchema":serde_json::from_str::<Value>(RESPONSE_SCHEMA).expect("checked-in schema"),
        "method":"POST","path":"/v1/assess"
    }]}))
}
async fn assess(State(s):State<Arc<Gateway>>,req:Request)->Response{
    // Budget covers all authenticated assessment attempts including invalid inputs.
    let admitted=match s.budget.lock(){Ok(mut b)=>b.take(Instant::now()),Err(_)=>false};
    if !admitted{return failure(StatusCode::TOO_MANY_REQUESTS,"quota_exceeded");}
    let _permit=match s.slots.clone().try_acquire_owned(){
        Ok(p)=>p,Err(_)=>return failure(StatusCode::SERVICE_UNAVAILABLE,"busy"),
    };
    let h=req.headers();
    if h.get_all(header::CONTENT_TYPE).iter().count()!=1
        || !h.get(header::CONTENT_TYPE).and_then(|v|v.to_str().ok()).is_some_and(
            |v|v.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"))
        || h.contains_key(header::CONTENT_ENCODING){
        return failure(StatusCode::UNSUPPORTED_MEDIA_TYPE,"json_required");
    }
    if h.get(header::CONTENT_LENGTH).and_then(|v|v.to_str().ok())
        .and_then(|v|v.parse::<u64>().ok()).is_some_and(|n|n>MAX_REQUEST_BYTES as u64){
        return failure(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large");
    }
    let bytes=match tokio::time::timeout(Duration::from_secs(5),to_bytes(req.into_body(),MAX_REQUEST_BYTES)).await{
        Err(_)=>return failure(StatusCode::REQUEST_TIMEOUT,"request_timeout"),
        Ok(Err(e))=>{
            if e.source().is_some_and(|s|s.is::<http_body_util::LengthLimitError>()){
                return failure(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large");
            }
            return failure(StatusCode::BAD_REQUEST,"body_read_error");
        }
        Ok(Ok(b))=>b,
    };
    match evaluate_json(&bytes){
        Ok(r)=>Json(r).into_response(),
        Err(e)=>{
            let (status,code)=match e{
                ErrorCode::RequestTooLarge=>(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large"),
                ErrorCode::InvalidJsonOrShape=>(StatusCode::BAD_REQUEST,"invalid_json_or_shape"),
                ErrorCode::UnsupportedVersion=>(StatusCode::UNPROCESSABLE_ENTITY,"unsupported_version"),
                ErrorCode::UnsupportedCurrency=>(StatusCode::UNPROCESSABLE_ENTITY,"unsupported_currency"),
                ErrorCode::InvalidDate=>(StatusCode::UNPROCESSABLE_ENTITY,"invalid_date"),
                ErrorCode::InvalidPeriod=>(StatusCode::UNPROCESSABLE_ENTITY,"invalid_period"),
                ErrorCode::AmountOutOfRange=>(StatusCode::UNPROCESSABLE_ENTITY,"amount_out_of_range"),
            };
            failure(status,code)
        }
    }
}
async fn not_found()->Response{failure(StatusCode::NOT_FOUND,"not_found")}
async fn wrong_method()->Response{failure(StatusCode::METHOD_NOT_ALLOWED,"method_not_allowed")}

pub fn router(token:&str)->Result<Router,&'static str>{
    let state=Arc::new(Gateway{secret:Secret::parse(token)?,
        budget:Mutex::new(Budget{start:Instant::now(),used:0}),
        slots:Arc::new(Semaphore::new(16))});
    Ok(Router::new().route("/v1/health",get(health)).route("/v1/tools",get(tools))
        .route("/v1/assess",post(assess)).route("/mcp",post(modern::endpoint)).fallback(not_found)
        .method_not_allowed_fallback(wrong_method).with_state(state.clone())
        .layer(middleware::from_fn_with_state(state,protect)))
}

pub async fn run(token:&str)->std::io::Result<()>{
    let app=router(token).map_err(|e|std::io::Error::new(std::io::ErrorKind::InvalidInput,e))?;
    let listener=tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,PORT)).await?;
    axum::serve(listener,app).await
}

#[cfg(test)]
mod tests{
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;
    const TOKEN:&str="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn req(method:&str,path:&str,body:&str,token:Option<&str>)->Request{
        let mut b=Request::builder().method(method).uri(path).header(header::HOST,HOST)
            .header(header::CONTENT_TYPE,"application/json");
        if let Some(t)=token{b=b.header(header::AUTHORIZATION,format!("Bearer {t}"));}
        b.body(Body::from(body.to_owned())).unwrap()
    }
    async fn send(app:&Router,r:Request)->(StatusCode,Value){
        let res=app.clone().oneshot(r).await.unwrap();
        let status=res.status();
        assert_eq!(res.headers()[header::CACHE_CONTROL],"no-store");
        let bytes=to_bytes(res.into_body(),65536).await.unwrap();
        (status,serde_json::from_slice(&bytes).unwrap())
    }
    #[test]fn invalid_token_config(){
        assert!(router("").is_err());assert!(router("short").is_err());
        assert!(router(&"x".repeat(64)).is_err());
    }
    #[test]fn quota_window_resets(){
        let now=Instant::now();let mut b=Budget{start:now,used:0};
        for _ in 0..QUOTA{assert!(b.take(now));}
        assert!(!b.take(now));assert!(b.take(now+WINDOW));
    }
    #[tokio::test]async fn authorization_required(){
        let a=router(TOKEN).unwrap();
        for t in [None,Some("wrong"),Some(&"f".repeat(64))]{
            let (s,v)=send(&a,req("POST","/v1/assess",SAMPLE,t)).await;
            assert_eq!(s,StatusCode::UNAUTHORIZED);assert!(!v.to_string().contains(TOKEN));
        }
    }
    #[tokio::test]async fn duplicate_authorization_rejected(){
        let a=router(TOKEN).unwrap();let mut r=req("GET","/v1/health","",Some(TOKEN));
        r.headers_mut().append(header::AUTHORIZATION,HeaderValue::from_static("Bearer wrong"));
        assert_eq!(send(&a,r).await.0,StatusCode::UNAUTHORIZED);
    }
    #[tokio::test]async fn local_host_and_origin_required(){
        let a=router(TOKEN).unwrap();
        let mut r=req("GET","/v1/health","",Some(TOKEN));
        r.headers_mut().insert(header::HOST,HeaderValue::from_static("example.org"));
        assert_eq!(send(&a,r).await.0,StatusCode::FORBIDDEN);
        let mut r=req("GET","/v1/health","",Some(TOKEN));
        r.headers_mut().insert(header::ORIGIN,HeaderValue::from_static("https://example.org"));
        assert_eq!(send(&a,r).await.0,StatusCode::FORBIDDEN);
    }
    #[tokio::test]async fn authorized_discovery(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,req("GET","/v1/tools","",Some(TOKEN))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(v["tools"][0]["name"],"lre_assess_wages");
        assert_eq!(v["tools"][0]["path"],"/v1/assess");
        assert_eq!(v["tools"][0]["inputSchema"],serde_json::from_str::<Value>(REQUEST_SCHEMA).unwrap());
    }
    #[tokio::test]async fn successful_call_stays_unverified(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,req("POST","/v1/assess",SAMPLE,Some(TOKEN))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(v["reported_difference_fen"],300000);
        assert!(v["verified_claim_fen"].is_null());assert_eq!(v["legal_determination"],false);
    }
    #[tokio::test]async fn forged_verification_denied(){
        let a=router(TOKEN).unwrap();let mut v:Value=serde_json::from_str(SAMPLE).unwrap();
        v["verification_status"]=json!("verified");
        assert_eq!(send(&a,req("POST","/v1/assess",&v.to_string(),Some(TOKEN))).await.0,StatusCode::BAD_REQUEST);
    }
    #[tokio::test]async fn oversized_and_encoded_rejected(){
        let a=router(TOKEN).unwrap();
        assert_eq!(send(&a,req("POST","/v1/assess",&"x".repeat(MAX_REQUEST_BYTES+1),Some(TOKEN))).await.0,StatusCode::PAYLOAD_TOO_LARGE);
        let mut r=req("POST","/v1/assess",SAMPLE,Some(TOKEN));
        r.headers_mut().insert(header::CONTENT_ENCODING,HeaderValue::from_static("gzip"));
        assert_eq!(send(&a,r).await.0,StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    #[tokio::test]async fn rate_limit_shared_across_requests(){
        let a=router(TOKEN).unwrap();
        for _ in 0..QUOTA{
            assert_eq!(send(&a,req("POST","/v1/assess","invalid",Some(TOKEN))).await.0,StatusCode::BAD_REQUEST);
        }
        assert_eq!(send(&a,req("POST","/v1/assess",SAMPLE,Some(TOKEN))).await.0,StatusCode::TOO_MANY_REQUESTS);
    }
    #[tokio::test]async fn health_is_not_public_deployment(){
        let a=router(TOKEN).unwrap();let (s,v)=send(&a,req("GET","/v1/health","",Some(TOKEN))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(v["remote_mcp"],false);assert_eq!(v["legal_validation"],false);
    }
    #[tokio::test]async fn urgent_review_and_no_secret_echo(){
        let a=router(TOKEN).unwrap();let mut v:Value=serde_json::from_str(SAMPLE).unwrap();
        v["reported_due_fen"]=Value::Null;v["stage"]=json!("award_received");
        let (_,v)=send(&a,req("POST","/v1/assess",&v.to_string(),Some(TOKEN))).await;
        assert!(v["actions"].as_array().unwrap().contains(&json!("review_award_deadline_immediately")));
        let (_,v)=send(&a,req("POST","/v1/assess","synthetic-private-marker",Some(TOKEN))).await;
        assert!(!v.to_string().contains("synthetic-private-marker"));
    }
}
