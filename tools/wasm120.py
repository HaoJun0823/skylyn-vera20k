#!/usr/bin/env python3
"""Run the V41 dev 120-case baseline with the SkyLyn bot WASM.

Diagnostic harness only.  The V41 baseline was produced by autoplay-match
(human seat, credits injected, 1 opponent).  Here the bot WASM occupies a
computer seat via `sim-bench --bot`, so seat initialisation, country handling
and starting credits differ.  Results are diagnostic, not a paired/fair
comparison against the historical V41 numbers.

Usage:
  python -B tools/wasm120.py run --out <dir> [--jobs 16] [--limit N] \\
      [--sim-bench <exe>] [--wasm <file>] [--ra2-dir <dir>] [--ticks 200000]
  python -B tools/wasm120.py report --out <dir>
"""
from __future__ import annotations

import argparse
import concurrent.futures as cf
import csv
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "autoplay" / "benchmarks" / "v41.json"

# v41 lower-case names -> sim-bench camel-case launch country names.
COUNTRY = {
    "america": "America",
    "korea": "Korea",
    "france": "France",
    "germany": "Germany",
    "greatbritain": "GreatBritain",
    "libya": "Libya",
    "iraq": "Iraq",
    "cuba": "Cuba",
    "russia": "Russia",
    "yuri": "Yuri",
}

DEFAULT_SIMBENCH = (
    "E:/Projects/vera20k/target/owned-worktrees/1cd1e4a5ab9c9602/fast/sim-bench.exe"
)
DEFAULT_WASM = ROOT / "adapters/vera20k-bot/target/wasm32-unknown-unknown/release/skylyn_bot.wasm"
DEFAULT_RA2 = Path("I:/SteamLibrary/steamapps/common/Command & Conquer Red Alert II")

RE_BOT_LINE = re.compile(r"^bot seat=1 .*$", re.M)


def field(pattern: str, text: str, default=None):
    m = re.search(pattern, text, re.M)
    return m.group(1) if m else default
RE_C1 = re.compile(
    r"^computer Computer1 \(([^)]*)\) defeated=(\S+) buildings=(\d+) objects=(\d+) "
    r"credits=(\d+) spent=(\d+) built=(\d+) units_lost=(\d+) buildings_lost=(\d+)", re.M)
RE_C2 = re.compile(
    r"^computer Computer2 \(([^)]*)\) defeated=(\S+) buildings=(\d+) objects=(\d+) "
    r"credits=(\d+) spent=(\d+) built=(\d+) units_lost=(\d+) buildings_lost=(\d+)", re.M)
RE_TICKS = re.compile(r"^ticks=(\d+) total_s=([\d.]+) mean_ms=([\d.]+)", re.M)
RE_DECIDED = re.compile(r"^tick=(\d+) match decided", re.M)


def dev_cases() -> list[dict]:
    data = json.loads(MANIFEST.read_text(encoding="utf-8"))
    by_seed = {c["seed"]: c for c in data["cases"]}
    return [by_seed[s] for s in data["suites"]["dev"]]


def parse_log(text: str) -> dict:
    def nums(m, keys):
        if not m:
            return {}
        g = m.groups()
        out = {}
        for i, k in enumerate(keys):
            v = g[i]
            out[k] = int(v) if v.isdigit() else v
        return out

    bot_line = RE_BOT_LINE.search(text)
    bl = bot_line.group(0) if bot_line else ""
    b = {
        "house": field(r"\bhouse=(\S+)", bl),
        "sha256": field(r"\bsha256=([0-9a-f]+)", bl),
        "stopped": field(r"\bstopped=(\S+)", bl),
        "stop_tick": field(r"\bstop_tick=(\S+)", bl),
        "frames": field(r"\bframes=(\d+)", bl),
        "reason": field(r'\breason="([^"]*)"', bl) or field(r"\breason=(\S+)", bl),
    }
    c1 = RE_C1.search(text)
    c2 = RE_C2.search(text)
    ticks = RE_TICKS.search(text)
    decided = RE_DECIDED.search(text)

    one = nums(c1, ["c1_role", "c1_defeated", "c1_buildings", "c1_objects", "c1_credits",
                    "c1_spent", "c1_built", "c1_units_lost", "c1_buildings_lost"])
    two = nums(c2, ["c2_role", "c2_defeated", "c2_buildings", "c2_objects", "c2_credits",
                    "c2_spent", "c2_built", "c2_units_lost", "c2_buildings_lost"])
    t = nums(ticks, ["sim_ticks", "total_s", "mean_ms"]) if ticks else {}

    d1 = str(one.get("c1_defeated", "")).lower() == "true"
    d2 = str(two.get("c2_defeated", "")).lower() == "true"
    stopped = str(b.get("stopped", "")).lower() == "yes"
    if stopped:
        # The bot exceeded its operation budget and the native AI took over;
        # the result is not the bot's, so do not count it as a win/loss.
        outcome = "bot_stopped"
    elif d1 and not d2:
        outcome = "lost"
    elif d2 and not d1:
        outcome = "won"
    elif d1 and d2:
        outcome = "draw"
    else:
        outcome = "unresolved"

    return {
        "outcome": outcome,
        "decided_tick": int(decided.group(1)) if decided else None,
        "stopped": b.get("stopped"),
        "stop_reason": b.get("reason"),
        "sha256": b.get("sha256"),
        **t, **one, **two,
    }


