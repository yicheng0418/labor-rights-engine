//! Loopback-only research HTTP adapter. Not production-ready.
#![forbid(unsafe_code)]
use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use lre_api::{evaluate_json, ErrorCode, MAX_REQUEST_BYTES};
use serde_json::json;
use std::{error::Error, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

pub const PORT: u16 = 8765;
const HOST: &str = "127.0.0.1:8765";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_ACTIVE: usize = 16;

fn error(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({
        "error":code,
        "guidance":"If you have received a decision, promptly verify the applicable challenge deadline; do not wait for this tool."
    }))).into_response()
}
async fn guard(req: Request, next: Next) -> Response {
    // Reject browsers' cross-origin requests and non-loopback Host values,
    // including DNS rebinding attempts. This is not authentication.
    let allowed = req.headers().get_all(header::HOST).iter().count() == 1
        && req.headers().get(header::HOST).and_then(|v| v.to_str().ok()) == Some(HOST)
        && !req.headers().contains_key(header::ORIGIN);
    let mut res = if allowed {
        next.run(req).await
    } else {
        error(StatusCode::FORBIDDEN, "local_origin_required")
    };
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    res
}
async fn health() -> impl IntoResponse {
    Json(json!({"status":"ok","service":"lre-http","version":env!("CARGO_PKG_VERSION"),
        "mode":"local_research","legal_validation":false}))
}
async fn assess(State(slots): State<Arc<Semaphore>>, req: Request) -> Response {
    let _permit = match slots.try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return error(StatusCode::SERVICE_UNAVAILABLE,"busy"),
    };
    let content_type = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    if req.headers().get_all(header::CONTENT_TYPE).iter().count()!=1
        || !content_type.is_some_and(|v| v.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"))
        || req.headers().contains_key(header::CONTENT_ENCODING) {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE,"json_required");
    }
    if req.headers().get(header::CONTENT_LENGTH).and_then(|v|v.to_str().ok())
        .and_then(|v|v.parse::<u64>().ok()).is_some_and(|v|v>MAX_REQUEST_BYTES as u64) {
        return error(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large");
    }
    let bytes = match tokio::time::timeout(REQUEST_TIMEOUT,to_bytes(req.into_body(),MAX_REQUEST_BYTES)).await {
        Err(_) => return error(StatusCode::REQUEST_TIMEOUT,"request_timeout"),
        Ok(Err(e)) => {
            if e.source().is_some_and(|s|s.is::<http_body_util::LengthLimitError>()) {
                return error(StatusCode::PAYLOAD_TOO_LARGE,"request_too_large");
            }
            return error(StatusCode::BAD_REQUEST,"body_read_error");
        }
        Ok(Ok(b)) => b,
    };
    match evaluate_json(&bytes) {
        Ok(r) => Json(r).into_response(),
        Err(e) => {
            let (status,code) = match e {
                ErrorCode::RequestTooLarge => (StatusCode::PAYLOAD_TOO_LARGE,"request_too_large"),
                ErrorCode::InvalidJsonOrShape => (StatusCode::BAD_REQUEST,"invalid_json_or_shape"),
                ErrorCode::UnsupportedVersion => (StatusCode::UNPROCESSABLE_ENTITY,"unsupported_version"),
                ErrorCode::UnsupportedCurrency => (StatusCode::UNPROCESSABLE_ENTITY,"unsupported_currency"),
                ErrorCode::InvalidDate => (StatusCode::UNPROCESSABLE_ENTITY,"invalid_date"),
                ErrorCode::InvalidPeriod => (StatusCode::UNPROCESSABLE_ENTITY,"invalid_period"),
                ErrorCode::AmountOutOfRange => (StatusCode::UNPROCESSABLE_ENTITY,"amount_out_of_range"),
            };
            error(status,code)
        }
    }
}
async fn not_found() -> Response { error(StatusCode::NOT_FOUND,"not_found") }
async fn method_not_allowed() -> Response { error(StatusCode::METHOD_NOT_ALLOWED,"method_not_allowed") }

pub fn router() -> Router {
    Router::new()
        .route("/v1/health",get(health))
        .route("/v1/assess",post(assess))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(Arc::new(Semaphore::new(MAX_ACTIVE)))
        .layer(middleware::from_fn(guard))
}

