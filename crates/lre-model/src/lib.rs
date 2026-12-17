//! EXPOSE-006G: provider-neutral model adapter boundary.
//! This crate contains no network client, API key handling, retries or automatic fallback. Linux synthetic metadata journal only.
#![forbid(unsafe_code)]

pub mod evaluation;
pub mod routing;
pub mod capability;
pub mod dispatch;
#[cfg(target_os = "linux")]
pub mod recovery;
#[cfg(target_os = "linux")]
pub mod controlled;

use lre_human::expose_contract::{
    validate_request_context, Error as ContractError, ModelOutput, SourceSegment,
    MAX_OUTPUT_BYTES,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::Instant,
};

pub const MAX_INPUT_BYTES: usize = 512 * 1024;
pub const SYSTEM_INSTRUCTION_VERSION: &str = "1";
pub const SYSTEM_INSTRUCTION: &str =
    include_str!("../../../docs/expose/model-instruction-v1.zh-CN.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelTier {
    LocalSmall,
    HostedSmall,
    HostedLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterDescriptor {
    pub adapter_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub tier: ModelTier,
}

impl AdapterDescriptor {
    fn valid(&self) -> bool {
        valid_label(&self.adapter_id) && valid_label(&self.provider_id) && valid_model_id(&self.model_id)
    }
}

fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn valid_model_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/:".contains(&b))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct InputSegment {
    pub segment_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct NarrativeInput {
    pub schema_version: &'static str,
    pub task_id: String,
    pub language: &'static str,
    pub segments: Vec<InputSegment>,
}

#[derive(Debug)]
pub struct ModelRequest {
    /// Structured, host-owned input. Segment text remains untrusted data.
    pub input: NarrativeInput,
    /// Fixed, versioned instruction. It is not assembled from user text.
    pub system_instruction: &'static str,
    pub system_instruction_version: &'static str,
    pub max_output_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageSource {
    Synthetic,
    ProviderReported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub source: UsageSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterError {
    Unavailable,
    Timeout,
    RateLimited,
    Rejected,
    Transport,
    InvalidConfiguration,
    Internal,
}

/// Raw response is moved through validation and is never included in execution metrics.
pub struct RawAdapterReply {
    pub output: Vec<u8>,
    pub provider_latency_ms: Option<u64>,
    pub usage: Option<TokenUsage>,
}

pub trait ModelAdapter: Send + Sync {
    fn descriptor(&self) -> &AdapterDescriptor;

    /// Implementations must not persist request text or raw model output.
    /// Real network adapters are intentionally not part of 006G.
    fn generate(&self, request: &ModelRequest) -> Result<RawAdapterReply, AdapterError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PricingSchedule {
    pub revision: String,
    /// Integer micro-USD per one million input tokens.
    pub input_micro_usd_per_million_tokens: u64,
    /// Integer micro-USD per one million output tokens.
    pub output_micro_usd_per_million_tokens: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostEstimate {
    pub micro_usd: u64,
    pub usage_source: UsageSource,
}

impl PricingSchedule {
    pub fn estimate(&self, usage: TokenUsage) -> Option<CostEstimate> {
        if !valid_label(&self.revision) {
            return None;
        }
        fn component(tokens: u64, rate: u64) -> Option<u64> {
            let numerator = u128::from(tokens)
                .checked_mul(u128::from(rate))?
                .checked_add(999_999)?;
            u64::try_from(numerator / 1_000_000).ok()
        }
        let input = component(
            usage.input_tokens,
            self.input_micro_usd_per_million_tokens,
        )?;
        let output = component(
            usage.output_tokens,
            self.output_micro_usd_per_million_tokens,
        )?;
        Some(CostEstimate {
            micro_usd: input.checked_add(output)?,
            usage_source: usage.source,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionMetrics {
    /// Locally measured adapter-call wall time; for replay this is not inference latency.
    pub adapter_wall_ms: u64,
    pub validation_wall_ms: u64,
    /// Unverified latency metadata returned by the provider adapter.
    pub provider_reported_latency_ms: Option<u64>,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub usage: Option<TokenUsage>,
    /// A rate-card estimate, not an invoice or a guaranteed vendor charge.
    pub cost_estimate: Option<CostEstimate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub descriptor: AdapterDescriptor,
    pub output: ModelOutput,
    pub metrics: ExecutionMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionError {
    InvalidDescriptor,
    InvalidContext(ContractError),
    InputTooLarge,
    InputSerialization,
    AdapterFailure(AdapterError),
    OutputTooLarge,
    ContractRejected(ContractError),
    NoAdapterRegistered,
    DuplicateAdapterId,
}

impl std::fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "model execution failed: {self:?}")
    }
}

impl std::error::Error for ExecutionError {}

pub struct ModelExecutor;

impl ModelExecutor {
    pub fn execute(
        &self,
        adapter: &dyn ModelAdapter,
        task_id: &str,
        segments: &[SourceSegment],
        pricing: Option<&PricingSchedule>,
    ) -> Result<ExecutionResult, ExecutionError> {
        if !adapter.descriptor().valid() {
            return Err(ExecutionError::InvalidDescriptor);
        }
        validate_request_context(task_id, segments)
            .map_err(ExecutionError::InvalidContext)?;

        let input = NarrativeInput {
            schema_version: "1",
            task_id: task_id.to_owned(),
            language: "zh-CN",
            segments: segments
                .iter()
                .map(|s| InputSegment {
                    segment_id: s.id.clone(),
                    text: s.text.clone(),
                })
                .collect(),
        };
        let input_bytes =
            serde_json::to_vec(&input).map_err(|_| ExecutionError::InputSerialization)?;
        if input_bytes.len() > MAX_INPUT_BYTES {
            return Err(ExecutionError::InputTooLarge);
        }

        let request = ModelRequest {
            input,
            system_instruction: SYSTEM_INSTRUCTION,
            system_instruction_version: SYSTEM_INSTRUCTION_VERSION,
            max_output_bytes: MAX_OUTPUT_BYTES,
        };

        let adapter_start = Instant::now();
        let reply = adapter
            .generate(&request)
            .map_err(ExecutionError::AdapterFailure)?;
        let adapter_wall_ms = elapsed_ms(adapter_start);
        if reply.output.len() > MAX_OUTPUT_BYTES {
            return Err(ExecutionError::OutputTooLarge);
        }

        let output_bytes = reply.output.len();
        let validation_start = Instant::now();
        let output = ModelOutput::validate(&reply.output, task_id, segments)
            .map_err(ExecutionError::ContractRejected)?;
        let validation_wall_ms = elapsed_ms(validation_start);

        let cost_estimate = match (pricing, reply.usage) {
            (Some(rate), Some(usage)) => rate.estimate(usage),
            _ => None,
        };

        Ok(ExecutionResult {
            descriptor: adapter.descriptor().clone(),
            output,
            metrics: ExecutionMetrics {
                adapter_wall_ms,
                validation_wall_ms,
                provider_reported_latency_ms: reply.provider_latency_ms,
                input_bytes: input_bytes.len(),
                output_bytes,
                usage: reply.usage,
                cost_estimate,
            },
        })
    }
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Exact adapter registry. The host selects adapter_id; tier is descriptive metadata.
/// Multiple providers/models may share the same tier. No automatic escalation or fallback.
#[derive(Default)]
pub struct AdapterRegistry {
    adapters: BTreeMap<String, Arc<dyn ModelAdapter>>,
}

impl AdapterRegistry {
    pub fn register(
        &mut self,
        adapter: Arc<dyn ModelAdapter>,
    ) -> Result<(), ExecutionError> {
        let descriptor = adapter.descriptor();
        if !descriptor.valid() {
            return Err(ExecutionError::InvalidDescriptor);
        }
        if self.adapters.contains_key(&descriptor.adapter_id) {
            return Err(ExecutionError::DuplicateAdapterId);
        }
        self.adapters.insert(descriptor.adapter_id.clone(), adapter);
        Ok(())
    }

    pub fn execute(
        &self,
        adapter_id: &str,
        executor: &ModelExecutor,
        task_id: &str,
        segments: &[SourceSegment],
        pricing: Option<&PricingSchedule>,
    ) -> Result<ExecutionResult, ExecutionError> {
        let adapter = self
            .adapters
            .get(adapter_id)
            .ok_or(ExecutionError::NoAdapterRegistered)?;
        executor.execute(adapter.as_ref(), task_id, segments, pricing)
    }

    pub fn registered_adapters(&self) -> Vec<AdapterDescriptor> {
        self.adapters.values().map(|a| a.descriptor().clone()).collect()
    }
}

/// Deterministic local-only adapter for contract and orchestration tests.
/// It never contacts a provider and must not be used to claim model quality.
pub struct ReplayAdapter {
    descriptor: AdapterDescriptor,
    result: Result<RawAdapterReply, AdapterError>,
}

impl ReplayAdapter {
    pub fn responding(
        descriptor: AdapterDescriptor,
        reply: RawAdapterReply,
    ) -> Self {
        Self {
            descriptor,
            result: Ok(reply),
        }
    }

    pub fn failing(
        descriptor: AdapterDescriptor,
        error: AdapterError,
    ) -> Self {
        Self {
            descriptor,
            result: Err(error),
        }
    }
}

impl ModelAdapter for ReplayAdapter {
    fn descriptor(&self) -> &AdapterDescriptor {
        &self.descriptor
    }

    fn generate(&self, _request: &ModelRequest) -> Result<RawAdapterReply, AdapterError> {
        match &self.result {
            Ok(reply) => Ok(RawAdapterReply {
                output: reply.output.clone(),
                provider_latency_ms: reply.provider_latency_ms,
                usage: reply.usage,
            }),
            Err(error) => Err(*error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn segments() -> Vec<SourceSegment> {
        vec![SourceSegment {
            id: "s1".into(),
            text: "我找工作交了两万元。".into(),
        }]
    }

    fn valid_output() -> Vec<u8> {
        json!({
            "schema_version":"1",
            "task_id":"task-1",
            "facts":[{
                "field":"recruitment_fee_paid",
                "value_text":"交了两万元",
                "polarity":"affirmed",
                "attribution":"first_person",
                "temporal":"past",
                "evidence":[{"segment_id":"s1","quote":"我找工作交了两万元"}]
            }],
            "abstentions":[],
            "open_questions":[]
        })
        .to_string()
        .into_bytes()
    }

    fn descriptor(adapter_id: &str, tier: ModelTier, provider: &str, model: &str) -> AdapterDescriptor {
        AdapterDescriptor {
            adapter_id: adapter_id.into(),
            provider_id: provider.into(),
            model_id: model.into(),
            tier,
        }
    }

    fn reply(output: Vec<u8>, source: UsageSource) -> RawAdapterReply {
        RawAdapterReply {
            output,
            provider_latency_ms: Some(31),
            usage: Some(TokenUsage {
                input_tokens: 120,
                output_tokens: 60,
                source,
            }),
        }
    }

    fn adapter(tier: ModelTier) -> ReplayAdapter {
        let id = match tier {
            ModelTier::LocalSmall => "replay-local-small",
            ModelTier::HostedSmall => "replay-hosted-small",
            ModelTier::HostedLarge => "replay-hosted-large",
        };
        ReplayAdapter::responding(
            descriptor(id, tier, "replay", "fixture-v1"),
            reply(valid_output(), UsageSource::Synthetic),
        )
    }

    #[test]
    fn replay_adapter_executes_through_contract_validator() {
        let result = ModelExecutor
            .execute(&adapter(ModelTier::LocalSmall), "task-1", &segments(), None)
            .unwrap();
        assert_eq!(result.output.facts.len(), 1);
        assert_eq!(result.descriptor.tier, ModelTier::LocalSmall);
        assert_eq!(result.metrics.provider_reported_latency_ms, Some(31));
        assert_eq!(result.metrics.usage.unwrap().source, UsageSource::Synthetic);
    }

    #[test]
    fn fixed_instruction_is_host_owned_and_versioned() {
        let a = adapter(ModelTier::LocalSmall);
        let request = ModelRequest {
            input: NarrativeInput {
                schema_version: "1",
                task_id: "task-1".into(),
                language: "zh-CN",
                segments: vec![],
            },
            system_instruction: SYSTEM_INSTRUCTION,
            system_instruction_version: SYSTEM_INSTRUCTION_VERSION,
            max_output_bytes: MAX_OUTPUT_BYTES,
        };
        assert!(!request.system_instruction.is_empty());
        assert_eq!(request.system_instruction_version, "1");
        assert_eq!(a.descriptor().provider_id, "replay");
        assert_eq!(a.descriptor().adapter_id, "replay-local-small");
    }

    #[test]
    fn invalid_host_context_is_rejected_before_adapter_call() {
        struct CountingAdapter {
            descriptor: AdapterDescriptor,
            calls: AtomicUsize,
        }
        impl ModelAdapter for CountingAdapter {
            fn descriptor(&self) -> &AdapterDescriptor { &self.descriptor }
            fn generate(&self, _request: &ModelRequest) -> Result<RawAdapterReply, AdapterError> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Err(AdapterError::Internal)
            }
        }
        let a = CountingAdapter {
            descriptor: descriptor("counting", ModelTier::LocalSmall, "replay", "counting-v1"),
            calls: AtomicUsize::new(0),
        };
        let result = ModelExecutor.execute(&a, "invalid task id", &segments(), None);
        assert!(matches!(result, Err(ExecutionError::InvalidContext(ContractError::InvalidToken))));
        assert_eq!(a.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn malformed_model_json_is_rejected() {
        let a = ReplayAdapter::responding(
            descriptor("bad-json", ModelTier::LocalSmall, "replay", "bad-json"),
            reply(b"{not-json".to_vec(), UsageSource::Synthetic),
        );
        assert!(matches!(
            ModelExecutor.execute(&a, "task-1", &segments(), None),
            Err(ExecutionError::ContractRejected(ContractError::InvalidShape))
        ));
    }

    #[test]
    fn fabricated_evidence_is_rejected() {
        let bad = String::from_utf8(valid_output())
            .unwrap()
            .replace("我找工作交了两万元", "我找工作交了九万元");
        let a = ReplayAdapter::responding(
            descriptor("bad-evidence", ModelTier::LocalSmall, "replay", "bad-evidence"),
            reply(bad.into_bytes(), UsageSource::Synthetic),
        );
        assert!(matches!(
            ModelExecutor.execute(&a, "task-1", &segments(), None),
            Err(ExecutionError::ContractRejected(ContractError::QuoteNotFound))
        ));
    }

    #[test]
    fn output_size_is_bounded_before_json_parsing() {
        let a = ReplayAdapter::responding(
            descriptor("oversize", ModelTier::LocalSmall, "replay", "oversize"),
            reply(vec![b' '; MAX_OUTPUT_BYTES + 1], UsageSource::Synthetic),
        );
        assert_eq!(
            ModelExecutor.execute(&a, "task-1", &segments(), None).unwrap_err(),
            ExecutionError::OutputTooLarge
        );
    }

    #[test]
    fn provider_failure_is_returned_without_retry() {
        let a = ReplayAdapter::failing(
            descriptor("unavailable", ModelTier::LocalSmall, "replay", "unavailable"),
            AdapterError::Unavailable,
        );
        assert_eq!(
            ModelExecutor.execute(&a, "task-1", &segments(), None).unwrap_err(),
            ExecutionError::AdapterFailure(AdapterError::Unavailable)
        );
    }

    #[test]
    fn explicit_adapter_selection_does_not_escalate_automatically() {
        let mut registry = AdapterRegistry::default();
        registry.register(Arc::new(adapter(ModelTier::LocalSmall))).unwrap();
        registry.register(Arc::new(adapter(ModelTier::HostedLarge))).unwrap();
        let result = registry.execute(
            "hosted-small",
            &ModelExecutor,
            "task-1",
            &segments(),
            None,
        );
        assert_eq!(
            result.unwrap_err(),
            ExecutionError::NoAdapterRegistered
        );
    }

    #[test]
    fn invalid_output_does_not_fallback_to_larger_tier() {
        let mut registry = AdapterRegistry::default();
        let bad = ReplayAdapter::responding(
            descriptor("bad-small", ModelTier::LocalSmall, "replay", "bad-small"),
            reply(b"{}".to_vec(), UsageSource::Synthetic),
        );
        registry.register(Arc::new(bad)).unwrap();
        registry.register(Arc::new(adapter(ModelTier::HostedLarge))).unwrap();
        let result = registry.execute(
            "bad-small",
            &ModelExecutor,
            "task-1",
            &segments(),
            None,
        );
        assert!(matches!(result, Err(ExecutionError::ContractRejected(_))));
    }

    #[test]
    fn duplicate_adapter_id_registration_is_rejected() {
        let mut registry = AdapterRegistry::default();
        registry.register(Arc::new(adapter(ModelTier::LocalSmall))).unwrap();
        assert_eq!(
            registry.register(Arc::new(adapter(ModelTier::LocalSmall))),
            Err(ExecutionError::DuplicateAdapterId)
        );
    }

    #[test]
    fn multiple_models_can_share_the_same_tier() {
        let mut registry = AdapterRegistry::default();
        let first = ReplayAdapter::responding(
            descriptor("small-a", ModelTier::LocalSmall, "provider-a", "small-a-v1"),
            reply(valid_output(), UsageSource::Synthetic),
        );
        let second = ReplayAdapter::responding(
            descriptor("small-b", ModelTier::LocalSmall, "provider-b", "small-b-v1"),
            reply(valid_output(), UsageSource::Synthetic),
        );
        registry.register(Arc::new(first)).unwrap();
        registry.register(Arc::new(second)).unwrap();
        assert_eq!(registry.registered_adapters().len(), 2);
    }

    #[test]
    fn unregistered_adapter_is_not_silently_replaced() {
        let registry = AdapterRegistry::default();
        assert_eq!(
            registry.execute(
                "not-registered",
                &ModelExecutor,
                "task-1",
                &segments(),
                None,
            ),
            Err(ExecutionError::NoAdapterRegistered)
        );
    }

    #[test]
    fn synthetic_usage_cost_is_explicitly_labelled() {
        let schedule = PricingSchedule {
            revision: "hypothetical-v1".into(),
            input_micro_usd_per_million_tokens: 1_000_000,
            output_micro_usd_per_million_tokens: 2_000_000,
        };
        let estimate = schedule.estimate(TokenUsage {
            input_tokens: 1_000,
            output_tokens: 500,
            source: UsageSource::Synthetic,
        }).unwrap();
        assert_eq!(estimate.micro_usd, 2_000);
        assert_eq!(estimate.usage_source, UsageSource::Synthetic);
    }

    #[test]
    fn cost_uses_integer_ceiling_without_float_rounding() {
        let schedule = PricingSchedule {
            revision: "test-v1".into(),
            input_micro_usd_per_million_tokens: 1,
            output_micro_usd_per_million_tokens: 1,
        };
        let estimate = schedule.estimate(TokenUsage {
            input_tokens: 1,
            output_tokens: 1,
            source: UsageSource::ProviderReported,
        }).unwrap();
        assert_eq!(estimate.micro_usd, 2);
    }

    #[test]
    fn missing_usage_never_fabricates_cost() {
        let a = ReplayAdapter::responding(
            descriptor("no-usage", ModelTier::LocalSmall, "replay", "no-usage"),
            RawAdapterReply {
                output: valid_output(),
                provider_latency_ms: None,
                usage: None,
            },
        );
        let schedule = PricingSchedule {
            revision: "test-v1".into(),
            input_micro_usd_per_million_tokens: 1_000_000,
            output_micro_usd_per_million_tokens: 1_000_000,
        };
        let result = ModelExecutor
            .execute(&a, "task-1", &segments(), Some(&schedule))
            .unwrap();
        assert_eq!(result.metrics.cost_estimate, None);
        assert_eq!(result.metrics.provider_reported_latency_ms, None);
    }

    #[test]
    fn namespaced_model_ids_are_allowed() {
        let a = ReplayAdapter::responding(
            descriptor("qwen-local", ModelTier::LocalSmall, "local", "Qwen/Qwen3-8B"),
            reply(valid_output(), UsageSource::Synthetic),
        );
        assert!(ModelExecutor.execute(&a, "task-1", &segments(), None).is_ok());
    }

    #[test]
    fn invalid_adapter_metadata_is_rejected() {
        let a = ReplayAdapter::responding(
            descriptor("bad-metadata", ModelTier::LocalSmall, "bad provider", "model"),
            reply(valid_output(), UsageSource::Synthetic),
        );
        assert_eq!(
            ModelExecutor.execute(&a, "task-1", &segments(), None).unwrap_err(),
            ExecutionError::InvalidDescriptor
        );
    }

    #[test]
    fn cost_overflow_is_not_reported_as_a_fake_estimate() {
        let schedule = PricingSchedule {
            revision: "test-v1".into(),
            input_micro_usd_per_million_tokens: u64::MAX,
            output_micro_usd_per_million_tokens: u64::MAX,
        };
        assert_eq!(
            schedule.estimate(TokenUsage {
                input_tokens: u64::MAX,
                output_tokens: u64::MAX,
                source: UsageSource::ProviderReported,
            }),
            None
        );
    }
}
