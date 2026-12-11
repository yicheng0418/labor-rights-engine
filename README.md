# Labor Rights Engine (LRE)

Open-source-oriented research and development of a deterministic, auditable labor remuneration verification engine in Rust.

**Status:** early research prototype, not a production service or legal decision system.

Our goal is to help workers verify what they are owed, understand evidence gaps, and prepare lawful claims. No case outcome is guaranteed. Never upload personal employment records to this public repository.

Initial focus: China, with Shanghai as a candidate jurisdiction for validated rules. The arithmetic kernel does not itself determine legal entitlement.

License selection: Apache-2.0 proposed; formal license file to be confirmed before claiming an open-source release.

[中文说明](README.zh-CN.md) | [Case benchmark protocol](docs/case-benchmark.md) | [Public research sources](research/public-sources.md)

## Quick start

With a Rust stable toolchain installed:

```sh
cargo test --workspace
```

The dependency-free `lre-core` crate calculates signed wage reconciliation differences in CNY fen using externally verified entries, retains evidence identifiers, rejects duplicate IDs and overflow, and abstains from finalizing incomplete records. Its eight synthetic tests are not validated legal cases. Actual legal rules, independent review, evidence intake, and CLI remain future work.

## Case research milestone (2026-12-10)

- [10 official case summaries](cases/CN/official-seed-v0.1.json): source-checked development samples, pending independent legal review; not a representative dataset or an independent evaluation set.
- [7 draft rule candidates](rules/CN/draft-rule-catalog-v0.1.md): source-linked, not executable rules.
- All cases lack complete arithmetic replay inputs. No accuracy score is claimed. Actual receipts are unknown as exact amounts in all ten cases.

## Evidence triage milestone

- [Evidence triage module](crates/lre-core/src/evidence.rs): three-valued logic, procedural evidence-gap suggestions and nine synthetic tests. No automated legal finding; inputs require external verification. Legal review pending.
- [Worker-first design (Chinese)](docs/worker-first-design.zh-CN.md): free basic functions, accessible local-first interaction, privacy, and timely professional referral as design goals, not released services.
- Total synthetic tests written: 17. Real case validation and user-facing interface are pending.

## Procedure screening milestone

- [Rust procedure screening](crates/lre-core/src/procedure.rs): distinguishes limitation pathways, flags urgent award review, oral filing and advance execution review; only calendar reference dates, not legal deadlines.
- [Rule references and limits](rules/CN/procedure-screening-v0.1.md).
- 29 synthetic tests written across core, evidence and procedure; independent legal review, case replay, AI interface and formal licensing remain pending.

## Strategic roadmap

[中文战略路线图 / Strategic roadmap](docs/ROADMAP.zh-CN.md): proposed release gates, legal verification, worker-first design, privacy, sustainability and prioritized work packages. Versions and targets are proposals, not completed releases.

## P0 integrated assessment

- [Unified Rust assessment entry point](crates/lre-core/src/assessment.rs) combines reconciliation, evidence and procedure screening for a single worker/payer/wage period. Reviewed facts remain external attestations; reported facts do not activate reviewed legal branches.
- [Input/output contract and limitations](docs/assessment-contract-v0.1.md).
- 41 synthetic tests written (12 new cross-module tests); no claim of real-case legal validity. Public use, licensing, independent legal review, source authentication and serialization are still pending.

## API-001/002 local JSON interface

- [Public JSON contract v1](docs/api-contract-v1.md) and [request](interfaces/schemas/reported-wage-request-v1.json)/[response](interfaces/schemas/reported-wage-response-v1.json) schemas.
- [Rust API adapter](crates/lre-api/src/lib.rs) accepts only reported data, rejects unknown fields and never grants external callers verified status. The core provides protective procedure screening; reported arithmetic is not verified reconciliation.
- Run the synthetic example: `cargo run -p lre-api --example assess_json < interfaces/examples/reported-wage-request.json`.
- 15 new synthetic API tests, 56 total written across the workspace. Core remains dependency-free; adapter uses serde and serde_json. No REST server, MCP, deployment, independent legal validation or formal license yet.

## API-003/004 local HTTP and contract checks

