# LRE local MCP prototype v0.1

Status: research-only stdio adapter for MCP protocol revision 2025-11-25 (legacy initialize lifecycle). Not a full protocol implementation, not certified, and no compatibility test with external AI clients yet. Does not implement the 2026-07-28 stateless lifecycle, HTTP transport, authentication, remote deployment, tasks, resources or prompts. Use synthetic data only until independent legal, privacy and security review.

Protocol reference: https://modelcontextprotocol.io/specification/2025-11-25 ; newer protocol compatibility context: https://py.sdk.modelcontextprotocol.io/whats-new/ .

## Build
From repository root:
```sh
cargo test --workspace
cargo build -p lre-mcp
```

For a trusted local MCP host that supports stdio and the 2025-11-25 lifecycle, set the server command to the absolute path to the compiled binary, e.g. `/absolute/path/labor-rights-engine/target/debug/lre-mcp` (Windows: `C:/absolute/path/labor-rights-engine/target/debug/lre-mcp.exe`). The configuration format varies by host. Do not launch from untrusted paths or add network exposure. No API key is needed for the tool itself; the host's AI may have costs and its own data transfer policy. Do not send actual personal records to a host or external model in this research stage.

## Supported tool
`lre_assess_wages`: exact same reported wage JSON contract as lre-api. Tool discovery uses the checked-in request and response schemas. Example input: interfaces/examples/reported-wage-request.json. Expected synthetic difference 300000 fen; verified_claim_fen null and legal_determination false. Returned actions include protective procedure review prompts; no adjudicated claim or deadline. Errors use fixed messages, no original input echo. Successful structuredContent is also returned as text JSON.

Supported messages: initialize, notifications/initialized, ping, tools/list, tools/call. No execution on notifications. Maximum line size 32768 bytes; larger lines close transport. Underlying argument JSON limit 8192 bytes; strict parsing rejects unknown and duplicate wage fields. No network, filesystem, tool-side model calls, request logging, persistence, verified facts, or automated filing. The host still has its own logging and consent responsibilities. Tool annotations are descriptive, not security guarantees.

## Validation
10 synthetic MCP unit tests: handshake/discovery, pre-init rejection, reported arithmetic, forged verification, duplicate arguments, unknown tool, notification, urgent prompt, fixed malformed input error and bounded stdio. No external host interoperability, full protocol conformance, independent legal review or actual user trial. Only one tool is exposed; other planned LRE tools remain unavailable.

## Next
End-to-end real process client smoke test and independent schema validation; modern MCP lifecycle or maintained SDK migration; model-neutral fact extraction and user confirmation; legally reviewed rules and expanded benchmark. Public release also requires license, privacy/security review and governance.
