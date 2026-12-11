//! Local smoke-test runner. Reads bounded JSON from stdin; no network.
use std::io::{self, Read};
fn main() {
    let mut bytes=Vec::new();
    if io::stdin().lock().take((lre_api::MAX_REQUEST_BYTES+1) as u64).read_to_end(&mut bytes).is_err() {
        eprintln!("input_read_error"); std::process::exit(2);
    }
    match lre_api::evaluate_json(&bytes) {
        Ok(r)=>println!("{}",serde_json::to_string_pretty(&r).expect("response serialization")),
        Err(e)=>{eprintln!("{}",serde_json::to_string(&e).expect("error serialization"));std::process::exit(2);}
    }
}
