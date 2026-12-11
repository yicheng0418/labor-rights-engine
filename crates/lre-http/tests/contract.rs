//! Contract drift checks against the checked-in OpenAPI and standalone schemas.
use axum::{body::{Body,to_bytes},http::{Request,StatusCode}};
use serde_json::Value;
use tower::ServiceExt;

fn parse(s:&str)->Value { serde_json::from_str(s).unwrap() }
const OPENAPI:&str=include_str!("../../../interfaces/openapi.json");
const REQUEST:&str=include_str!("../../../interfaces/schemas/reported-wage-request-v1.json");
const RESPONSE:&str=include_str!("../../../interfaces/schemas/reported-wage-response-v1.json");
const SAMPLE:&str=include_str!("../../../interfaces/examples/reported-wage-request.json");

#[test]
fn standalone_schemas_match_openapi(){
    let api=parse(OPENAPI);
    for (raw,name) in [(REQUEST,"ReportedRequest"),(RESPONSE,"ReportedResponse")] {
        let mut schema=parse(raw);
        schema.as_object_mut().unwrap().remove("$schema");
        assert_eq!(schema,api["components"]["schemas"][name]);
    }
}

async fn send(method:&str,path:&str,body:&str)->(StatusCode,Value){
    let req=Request::builder().method(method).uri(path)
        .header("host","127.0.0.1:8765").header("content-type","application/json")
        .body(Body::from(body.to_owned())).unwrap();
    let r=lre_http::router().oneshot(req).await.unwrap();
    let status=r.status();
    let bytes=to_bytes(r.into_body(),32768).await.unwrap();
    (status,serde_json::from_slice(&bytes).unwrap())
}

fn check_shape(value:&Value,schema:&Value){
    let object=value.as_object().unwrap();
    let properties=schema["properties"].as_object().unwrap();
    for key in schema["required"].as_array().unwrap(){
        assert!(object.contains_key(key.as_str().unwrap()));
    }
    if schema["additionalProperties"]==false {
        for key in object.keys(){assert!(properties.contains_key(key));}
    }
    for (key,v) in object {
        if let Some(s)=properties.get(key){
            if let Some(c)=s.get("const"){assert_eq!(v,c,"field {key}");}
            if let Some(choices)=s.get("enum").and_then(Value::as_array){assert!(choices.contains(v));}
            if let Some(choices)=s.pointer("/items/enum").and_then(Value::as_array){
                for item in v.as_array().unwrap(){assert!(choices.contains(item));}
            }
            if s["type"]=="null"{assert!(v.is_null());}
        }
    }
}

#[tokio::test]
async fn successful_response_matches_documented_shape(){
    let (status,body)=send("POST","/v1/assess",SAMPLE).await;
    assert_eq!(status,StatusCode::OK);
    check_shape(&body,&parse(RESPONSE));
    assert_eq!(body["reported_difference_fen"],300000);
}
#[tokio::test]
async fn health_matches_documented_shape(){
    let (status,body)=send("GET","/v1/health","").await;
    assert_eq!(status,StatusCode::OK);
    check_shape(&body,&parse(OPENAPI)["components"]["schemas"]["Health"]);
}
#[tokio::test]
async fn errors_match_documented_contract_without_echo(){
    let (status,body)=send("POST","/v1/assess","sensitive-invalid-input").await;
    assert_eq!(status,StatusCode::BAD_REQUEST);
    check_shape(&body,&parse(OPENAPI)["components"]["schemas"]["Error"]);
    assert_eq!(body["error"],"invalid_json_or_shape");
    assert!(!body.to_string().contains("sensitive-invalid-input"));
    assert!(!body["guidance"].as_str().unwrap().is_empty());
}
#[tokio::test]
async fn unknown_amount_and_award_prompt_match_contract(){
    let mut req=parse(SAMPLE);
    req["reported_due_fen"]=Value::Null;
    req["stage"]=Value::String("award_received".into());
    let (status,body)=send("POST","/v1/assess",&req.to_string()).await;
    assert_eq!(status,StatusCode::OK);
    check_shape(&body,&parse(RESPONSE));
    assert!(body["reported_difference_fen"].is_null());
    assert!(body["actions"].as_array().unwrap().contains(&Value::String("review_award_deadline_immediately".into())));
}
