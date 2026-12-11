# LRE public JSON contract v1
Status: local library and example runner only; not an HTTP service or MCP server. Prototype, not legal advice. Do not expose to the public internet or submit real personal data.

## Trust boundary
The public request schema accepts only reported wage amounts, reported basis alignment, region, dates and stage. Unknown fields including review attestations, verified ledgers, raw evidence and personal identifiers are rejected. It never creates Reviewed facts or Verified entries. The Rust core is invoked for protective procedure screening; reported arithmetic is separate from verified reconciliation. No public caller can activate verified legal paths. A separate trusted review mechanism with authentication and evidence provenance would require its own design and is not implemented.

Amounts: integer CNY fen, range 0..=1,000,000,000,000 per field. Omitted/null is unknown; explicit zero is not unknown. Difference is signed due minus paid, only if both are known and the caller reports a common basis. It excludes separate deductions and is not an enforceable claim. The caller must supply the same wage period, payer, worker and gross/net basis; the adapter cannot independently establish this.

Dates: strict Gregorian YYYY-MM-DD, period_start <= period_end <= as_of. as_of is a supplied reference date, not verified current time. Maximum body 8192 bytes. Unknown/duplicate fields and malformed JSON are rejected. JSON schemas describe shape; Rust additionally checks date validity, ordering and byte limit. Schema validation is not independently exercised by the current CI.

## Local example
From repository root:
```sh
cargo run -p lre-api --example assess_json < interfaces/examples/reported-wage-request.json
```
Expected: reported_difference_fen=300000; verified_claim_fen=null; legal_determination=false; status=requires_verification. This is a synthetic example, not a verified wage claim. Missing amounts do not suppress reported award/enforcement-stage protective prompts on valid requests. Invalid request structure returns a fixed error code; future clients must separately display urgent deadline guidance even if input validation fails. No request body is returned in error messages.

## Planned HTTP mapping
POST /v1/assess -> same request and response schemas; GET /v1/health -> version/readiness only. Suggested 400/422 for shape or domain errors and 413 for oversized payloads. No HTTP endpoints exist yet. No unreviewed legal rule activation, server deployment, persistence, telemetry, raw document ingestion, authentication or MCP integration in this milestone. Before HTTP exposure: loopback binding by default, body/time/concurrency limits, no request logging, no permissive CORS, security/privacy review, explicit user consent for external processing, current time from trusted server for time-sensitive features, dependency audit and lockfile policy. Independent legal review and formal licensing remain pending.

## Stable error codes
request_too_large, invalid_json_or_shape, unsupported_version, unsupported_currency, invalid_date, invalid_period, amount_out_of_range. Do not echo raw input.
