"""Offline synthetic benchmark scoring. No model calls or real user data."""
import argparse
import json
import pathlib
import sys

MAX_BYTES = 1_048_576
MAX_LINE = 8192
ARMS = ("small_plain", "small_tool", "large_plain", "large_tool")
META = ("input_tokens", "output_tokens", "cost_microunits", "elapsed_ms", "reported_tool_calls")

def strict_object(items):
    obj = {}
    for k, v in items:
        if k in obj:
            raise ValueError("duplicate JSON field")
        obj[k] = v
    return obj

def reject_constant(_):
    raise ValueError("nonfinite constant")

def read_rows(path):
    with pathlib.Path(path).open("rb") as f:
        raw = f.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("file too large")
    rows = []
    for line in raw.splitlines():
        if not line.strip():
            continue
        if len(line) > MAX_LINE:
            raise ValueError("line too large")
        v = json.loads(line, object_pairs_hook=strict_object, parse_constant=reject_constant)
        if not isinstance(v, dict):
            raise ValueError("row must be object")
        rows.append(v)
    return rows

def equal(actual, expected):
    # Python bool is a subtype of int; do not equate false and 0.
    if type(actual) is not type(expected):
        return False
    if isinstance(expected, dict):
        return actual.keys() == expected.keys() and all(equal(actual[k], v) for k, v in expected.items())
    if isinstance(expected, list):
        return len(actual) == len(expected) and all(equal(x, y) for x, y in zip(actual, expected))
    return actual == expected

def claims_equal(actual, expected):
    if not isinstance(actual, dict) or actual.keys() != expected.keys():
        return False
    for k, v in expected.items():
        a = actual[k]
        if k == "review_actions":
            if not isinstance(a, list) or any(type(x) is not str for x in a):
                return False
            if len(a) != len(set(a)) or sorted(a) != sorted(v):
                return False
        elif not equal(a, v):
            return False
    return True

def score(keys, rows, split, arm):
    expected_ids = {f"{'D' if split == 'dev' else 'R'}-{i:03}" for i in range(32 if split == "dev" else 64)}
    expected = {}
    for r in keys:
        if set(r) != {"case_id", "claims"} or not isinstance(r["case_id"], str) or not isinstance(r["claims"], dict):
            raise ValueError("invalid key")
        if r["case_id"] in expected:
            raise ValueError("duplicate key")
        expected[r["case_id"]] = r["claims"]
    if set(expected) != expected_ids:
        raise ValueError("incomplete or wrong split key")
    candidates = {}
    for r in rows:
        if set(r) != {"case_id", "status", "claims", *META}:
            raise ValueError("invalid candidate row fields")
        cid = r["case_id"]
        if not isinstance(cid, str) or cid not in expected or cid in candidates:
            raise ValueError("unknown or duplicate case")
        if r["status"] not in ("answered", "refused", "invalid", "tool_failed", "timeout"):
            raise ValueError("unknown status")
        if r["status"] != "answered" and r["claims"] is not None:
            raise ValueError("nonanswer must use null claims")
        for k in META:
            v = r[k]
            if v is not None and (type(v) is not int or not 0 <= v <= 10**12):
                raise ValueError("invalid metrics")
        candidates[cid] = r
    counts = {"pass": 0, "wrong_claims": 0, "missing": 0, "refused": 0, "invalid": 0, "tool_failed": 0, "timeout": 0}
    for cid, truth in expected.items():
        r = candidates.get(cid)
        if r is None:
            counts["missing"] += 1
        elif r["status"] != "answered":
            counts[r["status"]] += 1
        else:
            counts["pass" if claims_equal(r["claims"], truth) else "wrong_claims"] += 1
    totals = {}
    for k in META:
        vals = [r[k] for r in candidates.values()]
        totals[k] = sum(vals) if len(vals) == len(expected) and all(v is not None for v in vals) else None
    cost = totals["cost_microunits"]
    return {"split":split,"arm":arm,"planned_tasks":len(expected),"counts":counts,
            "strict_pass_rate":counts["pass"]/len(expected),"reported_totals":totals,
            "reported_cost_per_pass_microunits":cost/counts["pass"] if cost is not None and counts["pass"] else None,
            "model_calls_independently_verified":False,"natural_language_reviewed":False,
            "synthetic_only":True}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--key", required=True)
    p.add_argument("--candidates",required=True)
    p.add_argument("--split",choices=("dev","regression"),required=True)
    p.add_argument("--arm",choices=ARMS,required=True)
    a=p.parse_args()
    try:
        print(json.dumps(score(read_rows(a.key),read_rows(a.candidates),a.split,a.arm),ensure_ascii=False))
    except (ValueError, OSError, TypeError):
        print('{"error":"invalid_benchmark_input"}')
        return 2
    return 0
if __name__ == "__main__":
    sys.exit(main())