/// Fixed IPv4 loopback address; no public-bind option.
pub async fn run() -> std::io::Result<()> {
    let listener=tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,PORT)).await?;
    axum::serve(listener,router()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request as HttpRequest};
    use tower::ServiceExt;
    use serde_json::Value;
    const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");
    fn req(method:Method,path:&str,body:Body)->HttpRequest<Body>{
        HttpRequest::builder().method(method).uri(path).header(header::HOST,HOST)
            .header(header::CONTENT_TYPE,"application/json").body(body).unwrap()
    }
    async fn send(r:HttpRequest<Body>)->(StatusCode,Value){
        let res=router().oneshot(r).await.unwrap();
        let status=res.status();
        assert_eq!(res.headers()[header::CACHE_CONTROL],"no-store");
        assert_eq!(res.headers()[header::X_CONTENT_TYPE_OPTIONS],"nosniff");
        let b=to_bytes(res.into_body(),32768).await.unwrap();
        (status,serde_json::from_slice(&b).unwrap())
    }
    #[tokio::test] async fn health_reports_research_only(){
        let (s,j)=send(req(Method::GET,"/v1/health",Body::empty())).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(j["legal_validation"],false);
    }
    #[tokio::test] async fn valid_assessment(){
        let (s,j)=send(req(Method::POST,"/v1/assess",Body::from(SAMPLE))).await;
        assert_eq!(s,StatusCode::OK);assert_eq!(j["reported_difference_fen"],300000);
        assert!(j["verified_claim_fen"].is_null());assert_eq!(j["legal_determination"],false);
    }
    #[tokio::test] async fn malformed_json_fixed_error(){
        let (s,j)=send(req(Method::POST,"/v1/assess",Body::from("private-secret"))).await;
        assert_eq!(s,StatusCode::BAD_REQUEST);assert_eq!(j["error"],"invalid_json_or_shape");
        assert!(!j.to_string().contains("private-secret"));
    }
    #[tokio::test] async fn forged_review_rejected(){
        let mut j:Value=serde_json::from_str(SAMPLE).unwrap();j["verified"]=json!(true);
        let (s,_)=send(req(Method::POST,"/v1/assess",Body::from(j.to_string()))).await;
        assert_eq!(s,StatusCode::BAD_REQUEST);
    }
    #[tokio::test] async fn invalid_period_rejected(){
        let mut j:Value=serde_json::from_str(SAMPLE).unwrap();j["period_end"]=json!("2027-01-01");
        let (s,j)=send(req(Method::POST,"/v1/assess",Body::from(j.to_string()))).await;
        assert_eq!(s,StatusCode::UNPROCESSABLE_ENTITY);assert_eq!(j["error"],"invalid_period");
    }
    #[tokio::test] async fn oversized_body_without_length(){
        let (s,j)=send(req(Method::POST,"/v1/assess",Body::from(vec![b' ';MAX_REQUEST_BYTES+1]))).await;
        assert_eq!(s,StatusCode::PAYLOAD_TOO_LARGE);assert_eq!(j["error"],"request_too_large");
    }
    #[tokio::test] async fn oversized_declared_length(){
        let mut r=req(Method::POST,"/v1/assess",Body::empty());
        r.headers_mut().insert(header::CONTENT_LENGTH,HeaderValue::from_static("8193"));
        assert_eq!(send(r).await.0,StatusCode::PAYLOAD_TOO_LARGE);
    }
    #[tokio::test] async fn wrong_media_type(){
        let mut r=req(Method::POST,"/v1/assess",Body::from(SAMPLE));
        r.headers_mut().insert(header::CONTENT_TYPE,HeaderValue::from_static("text/plain"));
        assert_eq!(send(r).await.0,StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    #[tokio::test] async fn encoded_body_rejected(){
        let mut r=req(Method::POST,"/v1/assess",Body::from(SAMPLE));
        r.headers_mut().insert(header::CONTENT_ENCODING,HeaderValue::from_static("gzip"));
        assert_eq!(send(r).await.0,StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    #[tokio::test] async fn host_and_origin_rejected(){
        let mut r=req(Method::GET,"/v1/health",Body::empty());
        r.headers_mut().insert(header::HOST,HeaderValue::from_static("example.com"));
        assert_eq!(send(r).await.0,StatusCode::FORBIDDEN);
        let mut r=req(Method::GET,"/v1/health",Body::empty());
        r.headers_mut().insert(header::ORIGIN,HeaderValue::from_static("https://example.com"));
        assert_eq!(send(r).await.0,StatusCode::FORBIDDEN);
    }
    #[tokio::test] async fn missing_host_rejected(){
        let mut r=req(Method::GET,"/v1/health",Body::empty());r.headers_mut().remove(header::HOST);
        assert_eq!(send(r).await.0,StatusCode::FORBIDDEN);
    }
    #[tokio::test] async fn missing_amount_preserves_urgent_review(){
        let mut j:Value=serde_json::from_str(SAMPLE).unwrap();j["reported_due_fen"]=Value::Null;
        j["stage"]=json!("award_received");
        let (s,j)=send(req(Method::POST,"/v1/assess",Body::from(j.to_string()))).await;
        assert_eq!(s,StatusCode::OK);
        assert!(j["actions"].as_array().unwrap().contains(&json!("review_award_deadline_immediately")));
    }
    #[tokio::test] async fn missing_route_and_wrong_method(){
        assert_eq!(send(req(Method::GET,"/unknown",Body::empty())).await.0,StatusCode::NOT_FOUND);
        assert_eq!(send(req(Method::GET,"/v1/assess",Body::empty())).await.0,StatusCode::METHOD_NOT_ALLOWED);
    }
    #[tokio::test] async fn actual_loopback_http(){
        use tokio::io::{AsyncReadExt,AsyncWriteExt};
        let listener=tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,0)).await.unwrap();
        let addr=listener.local_addr().unwrap();
        let task=tokio::spawn(async move {axum::serve(listener,router()).await.unwrap()});
        let result=tokio::time::timeout(Duration::from_secs(5),async {
            let mut s=tokio::net::TcpStream::connect(addr).await.unwrap();
            let raw=format!("POST /v1/assess HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",HOST,SAMPLE.len(),SAMPLE);
            s.write_all(raw.as_bytes()).await.unwrap();
            let mut out=Vec::new();s.read_to_end(&mut out).await.unwrap();
            String::from_utf8(out).unwrap()
        }).await;
        task.abort();
        let out=result.unwrap();
        assert!(out.starts_with("HTTP/1.1 200"));
        assert!(out.contains("\"reported_difference_fen\":300000"));
    }
}
