#!/usr/bin/env python3
"""Validate the public fictional usability task contract; no participant data."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
p = ROOT / "interfaces/examples/worker-usability-tasks-v1.json"
d = json.loads(p.read_text(encoding="utf-8"))
assert d["schema_version"] == "1"
assert d["mode"] == "fictional_usability_tasks"
c = d["case"]
assert c == {
    "currency": "CNY", "fee_fen": 2_000_000, "target_fen": 1_200_000,
    "first_verified_receipt_fen": 300_000, "second_receipt_fen": 900_000,
    "second_receipt_status": "reported_unverified",
    "final_matched_receipts_fen": 1_200_000, "final_remaining_target_fen": 0,
    "final_observed_unreturned_fen": 800_000, "legal_entitlement_fen": None,
}
assert [x["id"] for x in d["tasks"]] == ["T1", "T2", "T3", "T4"]
all_critical = {v for task in d["tasks"] for v in task["critical_misconceptions"]}
assert {"closed_route_means_paid", "unknown_as_zero", "reported_equals_received",
        "target_met_means_all_rights_resolved", "observed_balance_is_legal_entitlement"} <= all_critical
for task in d["tasks"]:
    assert task["prompt"] and task["expected"] and task["critical_misconceptions"]
    # The task contract must never ask a participant to disclose real-world identifiers or records.
    for forbidden in ("身份证", "手机号", "真实雇主", "工资流水", "劳动合同", "真实案件"):
        assert forbidden not in task["prompt"]
print("Worker usability task contract: 4 fictional tasks, amount and safety invariants passed")
