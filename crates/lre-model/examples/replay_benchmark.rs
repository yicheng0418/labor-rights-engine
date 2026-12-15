use lre_human::expose_contract::SourceSegment;
use lre_model::{
    AdapterDescriptor, AdapterRegistry, ModelExecutor, ModelTier, PricingSchedule,
    RawAdapterReply, ReplayAdapter, TokenUsage, UsageSource,
};
use serde_json::{json, Value};
use std::{error::Error, sync::Arc, time::Instant};

fn load_fixture() -> Result<(String, Vec<SourceSegment>, Vec<u8>), Box<dyn Error>> {
    let case_line = include_str!("../../../interfaces/examples/expose-narrative-eval-v1.jsonl")
        .lines()
        .find(|line| !line.trim().is_empty())
        .ok_or("evaluation fixture is empty")?;
    let case: Value = serde_json::from_str(case_line)?;
    let task_id = case["task_id"].as_str().ok_or("task_id missing")?.to_owned();
    let segments = case["segments"]
        .as_array()
        .ok_or("segments missing")?
        .iter()
        .map(|s| {
            Ok(SourceSegment {
                id: s["segment_id"].as_str().ok_or("segment_id missing")?.to_owned(),
                text: s["text"].as_str().ok_or("segment text missing")?.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

    let output_line = include_str!("../../../interfaces/examples/expose-narrative-reference-output-v1.jsonl")
        .lines()
        .find(|line| !line.trim().is_empty())
        .ok_or("reference output is empty")?;
    let row: Value = serde_json::from_str(output_line)?;
    let output = serde_json::to_vec(&row["output"])?;
    Ok((task_id, segments, output))
}

fn run_tier(
    registry: &AdapterRegistry,
    adapter_id: &str,
    tier: ModelTier,
    task_id: &str,
    segments: &[SourceSegment],
    pricing: &PricingSchedule,
) -> Result<Value, Box<dyn Error>> {
    let iterations = 100_u64;
    let start = Instant::now();
    let mut last = None;
    for _ in 0..iterations {
        last = Some(registry.execute(
            adapter_id,
            &ModelExecutor,
            task_id,
            segments,
            Some(pricing),
        )?);
    }
    let total_wall_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    let result = last.ok_or("no replay iterations completed")?;
    let usage = result.metrics.usage.ok_or("synthetic usage missing")?;
    let cost = result.metrics.cost_estimate.ok_or("synthetic cost missing")?;
    Ok(json!({
        "tier": format!("{tier:?}"),
        "iterations": iterations,
        "validated_facts": result.output.facts.len(),
        "local_total_wall_ms": total_wall_ms,
        "local_mean_wall_ms": total_wall_ms as f64 / iterations as f64,
        "adapter_reported_latency_ms_synthetic": result.metrics.provider_reported_latency_ms,
        "synthetic_input_tokens": usage.input_tokens,
        "synthetic_output_tokens": usage.output_tokens,
        "synthetic_cost_micro_usd_per_task": cost.micro_usd,
        "usage_source": "synthetic",
        "pricing_revision": pricing.revision,
        "warning": "Replay benchmark only. Not model inference latency, vendor pricing, accuracy or production throughput."
    }))
}

fn main() -> Result<(), Box<dyn Error>> {
    let (task_id, segments, output) = load_fixture()?;
    let mut registry = AdapterRegistry::default();
    let local = ReplayAdapter::responding(
        AdapterDescriptor {
            adapter_id: "replay-local-small".into(),
            provider_id: "local-replay".into(),
            model_id: "small-fixture-v1".into(),
            tier: ModelTier::LocalSmall,
        },
        RawAdapterReply {
            output: output.clone(),
            provider_latency_ms: Some(4),
            usage: Some(TokenUsage {
                input_tokens: 240,
                output_tokens: 130,
                source: UsageSource::Synthetic,
            }),
        },
    );
    let large = ReplayAdapter::responding(
        AdapterDescriptor {
            adapter_id: "replay-hosted-large".into(),
            provider_id: "hosted-replay".into(),
            model_id: "large-fixture-v1".into(),
            tier: ModelTier::HostedLarge,
        },
        RawAdapterReply {
            output,
            provider_latency_ms: Some(45),
            usage: Some(TokenUsage {
                input_tokens: 310,
                output_tokens: 180,
                source: UsageSource::Synthetic,
            }),
        },
    );
    registry.register(Arc::new(local))?;
    registry.register(Arc::new(large))?;

    let hypothetical_pricing = PricingSchedule {
        revision: "hypothetical-not-vendor-pricing-v1".into(),
        input_micro_usd_per_million_tokens: 1_000_000,
        output_micro_usd_per_million_tokens: 2_000_000,
    };

    let report = json!({
        "benchmark": "EXPOSE-006G local replay adapter",
        "mode": "synthetic_only",
        "task_id": task_id,
        "registered_adapters": registry.registered_adapters().iter().map(|d| json!({"adapter_id":d.adapter_id,"provider_id":d.provider_id,"model_id":d.model_id,"tier":format!("{:?}",d.tier)})).collect::<Vec<_>>(),
        "results": [
            run_tier(&registry, "replay-local-small", ModelTier::LocalSmall, &task_id, &segments, &hypothetical_pricing)?,
            run_tier(&registry, "replay-hosted-large", ModelTier::HostedLarge, &task_id, &segments, &hypothetical_pricing)?
        ],
        "automatic_fallback": false,
        "network_calls": 0,
        "real_user_data": false,
        "model_quality_evaluated": false
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
