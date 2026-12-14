//! Offline benchmark utility. Public regression cases, not a hidden holdout.
use lre_api::shield_benchmark as b;
use serde_json::json;
fn main(){
    let a:Vec<_>=std::env::args().skip(1).collect();
    let split=match a.get(1).map(String::as_str){Some("dev")=>b::Split::Dev,Some("regression")=>b::Split::Regression,_=>{eprintln!("usage: shield_benchmark catalog|verify|audit|key dev|regression [index]");std::process::exit(2);}};
    match a.first().map(String::as_str){
        Some("catalog") if a.len()==2=>{
            for j in 0..split.len(){println!("{}",serde_json::to_string(&b::case(split,j).unwrap()).unwrap());}
        }
        Some("audit") if a.len()==3=>{
            let value=a[2].parse::<usize>().ok().and_then(|j|b::actual(split,j));
            match value{Some(v)=>println!("{v}"),None=>std::process::exit(2)}
        }
        Some("key") if a.len()==2=>{
            // Evaluator-only export; do not give this to model participants.
            let mut rows=Vec::new();
            for j in 0..split.len(){
                let actual=b::actual(split,j);let reference=b::reference(split,j);
                if actual.is_none()||actual!=reference{eprintln!("oracle mismatch");std::process::exit(1);}
                rows.push(json!({"case_id":b::case(split,j).unwrap().id,"claims":reference.unwrap()}));
            }
            for row in rows{println!("{row}");}
        }
        Some("verify") if a.len()==2=>{
            let mut failed=0;
            for j in 0..split.len(){let x=b::actual(split,j);if x.is_none()||x!=b::reference(split,j){failed+=1;}}
            println!("{}",json!({"split":split,"cases":split.len(),"oracle_mismatches":failed,"synthetic_only":true}));
            if failed>0{std::process::exit(1);}
        }
        _=>std::process::exit(2)
    }
}