- [Loopback HTTP adapter](crates/lre-http/src/lib.rs) implements `GET /v1/health` and `POST /v1/assess`, with bounded body reads, fixed errors and no application request persistence. Local research only; do not expose publicly.
- [OpenAPI 3.1 contract](interfaces/openapi.json) and [contract drift checks](crates/lre-http/tests/contract.rs): compare embedded and standalone schemas and check selected response shape, constants and enum values. These are targeted checks, not a complete JSON Schema validator.
- Run `cargo run -p lre-http` and use synthetic example requests as documented in [API contract](docs/api-contract-v1.md).
- 14 HTTP tests plus 5 contract checks; 75 synthetic tests written across the workspace. MCP, public deployment, independent legal review, full schema validation and formal licensing remain pending.

## API-005 local MCP research prototype

- [Local stdio MCP adapter](crates/lre-mcp/src/lib.rs) exposes one tool, `lre_assess_wages`, through the existing untrusted JSON boundary. Supports a limited 2025-11-25 handshake lifecycle, not the 2026-07-28 lifecycle or remote MCP. No external client interoperability has been established.
- [Setup and limitations](docs/mcp-local-v0.1.md). Build with `cargo build -p lre-mcp`.
- Corrected Tokio loopback socket type; REST/contract CI passed on commit ca8869416f61c7b121887670e0739aeec2b54d72. 10 new MCP synthetic tests; 85 total written. Latest MCP CI result must be checked independently. Formal licensing, legal validation, public deployment and user trials remain pending.

## Agent discovery and on-demand integration

- [Agent discovery manifest](interfaces/agent-tool.json) shares a bilingual tool description with MCP `tools/list`. Project-specific metadata, not an official registry listing.
- [Subprocess integration test](crates/lre-mcp/tests/stdio_process.rs) exercises the compiled binary's discovery and calls. 86 synthetic tests written across the workspace; confirm latest CI separately.
- [12 proposed model routing scenarios](benchmarks/agent-selection-v0.1.json), not yet evaluated with an AI model.
- [Integration and remote release gates (Chinese)](docs/agent-integration.zh-CN.md). Local installation and user permission required; no hosted URL, external client certification, or public real-data service.

## Gateway pre-release (local only)

- [Authenticated REST gateway](crates/lre-gateway/src/lib.rs) binds only to 127.0.0.1:8766, exposes health, tool discovery and reported wage assessment, reuses lre-api, and adds shared-secret authorization, a global assessment quota and request limits.
- [Gateway setup and release gates (Chinese)](docs/gateway-preflight.zh-CN.md). No public URL or Remote MCP endpoint; synthetic data only. Do not proxy or expose it to the internet.
- 12 new synthetic gateway tests; 98 total written across the workspace, subject to latest CI verification. License, independent legal/security review, real model evaluation and hosting decisions remain pending.

## G5 modern MCP HTTP research adapter

- [Modern local MCP endpoint](crates/lre-gateway/src/modern.rs) adds a limited 2026-07-28 stateless JSON subset at `/mcp`, behind the existing loopback gateway authorization and shared quota. Supports discover, list, call and ping, not full conformance or public Remote MCP.
- [Protocol and local setup (Chinese)](docs/mcp-http-modern.zh-CN.md). Ten new synthetic tests; 108 written across the workspace, subject to CI verification. No external client compatibility, public URL, OAuth, TLS, independent legal validation or formal license.

## Low-cost public access preview

- [Chinese static research preview source](docs/public-preview/index.html), [machine-readable knowledge index](docs/public-preview/knowledge.json), and [AI reading index](docs/public-preview/llms.txt). No login, API key, backend or model inference required for local demo. Source only, not a deployed website. Synthetic browser arithmetic is JavaScript, not Rust/WASM. Do not submit real personal data.
- [Doubao Skill draft](integrations/doubao/SKILL.md): not built, submitted, approved or published on Doubao. Actual AI retrieval and client interoperability remain untested.
- Eight browser arithmetic unit tests added to CI, in addition to 108 prior Rust tests. See latest CI before claiming pass. Formal licensing, legal/privacy/security review and hosting remain pending.

## Browser-local Rust WASM research preview

- [WASM adapter](crates/lre-wasm/src/lib.rs) reuses lre-api. [WASM demo source](docs/public-preview/wasm-demo.html) has a synthetic fixed period and urgent guidance independent of the calculator. Static fallback remains available without WASM.
- [Build and worker effort reduction plan](docs/worker-access-wasm.zh-CN.md). 5 new Rust tests (121 total unit/integration tests written) and a compiled WASM Node execution check; latest CI must be verified separately. No real browser/client compatibility or deployed site yet.
