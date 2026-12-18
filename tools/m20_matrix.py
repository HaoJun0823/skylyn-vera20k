from pathlib import Path
import csv,json,collections,re,argparse
r=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description='Regenerate M20 matrix into a NEW output directory')
p.add_argument('--output',type=Path,required=True)
a=p.parse_args();out=a.output.resolve();out.mkdir(parents=True,exist_ok=False)
old=list(csv.DictReader((r/'migration2/evidence/M11-audit-matrix.csv').open(encoding='utf-8-sig')))
m={}
aliases={'B':'adapters/vera20k-bot/src/lib.rs','CP':'adapters/vera20k-copilot/src/lib.rs','HS':'adapters/shared/host.rs','R':'src/ra2/runtime.rs','H/':'adapters/shared/host/','RT/':'src/ra2/runtime/','C/':'src/core/'}
def paths(s):
 out=[]
 for part in s.split(';'):
  f,_,a=part.partition(':')
  if f in aliases:f=aliases[f]
  else:
   for k,v in aliases.items():
    if k.endswith('/') and f.startswith(k):f=v+f[len(k):];break
  p=r/f
  assert p.is_file(),(f,a)
  lines=p.read_text(encoding='utf-8-sig').splitlines()
  if a:
   # prefer definition anchor
   pat=re.compile(r'\b(?:fn|struct|enum|mod)\s+'+re.escape(a)+r'\b')
   found=[i for i,l in enumerate(lines,1) if pat.search(l)] or [i for i,l in enumerate(lines,1) if a in l]
   if not found:print('ANCHOR_MISSING',f,a);continue
   out.append(f'{f}:{found[0]} [{a}]')
  else:out.append(f'{f}:1 [module/file]')
 return '; '.join(out)
for line in (r/'migration2/M20-review.tsv').read_text().splitlines():
 id,status,ref,improvement,gap,api,priority=line.split('|')
 assert id not in m
 m[id]=(status,paths(ref),improvement,gap,api,priority)
assert set(m)=={x['id'] for x in old}
progress=collections.defaultdict(list)
for path in sorted((r/'migration2').glob('M1*progress.csv')):
 for row in csv.DictReader(path.open(encoding='utf-8-sig')):
  id=row['audit_id']; keys=[k for k in row if k.endswith('source_progress')]
  assert len(keys)==1
  progress[id].append(path.name[:3]+': '+row[keys[0]])
rows=[]
enhanced={'CTL02','CTL03','CTL04','CTL05','INF01','INF02','INF03','INF05','INF07','INF08','ECO02','ECO03','ECO05','ECO09','ECO10','BLD01','BLD03','BLD04','BLD07','PRO01','PRO02','PRO04','PRO07','BAT03','BAT04','BAT05','BAT06','BAT07','BAT12','BAT13','BAT15','BAT16','SPC01','SPC02','SPC06','SPC07','SPC12','SPC13','MOB01','MOB02','MOB04','SUP01','SUP02','SUP03','SUP04','SUP07','SUP08','OPS01','OPS02','OPS03'}
existing_only={'CTL02','BLD02','BAT17','PRO04','OPS04','OPS05'}
conditional={'CTL01','CTL03','CTL04','CTL05','INF01','INF02','INF03','INF04','INF05','INF06','INF07','INF08','ECO01','ECO02','ECO03','ECO04','ECO06','ECO07','ECO08','ECO10','BLD01','BLD03','BLD04','BLD05','BLD07','BLD08','BLD09','BLD10','BLD11','BLD12','PRO01','PRO02','PRO03','PRO05','PRO06','PRO07','PRO08','BAT01','BAT02','BAT03','BAT04','BAT05','BAT06','BAT07','BAT08','BAT09','BAT10','BAT11','BAT12','BAT13','BAT14','BAT15','BAT16','SPC01','SPC02','SPC03','SPC04','SPC05','SPC06','SPC07','SPC09','SPC10','SPC11','SPC12','SPC13','SPC14','MOB01','MOB02','MOB03','MOB04','MOB05','SUP01','SUP02','SUP03','SUP04','SUP06','SUP07','SUP08','OPS01','OPS02','OPS03'}
for x in old:
 id=x['id'];status,evidence,change,gap,api,pri=m[id]
 row=dict(id=id,group=x['group'],scope=x['scope'],feature=x['feature'],M11_status=x['status'],M20_status=status,
          original_source=x['original_source'],M20_source=evidence,
          M12_M19_progress=' / '.join(progress[id]) or '沿用M11功能/历史边界，M20复核',
          enhancement_flag=('SOURCE_DESIGN' if id in enhanced else 'NEW_NOT_COMPARABLE' if x['scope']=='new' else 'ARCHITECTURE_OR_SCOPE_REPLACEMENT' if status in ('EXCLUDED','SCOPE') else 'NOT_CLAIMED'),
          enhancement_or_replacement=change,residual=gap,
          next_work=('QUARANTINE_UNTIL_VIEW' if status=='QUARANTINED' else 'EXCLUDED' if status in ('EXCLUDED','SCOPE') or api=='NONE' else 'PROBE_OR_LOCAL_FIRST' if id in existing_only or api in ('NOW','VERIFY') else 'LOCAL_SUBSET_PLUS_UPSTREAM_PRECISION' if id in conditional or x['scope']=='new' else 'API_BLOCKED_SAFE_AUTOMATION'),
          upstream_or_local=api,priority=pri,
          S0='SOURCE_ONLY',S1='NOT_RUN',S2='NOT_RUN',S3='NOT_RUN')
 rows.append(row)
p=out/'M20-function-matrix.csv'
with p.open('w',encoding='utf-8-sig',newline='') as f:
 w=csv.DictWriter(f,fieldnames=rows[0].keys());w.writeheader();w.writerows(rows)
(out/'M20-function-matrix.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2)+'\n')
print('statuses',collections.Counter(x['M20_status'] for x in rows))
print('default',collections.Counter(x['M20_status'] for x in rows if x['scope']=='default'))
print('M11 missing now partial or core',[x['id'] for x in rows if x['scope']=='default' and x['M11_status']=='M' and x['M20_status'] in ('CORE','PART')])
print('priorities',collections.Counter(x['priority'] for x in rows if x['scope']=='default'))
print('API',collections.Counter(a for x in rows if x['scope']=='default' for a in x['upstream_or_local'].split(',')))
