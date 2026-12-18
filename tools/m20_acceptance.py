#!/usr/bin/env python3
"""Cumulative M20 gate; native and parity runs remain opt-in external evidence."""
import argparse, hashlib, json, subprocess, sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for k in ('sdk','engine','base','output'): p.add_argument('--'+k,required=True,type=Path)
 p.add_argument('--research',type=Path)
 p.add_argument('--stage',choices=('s0','s1'),default='s0')
 p.add_argument('--offline',action='store_true')
 a=p.parse_args()
 out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
 common=['--sdk',str(a.sdk.resolve()),'--engine',str(a.engine.resolve())]
 cmd=[sys.executable,'-B','tools/m19_acceptance.py',*common,'--output',str(out/'cumulative'),'--stage',a.stage]
 if a.offline: cmd+=['--offline']
 result=subprocess.run(cmd,cwd=ROOT,check=False)
 current=[sys.executable,'-B','tools/verify_m20_source.py',*common,'--base',str(a.base.resolve()),
          '--output',str(out/'native-anchors.json')]
 if a.research:current+=['--research',str(a.research.resolve())]
 q=subprocess.run(current,cwd=ROOT,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,check=False)
 log=out/'m20.log';log.write_text(q.stdout)
 print(q.stdout,end='')
 prev=json.loads((out/'cumulative/results.json').read_text())
 report={'format':'skylyn-m20-gate-v1','s0':'PASS' if prev['s0']=='PASS' and q.returncode==0 else 'FAIL',
         's1':prev['s1'],'s2':'NOT_RUN','s3':'NOT_RUN','cumulative_steps':prev['steps'],
         'm20_source':{'status':'PASS' if q.returncode==0 else 'FAIL','exit_code':q.returncode,
                      'log_sha256':hashlib.sha256(log.read_bytes()).hexdigest()}}
 (out/'results.json').write_text(json.dumps(report,indent=2)+'\n')
 print(json.dumps({k:report[k] for k in ('s0','s1','s2','s3')}))
 return int(result.returncode!=0 or q.returncode!=0)
if __name__=='__main__':raise SystemExit(main())
