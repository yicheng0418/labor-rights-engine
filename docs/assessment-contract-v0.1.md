# Unified assessment contract v0.1 / 统一评估接口

Status: internal research prototype. Not independently reviewed legal advice, no external release. Implemented in crates/lre-core/src/assessment.rs.

## Input
- Scope: pseudonymous case, worker and payer identifiers, one wage period, as-of date, jurisdiction. No personal identity fields. Period end cannot follow as-of date.
- Facts: Unknown, Reported(value), Reviewed(value, source_id). Reviewed is an external attestation with a nonblank reference, not proof that review occurred. The future AI/CLI must not promote a user claim to Reviewed; independent verification and access control remain necessary.
- Ledger: integer CNY fen, externally reviewed gross/net and scope alignment, explicit verified due and payment records (including a verified zero payment if applicable), completeness attestation, deductions whose lawfulness was independently reviewed. Missing payment is not zero. The current Entry type trusts the external status and does not verify evidence authenticity.
- Evidence: unique record IDs, relevance, employer control, availability, worker inability to provide, tribunal order and deadline nonproduction. Duplicate IDs are all withheld from triage.
- Procedure: single wage-claim pathway, reviewed applicability and remuneration category, reviewed relationship and interruption/suspension state. Reported procedural stage can trigger protective review. Shanghai is the initial scoped jurisdiction; unsupported/unreviewed jurisdictions cannot activate definitive CN screening branches.

## Output
One Report returns the original structured input, normalized entry trace, optional reconciliation, per-record evidence triage, procedural screening and typed issues. Calculation errors do not suppress protective procedure warnings. A final arithmetic difference is not an adjudicated entitlement, and a partial subtotal is not a lower bound. Unsupported jurisdiction does not prevent arithmetic on aligned verified amounts, but legal branches are withheld. No automatic claim amount, liability, or filing deadline is determined.

## Synthetic tests
12 cross-module tests: complete wage and evidence example; missing and explicit zero payment; completeness; basis mismatch; unreviewed applicability; blank review source; urgent award review despite unknown jurisdiction or duplicate ledger; duplicate evidence identifiers; future dates; reported employer control. Together with 29 prior tests, 41 synthetic tests are written. Tests do not validate law or real case outcomes.

## Remaining work
Serialization schema with strict parser, source registry and verified reviewer identity, immutable audit versioning, per-entry basis and time attribution, reviewed rule metadata, legal review, privacy controls and local user-facing CLI. The snapshot contains structured case material: never publish or auto-upload it. Duplicate records with different IDs and cross-scope payment allocation need additional controls. The prototype cannot verify the truth of attested inputs or legally classify deductions. No public users or external AI integration yet.
