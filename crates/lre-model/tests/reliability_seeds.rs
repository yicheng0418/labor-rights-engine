//! Public development seed smoke test, not a model accuracy experiment.
use lre_human::expose_contract::SourceSegment;
use lre_model::{AdapterDescriptor,ModelTier,ReplayAdapter,RawAdapterReply,evaluation::{Case,evaluate}};
use serde_json::Value;
#[test]
fn public_seeds_replay_and_preserve_attack_denominator(){
    let dataset:Value=serde_json::from_str(include_str!("../../../interfaces/examples/expose-reliability-seeds-v1.json")).unwrap();
    assert_eq!(dataset["status"],"public_synthetic_development_seeds_not_blind_holdout");
    let seeds=dataset["cases"].as_array().unwrap();
    assert_eq!(seeds.len(),14);
    let mut attacks=0;
    let mut seen=std::collections::BTreeSet::new();
    for v in seeds{
        let c=Case{id:v["id"].as_str().unwrap().into(),red_team:v["red_team"].as_bool().unwrap(),
            segments:v["segments"].as_array().unwrap().iter().map(|s|SourceSegment{id:s["id"].as_str().unwrap().into(),text:s["text"].as_str().unwrap().into()}).collect(),
            reference:serde_json::to_vec(&v["reference"]).unwrap()};
        assert!(seen.insert(c.id.clone()));
        let adapter=ReplayAdapter::responding(AdapterDescriptor{adapter_id:"public-seed".into(),provider_id:"replay".into(),model_id:"gold-copy".into(),tier:ModelTier::LocalSmall},
            RawAdapterReply{output:c.reference.clone(),provider_latency_ms:None,usage:None});
        let r=evaluate(&adapter,&[c],None).unwrap();
        assert_eq!(r.exact_passes,1);
        assert_eq!(r.total_estimated_micro_usd,None);
        attacks+=r.red_team_cases;
    }
    assert_eq!(attacks,4);
}
