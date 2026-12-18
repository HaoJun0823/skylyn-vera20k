#!/usr/bin/env python3
"""Cumulative M10 S0/S1 gates; S2 native effects and S3 parity never inferred."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
SDK = ROOT / "migration2/reference/sdk/src/sys.rs"
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

class Reader:
    def __init__(self, data):
        self.data = data
        self.at = 0
    def take(self, n):
        if n < 0 or self.at + n > len(self.data):
            raise ValueError("truncated WASM section")
        v = self.data[self.at:self.at + n]
        self.at += n
        return v
    def byte(self):
        return self.take(1)[0]
    def u32(self):
        value = 0
        for i in range(5):
            b = self.byte()
            value |= (b & 127) << (7 * i)
            if not b & 128:
                if value > 0xffffffff:
                    raise ValueError("WASM u32 overflow")
                return value
        raise ValueError("invalid WASM u32")
    def name(self):
        return self.take(self.u32()).decode("utf-8")
    def done(self):
        return self.at == len(self.data)

def inspect_wasm(data, world, required_exports, abi):
    r = Reader(data)
    if r.take(8) != b"\x00asm\x01\x00\x00\x00":
        raise ValueError("not a WASM v1 binary")
    imports, exports = [], {}
    seen = set()
    while not r.done():
        section_id = r.byte()
        section = Reader(r.take(r.u32()))
        if section_id not in (2, 7):
            continue
        if section_id in seen:
            raise ValueError("duplicate import/export section")
        seen.add(section_id)
        count = section.u32()
        for _ in range(count):
            if section_id == 2:
                module, name, kind = section.name(), section.name(), section.byte()
                if kind != 0:
                    raise ValueError("non-function guest import")
                section.u32()  # type index; full signature validation is the engine's job
                if module != world or name not in abi:
                    raise ValueError(f"unexpected import {module}::{name}")
                imports.append(name)
            else:
                name, kind = section.name(), section.byte()
                section.u32()
                if name in exports:
                    raise ValueError("duplicate export name")
                exports[name] = kind
        if not section.done():
            raise ValueError("trailing import/export bytes")
    if not imports:
        raise ValueError("missing expected host imports")
    if exports.get("memory") != 2 or any(exports.get(name) != 0 for name in required_exports):
        raise ValueError("missing required memory/callback export")
    return {"world": world, "imports": sorted(set(imports)), "exports": sorted(exports)}

def abi_names(world):
    text = SDK.read_text()
    match = re.search(r'\#\[link\(wasm_import_module = "' + re.escape(world)
                      + r'"\)\]\s*unsafe extern "C" \{(.*?)\n\}', text, re.S)
    if not match:
        raise ValueError("unknown frozen SDK world")
    return set(re.findall(r"pub fn (\w+)\(", match.group(1)))

class Gates:
    def __init__(self, output):
        output.mkdir(parents=True, exist_ok=False)
        self.output = output
        self.rows = {}
    def record(self, name, status, command=None, code=None, detail="", log=""):
        path = self.output / (name + ".log")
        with path.open("x", encoding="utf-8") as f:
            f.write(log)
        self.rows[name] = {"status":status, "command":command, "exit_code":code,
                           "detail":detail, "log":path.name, "log_sha256":sha(path)}
    def run(self, name, cmd, *, cwd=ROOT, env=None):
        cmd = list(map(str, cmd))
        try:
            p = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, text=True, errors="replace",
                               timeout=1800, check=False)
            status = "PASS" if p.returncode == 0 else "FAIL"
            self.record(name,status,cmd,p.returncode,log=p.stdout)
        except FileNotFoundError as e:
            self.record(name,"BLOCKED",cmd,detail=str(e),log=str(e)+"\n")
        except subprocess.TimeoutExpired as e:
            log=e.stdout or b""
            if isinstance(log, bytes):
                log=log.decode("utf-8",errors="replace")
            self.record(name,"FAIL",cmd,detail="timeout (1800 s)",log=log)
        except OSError as e:
            self.record(name,"BLOCKED",cmd,detail=str(e),log=str(e)+"\n")
        print(f"{name}: {self.rows[name]['status']}", flush=True)
        return self.rows[name]["status"]
    def wasm(self,name,path,world,exports):
        try:
            result=inspect_wasm(path.read_bytes(),world,exports,abi_names(world))
            result.update(path=str(path),sha256=sha(path),bytes=path.stat().st_size)
            self.record(name,"PASS",detail="WASM import namespace/name + callback/memory export only",
                        log=json.dumps(result,indent=2)+"\n")
        except (OSError,ValueError) as e:
            self.record(name,"FAIL",detail=str(e),log=str(e)+"\n")

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sdk",required=True,type=Path)
    p.add_argument("--engine",required=True,type=Path)
    p.add_argument("--output",required=True,type=Path,help="new directory; never overwrite evidence")
    p.add_argument("--stage",choices=("s0","s1"),default="s0")
    p.add_argument("--offline",action="store_true",help="add --offline to Cargo commands")
    a=p.parse_args()
    sdk,engine=a.sdk.resolve(),a.engine.resolve()
    if not sdk.is_file() or not engine.is_file():
        p.error("both exact reference ZIPs must exist")
    g=Gates(a.output.resolve())
    py=[sys.executable,"-B"]
    g.run("archive_boundary",py+["tools/verify_extraction.py"])
    g.run("python_regressions",py+["-m","unittest","discover","-s","tools","-p","test_*.py","-v"])
    for tag in ("m03c","m03d","m03e"):
        g.run(tag,py+[f"tools/verify_{tag}_native_contract.py",engine,sdk])
    for tag in ("m03f","m03g","m04","m05","m06"):
        g.run(tag,py+[f"tools/verify_{tag}_source.py"])
    for tag in ("m07","m08","m09","m10"):
        g.run(tag,py+[f"tools/verify_{tag}_source.py","--sdk",sdk,"--engine",engine])
    s0_names=list(g.rows)
    env=os.environ.copy()
    env["CARGO_TARGET_DIR"]=str(g.output/"cargo-target")
    cargo_extra=["--offline"] if a.offline else []
    s1_names=["cargo_version","rustc_version","installed_targets","core_check","core_tests",
              "bot_build","bot_wasm_names","copilot_build","copilot_wasm_names"]
    if a.stage=="s1":
        g.run("cargo_version",["cargo","--version"],env=env)
        g.run("rustc_version",["rustc","--version"],env=env)
        # Informational: rustup may be absent on a valid system Rust install.
        g.run("installed_targets",["rustup","target","list","--installed"],env=env)
        g.run("core_check",["cargo","check","--locked","--tests"]+cargo_extra,env=env)
        g.run("core_tests",["cargo","test","--locked","--no-fail-fast"]+cargo_extra,env=env)
        guests=[
            ("bot","vera20k-bot","skylyn_bot","vera:sim@1.0",["on_frame","on_events"]),
            ("copilot","vera20k-copilot","skylyn_ra2_copilot","vera:client@1.0",
             ["client_on_start","client_on_render","client_on_events"]),
        ]
        for name,folder,stem,world,exports in guests:
            status=g.run(name+"_build",["cargo","build","--locked","--target","wasm32-unknown-unknown","--release"]+cargo_extra,
                         cwd=ROOT/"adapters"/folder,env=env)
            if status=="PASS":
                g.wasm(name+"_wasm_names",g.output/"cargo-target/wasm32-unknown-unknown/release"/(stem+".wasm"),world,exports)
            else:
                g.record(name+"_wasm_names","NOT_RUN",detail="no successful current build")
    else:
        for name in s1_names:
            g.record(name,"NOT_RUN",detail="S0 requested")
    g.record("native_gameplay","NOT_RUN",detail="S2 requires actual engine/load/maps/receipts/effects")
    g.record("autoplay_v4_parity","NOT_RUN",detail="M11 analysis and later S3 comparative scenario runs")
    required_s1=[n for n in s1_names if n!="installed_targets"]
    s0_ok=all(g.rows[n]["status"]=="PASS" for n in s0_names)
    s1_ok=a.stage=="s1" and all(g.rows[n]["status"]=="PASS" for n in required_s1)
    report={"format":"skylyn-m10-gate-v1","created_utc":time.strftime("%Y-%m-%dT%H:%M:%SZ",time.gmtime()),
            "sdk_sha256":sha(sdk),"engine_sha256":sha(engine),"requested":a.stage,
            "s0":"PASS" if s0_ok else "FAIL",
            "s1":"PASS" if s1_ok else ("NOT_RUN" if a.stage=="s0" else
                 ("BLOCKED" if any(g.rows[n]["status"]=="BLOCKED" for n in required_s1) else "FAIL")),
            "s2":"NOT_RUN","s3":"NOT_RUN","steps":g.rows}
    with (g.output/"results.json").open("x",encoding="utf-8") as f:
        json.dump(report,f,indent=2);f.write("\n")
    print(json.dumps({k:report[k] for k in ["s0","s1","s2","s3"]}),flush=True)
    return 0 if s0_ok and (a.stage=="s0" or s1_ok) else 1

if __name__=="__main__":
    raise SystemExit(main())
