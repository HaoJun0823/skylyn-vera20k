#!/usr/bin/env python3
"""Run reproducible C87 validation stages; no unavailable stage can pass.
Default verifies archive/boundary and runs core + prepared native Rust tests.
Optional SDK build is deliberately separate from the native smoke.
"""
from __future__ import annotations
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[1]

def main() -> int:
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--engine-zip",required=True,type=Path)
    p.add_argument("--engine",type=Path,help="prepared engine root; required for compile gate")
    p.add_argument("--static-only",action="store_true",help="only Python/static tests; not a release gate")
    p.add_argument("--wasm",action="store_true",help="also build experimental Move-only SDK guest")
    p.add_argument("--report",type=Path,help="new JSON report, never overwritten")
    a=p.parse_args()
    results={}
    def run(name,cmd,cwd=ROOT):
        print(f"\n== {name} ==",flush=True)
        try:
            status=subprocess.run(cmd,cwd=cwd,check=False).returncode
            results[name]="PASS" if status==0 else "FAIL"
        except OSError as e:
            print(e,file=sys.stderr)
            results[name]="BLOCKED"
    run("legacy_sha_and_boundary",[sys.executable,str(ROOT/"tools/verify_extraction.py"),"--original-zip",str(a.engine_zip.resolve())])
    run("native_overlay_check",[sys.executable,str(ROOT/"tools/prepare_native_smoke.py"),"--engine-zip",str(a.engine_zip.resolve()),"--check"])
    run("python_adversarial_tests",[sys.executable,"-B",str(ROOT/"tools/test_native_smoke.py")])
    if a.static_only:
        results.update(core_rust="NOT_RUN",native_rust="NOT_RUN",wasm_guest="NOT_RUN",native_gameplay="NOT_RUN")
    else:
        cargo=shutil.which("cargo")
        if not cargo:
            results.update(core_rust="BLOCKED",native_rust="BLOCKED",wasm_guest="BLOCKED" if a.wasm else "NOT_RUN")
        else:
            run("core_rust",[cargo,"test","--locked"])
            if not a.engine or not (a.engine.resolve()/"autoplay/src/skylyn_bridge.rs").is_file():
                results["native_rust"]="BLOCKED"
            else:
                run("native_rust",[cargo,"test","--locked","-p","vera20k-autoplay","--features","retail-fixture",
                    "--bin","autoplay-match","skylyn_bridge::tests"],a.engine.resolve())
            if a.wasm:
                # The SDK revision is pinned, but no guest lockfile was delivered.
                # Build in its own cwd so the existing target config is honored.
                run("wasm_guest",[cargo,"build","--release","--target","wasm32-unknown-unknown"],
                    ROOT/"adapters/vera20k-copilot")
                wasm=ROOT/"adapters/vera20k-copilot/target/wasm32-unknown-unknown/release/skylyn_ra2_copilot.wasm"
                if results["wasm_guest"]=="PASS" and (not wasm.is_file() or wasm.open("rb").read(8)!=b"\0asm\x01\0\0\0"):
                    results["wasm_guest"]="FAIL"
            else: results["wasm_guest"]="NOT_RUN"
        results["native_gameplay"]="NOT_RUN"  # run_native_smoke.py is a separate native live gate
    payload={"stage_results":results,"static_only":a.static_only,
        "scope":"static/compile gates; not full AutoPlay or gameplay certification"}
    print("\n"+json.dumps(payload,ensure_ascii=False,indent=2))
    if a.report:
        with a.report.open("x",encoding="utf-8") as f: json.dump(payload,f,ensure_ascii=False,indent=2)
    required=["legacy_sha_and_boundary","native_overlay_check","python_adversarial_tests"]
    if not a.static_only: required+=["core_rust","native_rust"]+(["wasm_guest"] if a.wasm else [])
    if any(results[n]!="PASS" for n in required): return 1
    print("PASS STATIC ONLY" if a.static_only else "PASS REQUESTED COMPILE GATES; GAMEPLAY STILL NOT RUN")
    return 0
if __name__=="__main__": raise SystemExit(main())
