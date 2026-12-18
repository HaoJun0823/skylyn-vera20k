#!/usr/bin/env python3
"""Resolve M11's manually reviewed capability ledger to reproducible source pointers.
Passing validates the citations, schema, and coverage registers, not gameplay equivalence.
"""
import csv, json, re, hashlib, collections, argparse
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
A=ROOT/'legacy/vera20k/src/sim/strategy/assist'
ALIASES={'A/':'legacy/vera20k/src/sim/strategy/assist/','C/':'legacy/vera20k/src/sim/control/','O/':'legacy/vera20k/','V/':'legacy/vera20k/autoplay/src/','R/':'src/ra2/runtime/','RA/':'src/ra2/','L/':'src/ra2/l0/','CORE/':'src/core/','H/':'adapters/shared/host/','S/':'migration2/','B':'adapters/vera20k-bot/src/lib.rs','CP':'adapters/vera20k-copilot/src/lib.rs','H':'adapters/shared/host.rs','RT':'src/ra2/runtime.rs'}
LABEL={'E':'等价已实现','I':'增强/改进','P':'部分实现','M':'尚未实现','D':'明确放弃','U':'未能判定','N':'新增或非默认（不计默认分母）'}
def resolve(ref):
    path,needle=ref.split('@',1)
    p=next((v+path[len(k):] if k.endswith('/') else v for k,v in ALIASES.items() if (path.startswith(k) if k.endswith('/') else path==k)), path)
    f=ROOT/p
    if not f.is_file():raise ValueError('not a file: '+p)
    lines=f.read_text(encoding='utf-8').splitlines()
    hits=[i for i,line in enumerate(lines,1) if needle in line] if needle else [next((i for i,l in enumerate(lines,1) if l.strip()),1)]
    if not hits:raise ValueError('anchor not found: '+p+' @ '+needle)
    return {'path':p,'line':hits[0],'anchor':needle,'text':lines[hits[0]-1].strip()[:300],
        'matches':len(hits),'sha256':hashlib.sha256(f.read_bytes()).hexdigest()}
def refs(s):
    return [] if s=='-' else [resolve(ref) for ref in s.split(';')]
def main():
    ap=argparse.ArgumentParser();ap.add_argument('--write',action='store_true');args=ap.parse_args()
    with (ROOT/'migration2/M11-audit-source.tsv').open(encoding='utf-8',newline='') as f: raw=list(csv.DictReader(f,delimiter='|'))
    errors=[]; rows=[]
    ids=set()
    for row in raw:
        try:
            assert None not in row and all(v is not None and v for v in row.values()),'invalid fields'
            assert row['id'] not in ids;ids.add(row['id'])
            assert row['status'] in LABEL
            assert (row['scope']=='default') == (row['status']!='N')
            assert row['priority'] in ('P0','P1','P2')
            original=refs(row['original_ref']);active=refs(row['active_ref'])
            assert original or row['scope']=='new'
            assert active
            rows.append(dict(row,original_evidence=original,current_evidence=active,classification=LABEL[row['status']],
                S0='REVIEWED_SOURCE',S1='BLOCKED',S2='NOT_RUN',S3='NOT_RUN'))
        except (AssertionError,ValueError,OSError) as e:errors.append(f"{row.get('id')}: {e}")
    if errors:
        print('\n'.join(errors));raise SystemExit(1)
    assert len(rows)==len(raw)
    print('rows',len(rows),'original/default',sum(r['scope']=='default' for r in rows))
    print('default status',dict(collections.Counter(r['status'] for r in rows if r['scope']=='default')))
    print('default priority',dict(collections.Counter(r['priority'] for r in rows if r['scope']=='default')))
    print('nondefault',dict(collections.Counter(r['scope'] for r in rows if r['scope']!='default')))
    if not args.write:return
    out=ROOT/'migration2/evidence'
    def writecsv(path,rows):
        with path.open('w',encoding='utf-8-sig',newline='') as f:
            w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
    matrix=[]
    for r in rows:
        flat={k:v for k,v in r.items() if k not in ('original_evidence','current_evidence','original_ref','active_ref')}
        for label,key in [('original_source','original_evidence'),('current_source','current_evidence')]:
            flat[label]='; '.join(f"{x['path']}:{x['line']} [{x['anchor'] or 'module start'}]" for x in r[key])
        matrix.append(flat)
    writecsv(out/'M11-audit-matrix.csv',matrix)
    (out/'M11-audit-matrix.json').write_text(json.dumps({'scope':'archived default AssistBrain, source-only capability-level review; other rows excluded from denominator',
        'labels':LABEL,'rows':rows},ensure_ascii=False,indent=2)+'\n')
    index=[]
    for f in sorted(A.rglob('*.rs')):
        relative=f.relative_to(ROOT).as_posix()
        ids=[r['id'] for r in rows if any(e['path']==relative for e in r['original_evidence'])]
        text=f.read_text()
        index.append(dict(path=relative,lines=len(text.splitlines()),sha256=hashlib.sha256(f.read_bytes()).hexdigest(),
             capability_ids=';'.join(ids),coverage='direct evidence' if ids else 'supporting module; indexed, no dedicated row'))
    writecsv(out/'M11-assist-module-index.csv',index)
    print('modules',len(index),'direct',sum(bool(x['capability_ids']) for x in index))
    # List every syntactic module-qualified call in the think body; not a complete transitive call graph.
    f=A/'mod.rs'; lines=f.read_text().splitlines()
    start=next(i for i,l in enumerate(lines) if 'fn think(' in l)
    end=next((i for i in range(start+1,len(lines)) if re.match(r'^    fn |^    pub\(super\) fn |^    pub fn ', lines[i])),len(lines))
    callsites=[]
    for i,l in enumerate(lines[start:end],start+1):
        for m in re.finditer(r'\b([a-z][a-z_]*(?:::[a-zA-Z_]\w*)+)\s*\(',l):
            name=m.group(1); top=name.split('::')[0]
            module=(A/(top+'.rs')).relative_to(ROOT).as_posix()
            ids=[r['id'] for r in rows if any(e['path']==module for e in r['original_evidence'])]
            callsites.append({'line':i,'call':name,'module_candidate':module if (ROOT/module).is_file() else '', 'module_capability_ids':';'.join(ids),'text':l.strip()})
    if callsites:writecsv(out/'M11-think-callsites.csv',callsites)
    print('think candidate callsites',len(callsites),'function interval',start+1,end)
if __name__=='__main__':main()
