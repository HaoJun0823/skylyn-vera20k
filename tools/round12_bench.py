"""Paired WASM diagnostic runner. Not proof of native v4 parity."""
import argparse, hashlib, json, pathlib, re, subprocess, time
def sha(p):
    return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()
def parse(log, expected, code):
    if code is None: return "wall_timeout"
    if code != 0: return "launch_or_runtime_failure"
    bot=re.findall(r"^bot seat=1 .*?sha256=([0-9a-f]{64}) stopped=(yes|no) ",log,re.M)
    if bot != [(expected,"no")]: return "bot_evidence_failure"
    audit=re.findall(r"^bot_audit seat=1 (.*)$",log,re.M)
    required={"add_money","add_money_credits","ignore_prerequisites","instant_production","ignore_prerequisites_end","instant_production_end"}
    if len(audit)!=1: return "audit_failure"
    fields=dict(re.findall(r"(\w+)=(0x[0-9a-f]+|[0-9]+)",audit[0]))
    if not required.issubset(fields) or any(int(v,0)!=0 for v in fields.values()): return "audit_failure"
    a=re.findall(r"^computer Computer1 \(computer, bot\) defeated=(true|false)",log,re.M)
    b=re.findall(r"^computer Computer2 \(computer, Original AI\) defeated=(true|false)",log,re.M)
    if len(a)!=1 or len(b)!=1: return "terminal_evidence_failure"
    if a==["true"] and b==["false"]: return "defeat"
    if a==["false"] and b==["true"]: return "victory"
    return "unresolved"
def command(engine,assets,wasm,c,ticks):
    return [str(engine),"--ra2-dir",str(assets),"--scenario","skirmish","--map",c["map"],
            "--seed",str(c["seed"]),"--computers","2","--countries",c["local"]+","+c["opponent"],
            "--difficulty","hard","--original-ai","2","--bot","1="+str(wasm),"--ticks",str(ticks)]
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("engine","assets","candidate","reference","out"): p.add_argument("--"+k,type=pathlib.Path,required=True)
    p.add_argument("--suite",choices=["baseline120","heldout30"],default="baseline120")
    p.add_argument("--ticks",type=int,default=200000)
    p.add_argument("--timeout",type=int,default=1800)
    p.add_argument("--execute",action="store_true")
    a=p.parse_args()
    for k in ("engine","assets","candidate","reference","out"): setattr(a,k,getattr(a,k).resolve())
    cases=json.loads(pathlib.Path(__file__).with_name("round12_cases.json").read_text())[a.suite]
    if not a.execute:
        print(json.dumps([command(a.engine,a.assets,a.candidate,c,a.ticks) for c in cases],indent=2));return
    if a.ticks<=0 or a.timeout<=0 or not a.assets.is_dir(): p.error("invalid assets or limits")
    hashes={k:sha(getattr(a,k)) for k in ("engine","candidate","reference")}
    if hashes["candidate"]==hashes["reference"]: p.error("identical builds")
    a.out.mkdir(parents=True,exist_ok=False)
    (a.out/"protocol.json").write_text(json.dumps({"suite":a.suite,"cases":cases,"hashes":hashes,"ticks":a.ticks,"timeout":a.timeout,"fairness":"same sim-bench configuration; initial state equivalence requires independent verification"},indent=2))
    with (a.out/"results.jsonl").open("x") as results:
        for i,c in enumerate(cases):
            for arm in (("candidate","reference") if i%2==0 else ("reference","candidate")):
                wasm=getattr(a,arm)
                if sha(wasm)!=hashes[arm] or sha(a.engine)!=hashes["engine"]: raise RuntimeError("binary changed")
                cmd=command(a.engine,a.assets,wasm,c,a.ticks)
                start=time.monotonic();code=None
                path=a.out/f'{c["seed"]}-{arm}.log'
                with path.open("xb") as f:
                    try: code=subprocess.run(cmd,stdout=f,stderr=subprocess.STDOUT,timeout=a.timeout).returncode
                    except subprocess.TimeoutExpired: pass
                status=parse(path.read_text(errors="replace"),hashes[arm],code)
                results.write(json.dumps(dict(c,arm=arm,status=status,exit_code=code,seconds=time.monotonic()-start,command=cmd,log_sha256=sha(path)))+"\n");results.flush()
if __name__=="__main__": main()