def run_case(job: dict) -> dict:
    case = job["case"]
    out: Path = job["out"]
    seed = case["seed"]
    log = out / f"{seed}.log"
    cmd = [
        job["simbench"], "--ra2-dir", job["ra2"], "--scenario", "skirmish",
        "--map", case["map"], "--seed", str(seed), "--ticks", str(job["ticks"]),
        "--computers", "2",
        "--countries", f"{COUNTRY[case['local']]},{COUNTRY[case['opponent']]}",
        "--bot", f"1={job['wasm']}",
        "--original-ai", "2", "--difficulty", "hard",
    ]
    t0 = time.time()
    try:
        with log.open("w", encoding="utf-8", errors="replace") as fh:
            proc = subprocess.run(cmd, stdout=fh, stderr=subprocess.STDOUT,
                                  timeout=job["timeout"])
        ec = proc.returncode
        err = ""
    except subprocess.TimeoutExpired:
        ec, err = "timeout", f"wall timeout {job['timeout']}s"
    except Exception as exc:  # noqa: BLE001
        ec, err = "error", repr(exc)
    wall = round(time.time() - t0, 1)

    row = {
        "seed": seed, "map": case["map"], "local": case["local"],
        "opponent": case["opponent"],
        "v41_baseline": case["baseline"]["outcome"],
        "exit_code": ec, "wall_s": wall, "error": err,
    }
    if log.is_file():
        row.update(parse_log(log.read_text(encoding="utf-8", errors="replace")))
    return row


def do_run(args) -> int:
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    cases = dev_cases()
    if args.seeds:
        wanted = set(args.seeds)
        cases = [c for c in cases if c["seed"] in wanted]
        missing = wanted - {c["seed"] for c in cases}
        if missing:
            print(f"seeds not in dev suite: {sorted(missing)}", file=sys.stderr)
            return 2
    elif args.limit:
        cases = cases[:args.limit]

    wasm = args.wasm.resolve()
    if not wasm.is_file():
        print(f"WASM not found: {wasm}", file=sys.stderr)
        return 2
    ra2 = args.ra2_dir.resolve()
    if not ra2.is_dir():
        print(f"RA2 dir not found: {ra2}", file=sys.stderr)
        return 2

    jobs = [{
        "case": c, "out": out,
        "simbench": args.sim_bench, "wasm": str(wasm), "ra2": str(ra2),
        "ticks": args.ticks, "timeout": args.timeout,
    } for c in cases]

    manifest_note = {
        "mode": "diagnostic (bot WASM in computer seat; not a fair V41 pair)",
        "sim_bench": args.sim_bench,
        "wasm": str(wasm),
        "ra2_dir": str(ra2),
        "ticks": args.ticks,
        "difficulty": "hard",
        "opponent_ai": "Original AI (seat 2)",
        "seat1_country_from": "v41 case.local",
        "seat2_country_from": "v41 case.opponent",
        "cases": len(cases),
        "started": time.strftime("%Y-%m-%d %H:%M:%S"),
    }
    (out / "run.json").write_text(json.dumps(manifest_note, ensure_ascii=False, indent=2),
                                  encoding="utf-8")

    print(f"Running {len(cases)} cases, jobs={args.jobs}, ticks={args.ticks}")
    print(f"  sim-bench: {args.sim_bench}")
    print(f"  wasm:      {wasm}")
    print(f"  out:       {out}")
    rows: list[dict] = []
    with cf.ThreadPoolExecutor(max_workers=args.jobs) as ex:
        futs = {ex.submit(run_case, j): j["case"]["seed"] for j in jobs}
        done = 0
        for fut in cf.as_completed(futs):
            row = fut.result()
            rows.append(row)
            done += 1
            if done % 10 == 0 or done == len(rows):
                print(f"  [{done}/{len(cases)}] {row['seed']} {row['outcome']} "
                      f"wall={row['wall_s']}s", flush=True)

    rows.sort(key=lambda r: r["seed"])
    write_report(out, rows, manifest_note)
    return 0


