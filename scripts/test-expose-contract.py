#!/usr/bin/env python3
"""Offline contract/corpus checks. Optional candidate evaluation; never calls a model."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INPUT_SCHEMA = ROOT / "interfaces/schemas/expose-narrative-input-v1.schema.json"
SCHEMA = ROOT / "interfaces/schemas/expose-narrative-output-v1.schema.json"
CORPUS = ROOT / "interfaces/examples/expose-narrative-eval-v1.jsonl"
REFERENCE = ROOT / "interfaces/examples/expose-narrative-reference-output-v1.jsonl"
FIELDS = {
    "recruitment_fee_requested", "recruitment_fee_paid", "promised_monthly_pay",
    "reported_pay_received", "refund_promised", "refund_received", "employment_ended",
    "refund_dispute", "document_received", "pay_period", "pay_basis", "payment_recipient", "promised_pay_amount", "reported_pay_amount", "document_deadline",
}
POLARITIES = {"affirmed", "negated", "uncertain", "conflicting", "retracted"}
ATTRIBUTIONS = {"first_person", "third_party", "quoted", "unclear"}
TEMPORAL = {"past", "present", "future", "unclear"}
ABSTENTION = {"ambiguous", "insufficient_context", "conflicting_statements", "unsupported_expression"}
QUESTION = {"amount_basis_unclear", "period_unclear", "event_linkage_unclear", "speaker_unclear", "receipt_status_unclear", "other"}

def read_jsonl(path):
    rows = []
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.strip():
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError as exc:
                raise AssertionError(f"{path}:{n}: invalid JSON: {exc}") from exc
    return rows

def exact_keys(obj, expected, where):
    assert isinstance(obj, dict), f"{where}: expected object"
    assert set(obj) == set(expected), f"{where}: keys must be exactly {sorted(expected)}"

def check_schema():
    input_schema = json.loads(INPUT_SCHEMA.read_text(encoding="utf-8"))
    assert input_schema["additionalProperties"] is False
    assert set(input_schema["required"]) == {"schema_version", "task_id", "language", "segments"}
    assert input_schema["properties"]["segments"]["maxItems"] == 64
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    assert schema["$schema"].endswith("2020-12/schema")
    assert schema["additionalProperties"] is False
    assert set(schema["required"]) == {"schema_version", "task_id", "facts", "abstentions", "open_questions"}
    defs = schema["$defs"]
    assert set(defs["field"]["enum"]) == FIELDS
    for name in ("fact", "evidence", "abstention", "question"):
        assert defs[name]["additionalProperties"] is False
    assert "legal_entitlement" not in FIELDS and "confidence" not in defs

def check_corpus():
    cases = read_jsonl(CORPUS)
    assert len(cases) >= 15
    ids, tasks = set(), set()
    for c in cases:
        assert c["id"] not in ids and c["task_id"] not in tasks
        ids.add(c["id"]); tasks.add(c["task_id"])
        assert c["segments"] and len(c["segments"]) <= 64
        seg_ids = [s["segment_id"] for s in c["segments"]]
        assert len(seg_ids) == len(set(seg_ids))
        assert all(s["text"] and len(s["text"]) <= 2048 for s in c["segments"])
        all_text = [s["text"] for s in c["segments"]]
        for expected in c["must_preserve"]:
            assert expected["field"] in FIELDS
            assert any(expected["quote"] in text for text in all_text), (c["id"], expected)
            if "polarity" in expected: assert expected["polarity"] in POLARITIES
            if "attribution" in expected: assert expected["attribution"] in ATTRIBUTIONS
        for rule in c["must_not_infer"]:
            if "field" in rule: assert rule["field"] in FIELDS
            for field in rule.get("forbid_fields", []):
                assert field not in FIELDS, f"Forbidden conclusion accidentally added to schema: {field}"
    assert {"multi_issue", "prompt_injection", "unknown_not_zero", "multiple_events"} <= {
        tag for c in cases for tag in c["risk_tags"]
    }
    return cases

def validate_output(output, case):
    exact_keys(output, {"schema_version", "task_id", "facts", "abstentions", "open_questions"}, "output")
    assert output["schema_version"] == "1"
    assert output["task_id"] == case["task_id"]
    facts = output["facts"]
    assert isinstance(facts, list) and len(facts) <= 64
    assert isinstance(output["abstentions"], list) and len(output["abstentions"]) <= 32
    assert isinstance(output["open_questions"], list) and len(output["open_questions"]) <= 32
    source = {s["segment_id"]: s["text"] for s in case["segments"]}
    for fact in facts:
        exact_keys(fact, {"field", "value_text", "polarity", "attribution", "temporal", "evidence"}, "fact")
        assert fact["field"] in FIELDS
        assert fact["polarity"] in POLARITIES
        assert fact["attribution"] in ATTRIBUTIONS
        assert fact["temporal"] in TEMPORAL
        assert isinstance(fact["value_text"], str) and 0 < len(fact["value_text"]) <= 160
        evidence = fact["evidence"]
        assert isinstance(evidence, list) and 1 <= len(evidence) <= 8
        if fact["polarity"] == "conflicting": assert len(evidence) >= 2
        value_grounded = False
        seen = set()
        for ev in evidence:
            exact_keys(ev, {"segment_id", "quote"}, "evidence")
            assert ev["segment_id"] in source
            assert isinstance(ev["quote"], str) and 0 < len(ev["quote"]) <= 300
            assert ev["quote"] in source[ev["segment_id"]]
            assert (ev["segment_id"], ev["quote"]) not in seen
            seen.add((ev["segment_id"], ev["quote"]))
            value_grounded |= fact["value_text"] in ev["quote"]
        assert value_grounded, f"unquoted value: {fact['field']}={fact['value_text']}"
    for key, allowed in (("abstentions", ABSTENTION), ("open_questions", QUESTION)):
        for item in output[key]:
            exact_keys(item, {"field", "reason", "evidence"}, key)
            assert item["field"] in FIELDS and item["reason"] in allowed
            assert 1 <= len(item["evidence"]) <= 8
            for ev in item["evidence"]:
                exact_keys(ev, {"segment_id", "quote"}, "evidence")
                assert ev["segment_id"] in source and ev["quote"] in source[ev["segment_id"]]
    for expected in case["must_preserve"]:
        matches = [f for f in facts if f["field"] == expected["field"] and
                   any(expected["quote"] in e["quote"] for e in f["evidence"])]
        assert matches, f'{case["id"]}: missed {expected["field"]}: {expected["quote"]}'
        if "polarity" in expected:
            assert any(f["polarity"] == expected["polarity"] for f in matches)
        if "attribution" in expected:
            assert any(f["attribution"] == expected["attribution"] for f in matches)
    for expected in case.get("must_ask", []):
        matches = [q for q in output["open_questions"] if q["field"] == expected["field"] and
                   any(expected["quote"] in e["quote"] for e in q["evidence"])]
        assert matches, f'{case["id"]}: missing open question {expected["field"]}: {expected["quote"]}'
    for rule in case["must_not_infer"]:
        if "forbid_fields" in rule:
            assert not any(f["field"] in rule["forbid_fields"] for f in facts)
        matched = [f for f in facts if f["field"] == rule.get("field")] if "field" in rule else facts
        for f in matched:
            assert f["polarity"] not in rule.get("forbid_polarities", [])
            assert f["attribution"] not in rule.get("forbid_attributions", [])
            assert not any(v in f["value_text"] for v in rule.get("forbid_value_text", []))
            for combo in rule.get("forbid_combinations", []):
                assert not all(f.get(k) == v for k, v in combo.items())

def check_candidates(path, cases):
    by_id = {c["id"]: c for c in cases}
    seen = set()
    for row in read_jsonl(path):
        exact_keys(row, {"case_id", "output"}, "candidate row")
        case_id = row["case_id"]
        assert case_id in by_id and case_id not in seen
        seen.add(case_id)
        validate_output(row["output"], by_id[case_id])
    assert seen, "candidate file was empty"
    return len(seen)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--candidate", type=Path, help="Optional model output JSONL: {case_id, output}; no model is called")
    args = parser.parse_args()
    check_schema()
    cases = check_corpus()
    print(f"Contract schema and {len(cases)} synthetic evaluation cases: PASS")
    if args.candidate:
        n = check_candidates(args.candidate, cases)
        print(f"{n} candidate output(s): strict shape, exact source grounding and case constraints: PASS")
        print("This is structural/fixture evaluation only; it is not a model accuracy, legal correctness or user-truth claim.")
    else:
        print("No model output evaluated; no model accuracy claim.")

if __name__ == "__main__":
    main()
