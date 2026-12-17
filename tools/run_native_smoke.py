#!/usr/bin/env python3
"""Run the native headless smoke or validate a captured log. Python 3.11+.
PASS requires one exact arm -> stage -> native queue -> later observed arrival,
no failure line and a successful engine process. A log-only check is not a run.
"""
from __future__ import annotations
import argparse
from pathlib import Path
import re
import shutil
import subprocess
import sys

PREFIX = "SKYLYN_SMOKE "
EVENT = re.compile(
    r"(?P<event>armed|staged|queued|arrived) actor=(?P<actor>\d+)"
    r"(?: from=(?P<fx>\d+),(?P<fy>\d+))? to=(?P<x>\d+),(?P<y>\d+) tick=(?P<tick>\d+)$"
)

def validate_trace(lines) -> tuple[int, tuple[int,int], int, int]:
    events = []
    for line in lines:
        pos = line.find(PREFIX)
        if pos < 0: continue
        msg = line[pos + len(PREFIX):].strip()
        if msg.startswith("failed"):
            raise ValueError("native brain reported " + msg)
        match = EVENT.fullmatch(msg)
        if not match: raise ValueError("unrecognized smoke trace: " + msg)
        events.append(match.groupdict())
    if [r["event"] for r in events] != ["armed", "staged", "queued", "arrived"]:
        raise ValueError("expected exactly one ordered armed/staged/queued/arrived sequence")
    ids = {(int(r["actor"]), int(r["x"]), int(r["y"])) for r in events}
    if len(ids) != 1: raise ValueError("actor or destination changed between receipts")
    actor,x,y = ids.pop()
    if not 1 <= actor <= 2**63-1 or not (0 <= x <= 65535 and 0 <= y <= 65535):
        raise ValueError("actor or destination outside supported identity range")
    arm,stage,queue,arrive = (int(r["tick"]) for r in events)
    if not arm == stage == queue < arrive:
        raise ValueError("receipt/arrival ticks do not prove a later observation")
    if any(r["fx"] is not None or r["fy"] is not None for r in events[1:]):
        raise ValueError("only armed can report origin")
    initial = events[0]
    if initial["fx"] is None or initial["fy"] is None:
        raise ValueError("missing observed origin")
    origin = (int(initial["fx"]), int(initial["fy"]))
    if origin == (x,y) or any(not 0 <= n <= 65535 for n in origin):
        raise ValueError("origin is invalid or equals destination")
    if arrive - arm > 480:
        raise ValueError("arrival after smoke deadline")
    return actor,(x,y),arm,arrive

def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verify-log",type=Path,help="trace-only check; no process exit evidence")
    p.add_argument("--engine",type=Path,help="NEW prepared engine tree")
    p.add_argument("--ra2-dir",type=Path,help="your installed retail game assets")
    p.add_argument("--log",type=Path,help="NEW log to save; never overwritten")
    p.add_argument("--map", default="Death.mmx")
    p.add_argument("--seed", type=int, default=24301)
    p.add_argument("--ticks", type=int, default=720)
    p.add_argument("--release",action="store_true")
    a = p.parse_args()
    try:
        if a.verify_log:
            if a.engine or a.ra2_dir or a.log:
                p.error("--verify-log cannot be combined with run arguments")
            with a.verify_log.open(encoding="utf-8",errors="replace") as f:
                result=validate_trace(f)
            print(f"PASS TRACE ONLY: actor={result[0]} cell={result[1]} ticks={result[2:]} (engine exit not verified)")
            return 0
        if not a.engine or not a.ra2_dir or not a.log:
            p.error("run requires --engine, --ra2-dir, --log")
        engine=a.engine.resolve()
        assets=a.ra2_dir.resolve()
        if not (engine/"autoplay/src/skylyn_bridge.rs").is_file() or not (engine/"_skylyn_native/Cargo.toml").is_file():
            raise ValueError("engine overlay missing; run prepare_native_smoke.py first")
        if not assets.is_dir(): raise ValueError("retail install directory missing")
        if not 0 <= a.seed <= 2**32-1 or a.ticks < 1:
            raise ValueError("invalid seed or tick count")
        if not shutil.which("cargo"):
            print("BLOCKED: cargo not installed; no native run took place",file=sys.stderr)
            return 2
        command=["cargo","run","--locked","-p","vera20k-autoplay","--features","retail-fixture",
                 "--bin","autoplay-match"]
        if a.release: command.append("--release")
        command+=["--","--brain","skylyn-smoke","--ra2-dir",str(assets),"--map",a.map,
                  "--seed",str(a.seed),"--ticks",str(a.ticks),"--units","10",
                  "--progress","120","--per-frame","8"]
        # Exclusive log creation protects evidence from previous runs.
        with a.log.resolve().open("x",encoding="utf-8") as log:
            process=subprocess.Popen(command,cwd=engine,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                text=True,encoding="utf-8",errors="replace",bufsize=1)
            assert process.stdout is not None
            try:
                for line in process.stdout:
                    print(line,end="",flush=True)
                    log.write(line)
                    log.flush()
                status=process.wait()
            except BaseException:
                process.terminate()
                process.wait()
                raise
        if status != 0:
            raise ValueError(f"engine exited {status}; inspect {a.log}")
        with a.log.open(encoding="utf-8") as f: result=validate_trace(f)
        print(f"PASS NATIVE SMOKE: actor={result[0]} cell={result[1]} ticks={result[2:]} engine_exit=0")
        return 0
    except (ValueError,OSError) as e:
        print(f"FAIL: {e}",file=sys.stderr)
        return 1

if __name__ == "__main__": raise SystemExit(main())
