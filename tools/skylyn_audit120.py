#!/usr/bin/env python3
"""Audit a SkyLyn diagnostic batch from results.csv and per-seed raw logs.

Usage: python skylyn_audit120.py wasm120-dev-full.zip -o audit.json
Also accepts an extracted batch directory. Does not run the game or change source.
"""
import argparse
import collections
import csv
import io
import json
import re
import zipfile
from pathlib import Path

def audit(source):
    source = Path(source)
    archive = zipfile.ZipFile(source) if source.is_file() else None
    try:
        if archive:
            candidates = [n for n in archive.namelist() if n.rsplit("/", 1)[-1] == "results.csv"]
            if len(candidates) != 1:
                raise ValueError("Expected exactly one results.csv")
            prefix = candidates[0][:-len("results.csv")]
            def read(name):
                return archive.read(prefix + name).decode("utf-8-sig", errors="replace")
        else:
            def read(name):
                return (source / name).read_text(encoding="utf-8-sig", errors="replace")
        rows = list(csv.DictReader(io.StringIO(read("results.csv"))))
        manifest = json.loads(read("run.json"))
        counts = collections.Counter()
        errors = collections.Counter()
        maps = collections.defaultdict(collections.Counter)
        historical = collections.defaultdict(collections.Counter)
        hashes = collections.Counter()
        records = []
        seen = set()
        for row in rows:
            seed = row["seed"]
            if seed in seen:
                raise ValueError("Duplicate seed: " + seed)
            seen.add(seed)
            code = row["exit_code"]
            try:
                log = read(seed + ".log")
            except (KeyError, FileNotFoundError):
                log = ""
            bot = re.findall(r"^bot seat=(\d+) house=(\S+) .*?sha256=(\S+) stopped=(\w+) stop_tick=(\S+).*?reason=(.*)$", log, re.M)
            stop_events = re.findall(r"^module_log .* stopped in .*?$", log, re.M)
            progress = re.findall(r"^progress tick=(\d+)", log, re.M)
            ticks = re.findall(r"^ticks=(\d+)\s", log, re.M)
            final = re.findall(r"^computer (\S+) \((.*?)\) defeated=(true|false)\b.*$", log, re.M)
            error = next((s for s in log.splitlines() if s.startswith("Error:")), "")
            issues = []
            stopped = bool(stop_events) or any(b[3] == "yes" for b in bot)
            if error:
                errors[error] += 1
            if not log:
                status = "missing_log"
            elif stopped:
                status = "bot_stopped"
            elif code == "timeout":
                status = "wall_timeout"
            elif code != "0":
                status = "launch_failure" if error and not progress and not ticks and not bot else "process_error"
            elif len(bot) != 1 or not ticks:
                status = "missing_terminal_evidence"
            else:
                house = bot[0][1]
                own = [f for f in final if f[0] == house]
                opponents = [f for f in final if f[0] != house]
                if len(own) != 1 or len(opponents) != 1:
                    status = "ambiguous_seats"
                elif own[0][2] == "true" and opponents[0][2] == "false":
                    status = "defeat"
                elif own[0][2] == "false" and opponents[0][2] == "true":
                    status = "victory"
                elif own[0][2] == "false" and opponents[0][2] == "false":
                    status = "tick_limit_unresolved"
                else:
                    status = "both_defeated"
            if bot:
                for b in bot:
                    hashes[b[2]] += 1
                    if row.get("sha256") and row["sha256"] != b[2]:
                        issues.append("csv/log bot hash mismatch")
            if status == "defeat" and row["outcome"] != "lost":
                issues.append("csv/log outcome mismatch")
            if status == "victory" and row["outcome"] != "won":
                issues.append("csv/log outcome mismatch")
            counts[status] += 1
            maps[row["map"]][status] += 1
            historical[row["v41_baseline"]][status] += 1
            records.append({
                "seed": int(seed), "map": row["map"], "local": row["local"],
                "opponent": row["opponent"], "v41_baseline": row["v41_baseline"],
                "csv_outcome": row["outcome"], "exit_code": code, "audit_status": status,
                "wall_s": float(row["wall_s"]) if row["wall_s"] else None,
                "last_logged_tick": int(ticks[-1] if ticks else progress[-1]) if ticks or progress else None,
                "bot_stop_tick": int(bot[0][4]) if bot and bot[0][4].isdigit() else None,
                "stop_reason": bot[0][5] if bot and stopped else (stop_events[0] if stop_events else None),
                "error": error or None, "issues": issues
            })
        return {
            "scope": "Diagnostic batch only; not a fair V41 comparison. Terminal bot-stop overrides result.",
            "manifest": manifest, "total": len(rows), "counts": dict(counts),
            "csv_outcomes": dict(collections.Counter(r["outcome"] for r in rows)),
            "exit_codes": dict(collections.Counter(r["exit_code"] for r in rows)),
            "by_map": {k: dict(v) for k,v in maps.items()},
            "by_historical_v41": {k: dict(v) for k,v in historical.items()},
            "bot_hashes_in_terminal_logs": dict(hashes), "raw_errors": dict(errors),
            "records": records
        }
    finally:
        if archive:
            archive.close()

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source")
    parser.add_argument("-o", "--output")
    args = parser.parse_args()
    result = audit(args.source)
    payload = json.dumps(result, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        Path(args.output).write_text(payload, encoding="utf-8")
    else:
        print(payload, end="")
