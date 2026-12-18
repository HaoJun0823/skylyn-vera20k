"""Fail closed on invalid diagnostic runs. Python 3.10+."""
import argparse
import json
from skylyn_audit120 import audit

def gate(report, expected_seeds):
    records = report["records"]
    actual = {r["seed"] for r in records}
    failures = []
    if actual != set(expected_seeds) or len(records) != len(actual):
        failures.append("seed set mismatch")
    for r in records:
        if r["audit_status"] not in ("victory", "defeat"):
            failures.append(f'{r["seed"]}: {r["audit_status"]}')
        if r["issues"]:
            failures.append(f'{r["seed"]}: inconsistent evidence')
    if len(report["bot_hashes_in_terminal_logs"]) != 1:
        failures.append("expected one terminal WASM hash")
    return failures

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("batch")
    p.add_argument("--seeds", nargs="+", type=int, required=True)
    a = p.parse_args()
    report = audit(a.batch)
    failures = gate(report, a.seeds)
    print(json.dumps({"counts": report["counts"], "failures": failures}, indent=2))
    raise SystemExit(bool(failures))
