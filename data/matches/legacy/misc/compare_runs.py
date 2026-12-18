import json, statistics as st, sys
from pathlib import Path
from tools import autoplay_benchmark as b

man = json.loads(Path('autoplay/benchmarks/v41.json').read_text())
cases = {c['seed']: c for c in man['cases']}

def receipts(d):
    meta = json.loads((Path(d) / 'run.json').read_text())
    return meta, b.load_receipts(Path(d), list(cases.values()), meta['run_id'])

def tot(rows, key):
    vals = [r.get(key) for r in rows if r.get(key) is not None]
    return sum(vals) if vals else None

def med(rows, key):
    vals = [r.get(key) for r in rows if r.get(key) is not None]
    return round(st.median(vals), 2) if vals else None

DEFAULT = (('v48', 'target/autoplay-results/v48'), ('v52', 'target/autoplay-results/v52'),
           ('v55', 'target/autoplay-results/v55'))
pairs = list(zip(sys.argv[1::2], sys.argv[2::2])) if len(sys.argv) > 2 else DEFAULT
runs = {label: receipts(d) for label, d in pairs}
seeds = sorted(set.intersection(*(set(r[1]) for r in runs.values())))
print('paired seeds', len(seeds))
for label, (meta, rows) in runs.items():
    rs = [rows[s] for s in seeds]
    oc = {}
    for r in rs:
        oc[r['outcome']] = oc.get(r['outcome'], 0) + 1
    decided = oc.get('won', 0) + oc.get('lost', 0)
    print(f"{label}: {meta['binary_sha256'][:12]} won={oc.get('won',0)} lost={oc.get('lost',0)} "
          f"timeout={oc.get('timeout',0)} wallclock={oc.get('wallclock',0)} "
          f"early={sum(1 for r in rs if r['outcome']=='lost' and r['tick']<30000)} "
          f"win_rate={round(oc.get('won',0)/decided, 4) if decided else None}")
    print(f"   lost_no_yard={sum(1 for r in rs if r['outcome']=='lost' and r.get('last_yards')==0)} "
          f"median_peak_pts={med(rs,'peak_pts')} median_rate={med(rs,'observed_tick_rate')} "
          f"factory_stalled={tot(rs,'factory_handoff_stalled')} front_guard={tot(rs,'front_guard_veto_reports')} "
          f"assault_commits={tot(rs,'assault_commits')} assault_ends={tot(rs,'assault_ends')} "
          f"empty_fist={tot(rs,'empty_fist_samples')} native_spent={med(rs,'native_spent_delta')}")
labels = list(runs)
for a, z in zip(labels, labels[1:]):
    ra, rz = runs[a][1], runs[z][1]
    tr = {}
    for s in seeds:
        x, y = ra[s]['outcome'], rz[s]['outcome']
        if x != y:
            tr[(x, y)] = tr.get((x, y), 0) + 1
    print(f"{a}->{z} transitions", {f'{x}->{y}': n for (x, y), n in sorted(tr.items())})
