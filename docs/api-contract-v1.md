# LRE public JSON contract v1
Status: local library, example runner and loopback HTTP prototype; not an MCP server. Prototype, not legal advice. Do not expose to the public internet or submit real personal data.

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

## Implemented local HTTP mapping
GET /v1/health and POST /v1/assess are implemented in lre-http. See interfaces/openapi.json. Start from the repository root:
```sh
cargo run -p lre-http
```
In a second terminal (PowerShell: use curl.exe):
```sh
curl http://127.0.0.1:8765/v1/health
curl -H "Content-Type: application/json" --data-binary @interfaces/examples/reported-wage-request.json http://127.0.0.1:8765/v1/assess
```
Fixed IPv4 loopback bind, port 8765. Host must equal 127.0.0.1:8765; requests with Origin are rejected. No browser integration or CORS. Body limit 8192 bytes, 5-second body-read timeout, 16 simultaneous assessment handlers, compressed bodies rejected, response no-store/nosniff. No application request logging or persistence. These are limited safeguards, not authentication or complete DoS protection; local programs may access the service. Do not proxy, tunnel or bind publicly. No raw documents or personal data; synthetic testing only. Status codes 400 malformed, 403 forbidden, 408 body timeout, 413 too large, 415 media type, 422 domain invalid, 503 busy; fixed JSON errors and protective deadline reminder. Unknown path/method 404/405. The as_of date remains untrusted. No server-side legal deadline calculation. OpenAPI is authored from existing schemas; independent validator and drift tests are pending. Before external deployment require authentication, isolation, TLS, secure logging policy, threat model, connection-level limits, dependency locking/audit, privacy and independent legal review. No cloud deployment or MCP yet.

## Stable error codes
request_too_large, invalid_json_or_shape, unsupported_version, unsupported_currency, invalid_date, invalid_period, amount_out_of_range. Do not echo raw input.