def write_report(out: Path, rows: list[dict], note: dict) -> None:
    cols = ["seed", "map", "local", "opponent", "v41_baseline", "outcome",
            "exit_code", "wall_s", "decided_tick", "sim_ticks", "stopped",
            "stop_reason", "c1_built", "c1_units_lost", "c1_buildings_lost",
            "c1_spent", "c1_credits", "c2_built", "c2_role", "sha256", "error"]
    with (out / "results.csv").open("w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=cols, extrasaction="ignore")
        w.writeheader()
        for r in rows:
            w.writerow(r)

    from collections import Counter

    def num(row, key, cast=float, default=0):
        try:
            return cast(row.get(key))
        except (TypeError, ValueError):
            return default

    summary = {
        "note": note,
        "total": len(rows),
        "outcomes": dict(Counter(r["outcome"] for r in rows)),
        "v41_baseline_outcomes": dict(Counter(r["v41_baseline"] for r in rows)),
        "bot_stopped": dict(Counter(str(r.get("stopped")) for r in rows)),
        "bot_stop_reasons": dict(Counter(str(r.get("stop_reason")) for r in rows)),
        "exit_codes": dict(Counter(str(r["exit_code"]) for r in rows)),
        "wall_s": {
            "total": round(sum(num(r, "wall_s") for r in rows), 1),
            "mean": round(sum(num(r, "wall_s") for r in rows) / len(rows), 1) if rows else 0,
            "max": max((num(r, "wall_s") for r in rows), default=0),
        },
        "c1_built_total": sum(num(r, "c1_built", int) for r in rows),
        "c1_units_lost_total": sum(num(r, "c1_units_lost", int) for r in rows),
        "errors": [{"seed": r["seed"], "exit_code": r["exit_code"], "error": r["error"]}
                   for r in rows if r["exit_code"] not in (0, "0") or r["error"]],
    }
    (out / "summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    print("\n=== SUMMARY ===")
    print(json.dumps({k: v for k, v in summary.items() if k != "note"},
                     ensure_ascii=False, indent=2))


def do_report(args) -> int:
    out = args.out.resolve()
    rows = []
    with (out / "results.csv").open(encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    note = json.loads((out / "run.json").read_text(encoding="utf-8"))
    write_report(out, rows, note)
    return 0


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run", help="run the dev-120 suite with the bot WASM")
    r.add_argument("--out", type=Path, required=True)
    r.add_argument("--jobs", type=int, default=16)
    r.add_argument("--limit", type=int, help="only run the first N cases (probe)")
    r.add_argument("--seeds", type=int, nargs="+", help="run only these dev seeds (re-run/补跑)")
    r.add_argument("--sim-bench", default=DEFAULT_SIMBENCH)
    r.add_argument("--wasm", type=Path, default=DEFAULT_WASM)
    r.add_argument("--ra2-dir", type=Path, default=DEFAULT_RA2)
    r.add_argument("--ticks", type=int, default=200000)
    r.add_argument("--timeout", type=int, default=420, help="per-case wall timeout in seconds")
    r.set_defaults(func=do_run)
    rp = sub.add_parser("report", help="regenerate report from results.csv")
    rp.add_argument("--out", type=Path, required=True)
    rp.set_defaults(func=do_report)
    args = p.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
