#!/usr/bin/env python3
"""Fixed-map / fixed-seed challenge: SkyLyn America vs the other 10 countries.

One skirmish per opponent country. The SkyLyn bot WASM always occupies
computer seat 1 as America; the Original AI (hard) occupies seat 2 as the
opponent. Map and seed are held constant so ONLY the opponent country varies,
making repeated runs directly comparable.

This is a diagnostic harness, not a fair V41 pair: both seats are
computer-controlled and there is no starting-credit injection. See
docs/legacy/vera20k-autoplay/baseline-120.md for the V41 baseline口径.

Every case MUST produce a recording. A textual log alone is not a valid test:
each case runs two commands -- the live match (log + outcome) and a separate
`--record-skirmish-replay` capture (a replay JSON that can be rendered by
vera20k --replay-video). A case whose replay is missing, unreadable or empty is
marked `replay_missing` in results.csv and listed under summary errors.

Recording caveat (do not over-read the video): sim-bench captures a frame-zero
authored match on a fixed roster. It records every network frame and the map /
seed / house count, but it does NOT carry this harness's WASM bot decisions or
its per-country seat assignment. The replay proves the run is renderable and
reproducible from frame zero; the bot's behaviour evidence stays in the log.

Usage:
  python -B tools/country_challenge.py run --out <dir> [--jobs 4] \\
      [--sim-bench <exe>] [--wasm <file>] [--ra2-dir <dir>] \\
      [--map Arena.mmx] [--seed 20414] [--ticks 200000] [--timeout 420] \\
      [--opponents america,korea,...] [--dry-run]
  python -B tools/country_challenge.py report --out <dir>

Each `run` writes into a fresh --out directory (never overwritten), so the
test can be repeated; `report` regenerates the summary from results.csv.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# The 10 countries the engine's skirmish launcher accepts (autoplay-match
# parse_country / LaunchCountry). Lower-case name -> camel-case launch name.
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
# SkyLyn is fixed to America (seat 1); the other 10 entries are the opponents.
# "other 10 countries" == all launcher countries; America is included so that
# a mirror match is exercised too. Use --opponents to narrow the set.
DEFAULT_OPPONENTS = list(COUNTRY)

DEFAULT_SIMBENCH = (
    "E:/Projects/vera20k/target/owned-worktrees/1cd1e4a5ab9c9602/fast/sim-bench.exe"
)
DEFAULT_WASM = ROOT / "adapters/vera20k-bot/target/wasm32-unknown-unknown/release/skylyn_bot.wasm"
DEFAULT_RA2 = Path("I:/SteamLibrary/steamapps/common/Command & Conquer Red Alert II")
DEFAULT_MAP = "Arena.mmx"
DEFAULT_SEED = 20414

RE_BOT = re.compile(r"^bot seat=1 .*$", re.M)
RE_C1 = re.compile(
    r"^computer Computer1 \(([^)]*)\) defeated=(\S+) buildings=(\d+) objects=(\d+) "
    r"credits=(\d+) spent=(\d+) built=(\d+) units_lost=(\d+) buildings_lost=(\d+)", re.M)
RE_C2 = re.compile(
    r"^computer Computer2 \(([^)]*)\) defeated=(\S+) buildings=(\d+) objects=(\d+) "
    r"credits=(\d+) spent=(\d+) built=(\d+) units_lost=(\d+) buildings_lost=(\d+)", re.M)
RE_TICKS = re.compile(r"^ticks=(\d+) total_s=([\d.]+) mean_ms=([\d.]+)", re.M)
RE_DECIDED = re.compile(r"^tick=(\d+) match decided", re.M)

C1_KEYS = ["c1_role", "c1_defeated", "c1_buildings", "c1_objects", "c1_credits",
           "c1_spent", "c1_built", "c1_units_lost", "c1_buildings_lost"]
C2_KEYS = ["c2_role", "c2_defeated", "c2_buildings", "c2_objects", "c2_credits",
           "c2_spent", "c2_built", "c2_units_lost", "c2_buildings_lost"]


def field(pattern: str, text: str, default=None):
    m = re.search(pattern, text, re.M)
    return m.group(1) if m else default


def nums(m, keys):
    if not m:
        return {}
    out = {}
    for k, v in zip(keys, m.groups()):
        out[k] = int(v) if v.isdigit() else v
    return out


def parse_log(text: str) -> dict:
    bl = RE_BOT.search(text)
    bl = bl.group(0) if bl else ""
    bot = {
        "sha256": field(r"\bsha256=([0-9a-f]+)", bl),
        "stopped": field(r"\bstopped=(\S+)", bl),
        "stop_reason": field(r'\breason="([^"]*)"', bl) or field(r"\breason=(\S+)", bl),
        "frames": field(r"\bframes=(\d+)", bl),
    }
    one = nums(RE_C1.search(text), C1_KEYS)
    two = nums(RE_C2.search(text), C2_KEYS)
    t = nums(RE_TICKS.search(text), ["sim_ticks", "total_s", "mean_ms"])
    decided = RE_DECIDED.search(text)

    d1 = str(one.get("c1_defeated", "")).lower() == "true"   # SkyLyn (America)
    d2 = str(two.get("c2_defeated", "")).lower() == "true"   # Original AI
    stopped = str(bot["stopped"]).lower() == "yes"
    if stopped:
        outcome = "bot_stopped"       # budget exceeded; native AI took over
    elif d1 and not d2:
        outcome = "lost"
    elif d2 and not d1:
        outcome = "won"
    elif d1 and d2:
        outcome = "draw"
    else:
        outcome = "unresolved"        # ran out of ticks without a decision

    return {
        "outcome": outcome,
        "decided_tick": int(decided.group(1)) if decided else None,
        **bot, **t, **one, **two,
    }


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# rustc 1.99 + `--compress-relocations` encodes the call_indirect table index
# as a 5-byte overlong LEB (`80 80 80 80 00`). The engine's wasmparser 0.245
# requires the MVP single-byte `00` for that field and rejects the module with
# "zero byte expected". Rewrite the table index to `00` followed by four nop
# bytes: same total length (no section-size fixes), identical semantics.
# The type index keeps its overlong form so relocation targets are untouched.
_RE_CALL_INDIRECT = re.compile(
    rb"\x11[\x80-\x8f]\x80\x80\x80[\x00-\x0f]\x80\x80\x80\x80\x00")


def normalize_wasm(src: Path, dst: Path) -> int:
    """Write an engine-loadable copy of the WASM; return patches applied."""
    data = src.read_bytes()
    patched, n = _RE_CALL_INDIRECT.subn(
        lambda m: m.group(0)[:6] + b"\x00\x01\x01\x01\x01", data)
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(patched)
    return n


def build_command(cfg: dict, opponent: str) -> list[str]:
    return [
        cfg["simbench"], "--ra2-dir", cfg["ra2"],
        "--scenario", "skirmish",
        "--map", cfg["map"], "--seed", str(cfg["seed"]),
        "--ticks", str(cfg["ticks"]),
        "--computers", "2",
        "--countries", f"{COUNTRY['america']},{COUNTRY[opponent]}",
        "--bot", f"1={cfg['wasm']}",
        "--original-ai", "2", "--difficulty", "hard",
    ]


def build_replay_command(cfg: dict, opponent: str, replay: Path) -> list[str]:
    """Capture a renderable frame-zero replay for the same map/seed/ticks.

    sim-bench handles `--record-skirmish-replay` on a separate early-return
    path: it cannot be combined with `--bot`, so this is a second invocation.
    """
    # The frame-zero authored capture cannot run as long as the live match:
    # a map's trigger holds can stop it early (e.g. Arena.mmx stops ~11814
    # frames), and it does not carry the bot. Keep it short and independent of
    # the match tick budget so a valid, renderable replay is always produced.
    return [
        cfg["simbench"], "--ra2-dir", cfg["ra2"],
        "--scenario", "skirmish",
        "--map", cfg["map"], "--seed", str(cfg["seed"]),
        "--ticks", str(cfg["replay_ticks"]),
        "--computers", "2",
        "--record-skirmish-replay", str(replay),
    ]


REPLAY_KEYS = ("header", "startup", "ticks", "ending")


def validate_replay(path: Path) -> tuple[bool, int]:
    """A replay counts only if it parses and has startup + at least one tick."""
    if not path.is_file():
        return False, 0
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        if not all(k in data for k in REPLAY_KEYS):
            return False, 0
        ticks = len(data.get("ticks") or [])
        if not isinstance(data.get("startup"), dict) or ticks < 1:
            return False, 0
        return True, ticks
    except (OSError, ValueError, TypeError):
        return False, 0


def run_case(job: dict) -> dict:
    cfg, opponent = job["cfg"], job["opponent"]
    out = job["out"]
    log = out / f"vs_{opponent}.log"
    replay = out / "replays" / f"vs_{opponent}.json"
    replay.parent.mkdir(parents=True, exist_ok=True)

    # 1) Live match: produces the textual log and the outcome fields.
    cmd = build_command(cfg, opponent)
    t0 = time.time()
    try:
        with log.open("w", encoding="utf-8", errors="replace") as fh:
            proc = subprocess.run(cmd, stdout=fh, stderr=subprocess.STDOUT,
                                  timeout=cfg["timeout"])
        ec, err = proc.returncode, ""
    except subprocess.TimeoutExpired:
        ec, err = "timeout", f"wall timeout {cfg['timeout']}s"
    except Exception as exc:  # noqa: BLE001
        ec, err = "error", repr(exc)
    wall = round(time.time() - t0, 1)

    row = {
        "opponent": opponent,
        "seat1_country": "america",
        "map": cfg["map"], "seed": cfg["seed"],
        "exit_code": ec, "wall_s": wall, "error": err,
    }
    if log.is_file():
        text = log.read_text(encoding="utf-8", errors="replace")
        row.update(parse_log(text))
        if ec not in (0, "0") and "admits at most" in text:
            row["outcome"] = "launch_error"
        elif ec not in (0, "0", "timeout", "error") and "outcome" not in row:
            row["outcome"] = "launch_or_runtime_failure"
    row.setdefault("outcome", "launch_or_runtime_failure")

    # 2) Mandatory recording. A log-only case is not a valid test.
    row["replay"] = str(replay.relative_to(out)).replace("\\", "/")
    replay_log = out / "replays" / f"vs_{opponent}.capture.log"
    replay_cmd = build_replay_command(cfg, opponent, replay)
    try:
        with replay_log.open("w", encoding="utf-8", errors="replace") as fh:
            rproc = subprocess.run(replay_cmd, stdout=fh, stderr=subprocess.STDOUT,
                                   timeout=cfg["timeout"])
        r_ec, r_err = rproc.returncode, ""
    except subprocess.TimeoutExpired:
        r_ec, r_err = "timeout", f"replay wall timeout {cfg['timeout']}s"
    except Exception as exc:  # noqa: BLE001
        r_ec, r_err = "error", repr(exc)
    ok, n_ticks = validate_replay(replay)
    row["replay_ok"] = "yes" if ok else "no"
    row["replay_ticks"] = n_ticks
    row["replay_exit_code"] = r_ec
    if ok:
        row["replay_sha256"] = sha256(replay)
    else:
        reason = r_err or f"record exit={r_ec}"
        row["error"] = f"{row.get('error', '')} replay_missing({reason})".strip()
        row["outcome"] = "replay_missing"
    return row


COLS = ["opponent", "seat1_country", "map", "seed", "outcome", "exit_code",
        "wall_s", "decided_tick", "sim_ticks", "stopped", "stop_reason",
        "sha256", "c1_built", "c1_units_lost", "c1_buildings_lost",
        "c1_spent", "c2_built", "c2_units_lost", "c2_buildings_lost", "c2_role",
        "replay", "replay_ok", "replay_ticks", "replay_exit_code", "replay_sha256", "error"]


def write_report(out: Path, rows: list[dict], note: dict) -> None:
    with (out / "results.csv").open("w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=COLS, extrasaction="ignore")
        w.writeheader()
        for r in rows:
            w.writerow(r)

    def num(row, key, cast=float, default=0):
        try:
            return cast(row.get(key))
        except (TypeError, ValueError):
            return default

    outcomes = Counter(r["outcome"] for r in rows)
    decided = outcomes["won"] + outcomes["lost"] + outcomes["draw"]
    n_replay = sum(str(r.get("replay_ok", "")).lower() == "yes" for r in rows)
    summary = {
        "note": note,
        "total": len(rows),
        "opponents": [r["opponent"] for r in rows],
        "outcomes": dict(outcomes),
        "decided_games": decided,
        "skylyn_win_rate_of_decided": (
            round(outcomes["won"] / decided, 4) if decided else None),
        "recording": {
            "required": True,
            "with_replay": n_replay,
            "missing_replay": len(rows) - n_replay,
            "complete": n_replay == len(rows),
            "caveat": "sim-bench frame-zero authored replay: renderable and "
                      "reproducible from frame zero, but does not contain this "
                      "harness's WASM bot decisions or per-country seats.",
        },
        "wall_s": {
            "total": round(sum(num(r, "wall_s") for r in rows), 1),
            "max": max((num(r, "wall_s") for r in rows), default=0),
        },
        "per_opponent": [
            {"opponent": r["opponent"], "outcome": r["outcome"],
             "decided_tick": r.get("decided_tick"),
             "c1_built": r.get("c1_built"), "c2_built": r.get("c2_built"),
             "replay_ok": r.get("replay_ok"), "replay_ticks": r.get("replay_ticks"),
             "wall_s": r.get("wall_s")}
            for r in rows
        ],
        "errors": [
            {"opponent": r["opponent"], "outcome": r["outcome"],
             "exit_code": r["exit_code"], "error": r.get("error")}
            for r in rows if r["outcome"] not in ("won", "lost", "draw")
        ],
    }
    (out / "summary.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2), encoding="utf-8")
    print("\n=== SUMMARY ===")
    print(json.dumps({k: v for k, v in summary.items() if k != "note"},
                     ensure_ascii=False, indent=2))


def do_run(args) -> int:
    out = args.out.resolve()
    if out.exists() and any(out.iterdir()):
        print(f"output dir is not empty: {out}", file=sys.stderr)
        return 2
    out.mkdir(parents=True, exist_ok=True)

    simbench = args.sim_bench
    wasm = args.wasm.resolve()
    ra2 = args.ra2_dir.resolve()
    if not Path(simbench).is_file():
        print(f"sim-bench not found: {simbench}", file=sys.stderr)
        return 2
    if not wasm.is_file():
        print(f"WASM not found: {wasm}", file=sys.stderr)
        return 2
    if not ra2.is_dir():
        print(f"RA2 dir not found: {ra2}", file=sys.stderr)
        return 2
    wasm_orig_sha = sha256(wasm)

    opponents = args.opponents or DEFAULT_OPPONENTS
    bad = [c for c in opponents if c not in COUNTRY]
    if bad:
        print(f"unknown opponents: {bad}; valid: {sorted(COUNTRY)}", file=sys.stderr)
        return 2

    # Produce the engine-loadable WASM working copy inside --out.
    wasm_run = out / "skylyn_bot.loadable.wasm"
    patches = normalize_wasm(wasm, wasm_run)
    wasm_run_sha = sha256(wasm_run)

    # Clamp the capture length to the match budget: a short smoke run cannot
    # record more frames than it simulates.
    replay_ticks = min(args.replay_ticks, args.ticks)
    cfg = {
        "simbench": simbench, "wasm": str(wasm_run), "ra2": str(ra2),
        "map": args.map, "seed": args.seed, "ticks": args.ticks,
        "replay_ticks": replay_ticks, "timeout": args.timeout,
    }
    probe = out / "replays" / "vs_OPPONENT.json"
    commands = []
    for o in opponents:
        commands.append({
            "opponent": o,
            "match": [str(x) for x in build_command(cfg, o)],
            "record": [str(x) for x in build_replay_command(
                cfg, o, out / "replays" / f"vs_{o}.json")],
        })
    if args.dry_run:
        print(json.dumps(commands, ensure_ascii=False, indent=2))
        return 0

    note = {
        "mode": "diagnostic: SkyLyn America bot (seat 1) vs Original AI hard (seat 2); "
                "fixed map + fixed seed, country varies",
        "sim_bench": simbench,
        "wasm_source": str(wasm),
        "wasm_source_sha256": wasm_orig_sha,
        "wasm_run_copy": str(wasm_run),
        "wasm_run_sha256": wasm_run_sha,
        "wasm_tableidx_patches": patches,
        "wasm_patch_note": "call_indirect table index overlong LEB -> MVP single-byte 00 "
                           "+ 4 nop (equal length, engine wasmparser 0.245 compatibility)",
        "ra2_dir": str(ra2),
        "map": args.map, "seed": args.seed, "ticks": args.ticks,
        "replay_ticks": replay_ticks,
        "difficulty": "hard",
        "seat1": "America (SkyLyn bot WASM)",
        "seat2": "Original AI (country varies)",
        "opponents": opponents,
        "replay_required": True,
        "replay_note": "each case records a frame-zero authored replay under "
                       "replays/ and is invalid if the replay is missing or empty",
        "started": time.strftime("%Y-%m-%d %H:%M:%S"),
    }
    (out / "run.json").write_text(
        json.dumps(note, ensure_ascii=False, indent=2), encoding="utf-8")

    print(f"Running {len(opponents)} countries, jobs={args.jobs}, "
          f"map={args.map}, seed={args.seed}, ticks={args.ticks}")
    print(f"  wasm source sha256={wasm_orig_sha}")
    print(f"  wasm run copy sha256={wasm_run_sha} (tableidx patches={patches})")
    import concurrent.futures as cf
    jobs = [{"cfg": cfg, "opponent": o, "out": out} for o in opponents]
    rows: list[dict] = []
    with cf.ThreadPoolExecutor(max_workers=args.jobs) as ex:
        futs = {ex.submit(run_case, j): j["opponent"] for j in jobs}
        for fut in cf.as_completed(futs):
            row = fut.result()
            rows.append(row)
            print(f"  vs {row['opponent']:<13} {row['outcome']:<24} "
                  f"replay={row.get('replay_ok', '?'):<3} "
                  f"wall={row['wall_s']}s", flush=True)

    rows.sort(key=lambda r: opponents.index(r["opponent"]))
    write_report(out, rows, note)
    return 0


def do_report(args) -> int:
    out = args.out.resolve()
    with (out / "results.csv").open(encoding="utf-8") as fh:
        rows = list(csv.DictReader(fh))
    note = json.loads((out / "run.json").read_text(encoding="utf-8"))
    # Legacy log-only runs predate the replay columns. Re-validate any replay
    # paths they do carry and backfill status so the summary is honest.
    for r in rows:
        if not r.get("replay_ok"):
            rel = r.get("replay")
            ok, n_ticks = validate_replay(out / rel) if rel else (False, 0)
            r["replay_ok"] = "yes" if ok else "no"
            r["replay_ticks"] = n_ticks
            if ok and not r.get("replay_sha256"):
                r["replay_sha256"] = sha256(out / rel)
    write_report(out, rows, note)
    return 0


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run", help="run the fixed-map/seed 10-country challenge")
    r.add_argument("--out", type=Path, required=True)
    r.add_argument("--jobs", type=int, default=4)
    r.add_argument("--sim-bench", default=DEFAULT_SIMBENCH)
    r.add_argument("--wasm", type=Path, default=DEFAULT_WASM)
    r.add_argument("--ra2-dir", type=Path, default=DEFAULT_RA2)
    r.add_argument("--map", default=DEFAULT_MAP)
    r.add_argument("--seed", type=int, default=DEFAULT_SEED)
    r.add_argument("--ticks", type=int, default=200000)
    r.add_argument("--replay-ticks", type=int, default=9000,
                   help="frames for the frame-zero authored replay (short: maps "
                        "with trigger holds stop long captures early); clamped to --ticks")
    r.add_argument("--timeout", type=int, default=420, help="per-case wall timeout (s)")
    r.add_argument("--opponents", help="comma-separated override of opponent countries")
    r.add_argument("--dry-run", action="store_true", help="print commands only")
    r.set_defaults(func=do_run)
    rp = sub.add_parser("report", help="regenerate summary from results.csv")
    rp.add_argument("--out", type=Path, required=True)
    rp.set_defaults(func=do_report)
    args = p.parse_args(argv)
    if getattr(args, "opponents", None):
        args.opponents = [c.strip().lower() for c in args.opponents.split(",")]
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
