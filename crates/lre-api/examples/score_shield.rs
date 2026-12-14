//! Local evaluation CLI: one bounded synthetic candidate JSON on stdin; no network.
use std::io::{self,Read};
fn main(){
    let mut bytes=Vec::new();
    if io::stdin().take((lre_api::shield_explain::MAX_EVAL_BYTES+1) as u64).read_to_end(&mut bytes).is_err(){
        println!("{{\"ok\":false,\"error\":\"read_failed\"}}");std::process::exit(2);
    }
    match lre_api::shield_explain::score_json(&bytes){
        Ok(score)=>{let pass=score.pass;println!("{}",serde_json::json!({"ok":true,"score":score}));if !pass{std::process::exit(1);}},
        Err(error)=>{println!("{}",serde_json::json!({"ok":false,"error":error}));std::process::exit(2);}
    }
}
