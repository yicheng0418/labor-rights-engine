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
````

The dependency-free `lre-core` crate calculates signed wage reconciliation differences in CNY fen using externally verified entries, retains evidence identifiers, rejects duplicate IDs and overflow, and abstains from finalizing incomplete records. Its eight synthetic tests are not validated legal cases. Actual legal rules, independent review, evidence intake, and CLI remain future work.

## Case research milestone (2026-12-10)

- [10 official case summaries](cases/CN/official-seed-v0.1.json): source-checked development samples, pending independent legal review; not a representative dataset or an independent evaluation set.
- [7 draft rule candidates](rules/CN/draft-rule-catalog-v0.1.md): source-linked, not executable rules.
- All cases lack complete arithmetic replay inputs. No accuracy score is claimed. Actual receipts are unknown as exact amounts in all ten cases.
