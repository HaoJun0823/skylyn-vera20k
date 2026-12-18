"""Validate M02 trace structure and locate first same-schema divergence.
Debug payloads are not canonical cross-host observations or effects.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path

REQUIRED = {"v4": ("input", "state", "proposal", "scope", "intent_receipts", "actor_receipts", "queued"),
            "skylyn": ("input", "report")}

def load(path):
    frames = defaultdict(list)
    with path.open(encoding="utf-8-sig", errors="strict") as source:
        for number, line in enumerate(source, 1):
            if not line.startswith("SKYLYN_M02\t"):
                continue
            fields = line.rstrip("\r\n").split("\t", 6)
            if len(fields) != 7:
                raise ValueError(f"{path}:{number}: malformed trace")
            _, version, producer, stream, tick, stage, payload = fields
            if version != "1" or producer not in REQUIRED or not stream or not payload:
                raise ValueError(f"{path}:{number}: unknown schema or missing fields")
            tick = int(tick)
            if tick < 0:
                raise ValueError(f"{path}:{number}: negative tick")
            frames[(producer, stream, tick)].append((stage, payload))
    if not frames:
        raise ValueError(f"{path}: no trace records")
    for key, records in frames.items():
        stages = tuple(stage for stage, _ in records)
        if key[0] == "v4":
            if stages != REQUIRED["v4"]:
                raise ValueError(f"{path}: incomplete/duplicate v4 frame {key}: {stages}")
        elif stages[0] != "input" or stages[-1] != "report" or any(
            stage != "sink" for stage in stages[1:-1]
        ):
            raise ValueError(f"{path}: incomplete/duplicate SkyLyn frame {key}: {stages}")
    return dict(frames)

def compare(a, b):
    if {k[0] for k in a} != {k[0] for k in b}:
        return {"status": "incomparable", "reason": "different producer schemas; canonical projection not implemented"}
    if {k[:2] for k in a} != {k[:2] for k in b}:
        return {"status": "incomparable", "reason": "different stream identities"}
    for key in sorted(set(a) | set(b), key=lambda k: (k[2], k[0], k[1])):
        if key not in a or key not in b:
            return {"status": "different", "frame": key, "reason": "missing frame",
                    "left_present": key in a, "right_present": key in b}
        if a[key] != b[key]:
            for i in range(max(len(a[key]), len(b[key]))):
                x = a[key][i] if i < len(a[key]) else None
                y = b[key][i] if i < len(b[key]) else None
                if x != y:
                    return {"status": "different", "frame": key, "record": i,
                            "left": x, "right": y}
    return {"status": "same_recorded_payloads", "frames": len(a),
            "warning": "not proof of behavior equivalence or native effects"}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("left", type=Path)
    p.add_argument("right", type=Path, nargs="?")
    args = p.parse_args()
    try:
        a = load(args.left)
        result = compare(a, load(args.right)) if args.right else {
            "status": "structure_valid", "frames": len(a),
            "producers": sorted({k[0] for k in a})}
    except (ValueError, OSError) as e:
        result = {"status": "invalid", "reason": str(e)}
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["status"] in ("same_recorded_payloads", "structure_valid") else 1

if __name__ == "__main__":
    raise SystemExit(main())
