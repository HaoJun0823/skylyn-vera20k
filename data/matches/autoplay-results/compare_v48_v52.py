import json, statistics as st
from pathlib import Path
from tools import autoplay_benchmark as b

man = json.loads(Path('autoplay/benchmarks/v41.json').read_text())
cases = {c['seed']: c for c in man['cases']}
def receipts(d):
    meta = json.loads((Path(d)/'run.json').read_text())
    return meta, b.load_receipts(Path(d), list(cases.values()), meta['run_id'])
m48, r48 = receipts('target/autoplay-results/v48')
m52, r52 = receipts('target/autoplay-results/v52')
seeds = sorted(s for s in r48 if s in r52)
def tot(rows, key):
    vals = [r.get(key) for r in rows if r.get(key) is not None]
    return sum(vals) if vals else None
def med(rows, key):
    vals = [r.get(key) for r in rows if r.get(key) is not None]
    return round(st.median(vals), 2) if vals else None
for label, rows in (('v48', r48), ('v52', r52)):
    rs = [rows[s] for s in seeds]
    oc = {}
    for r in rs: oc[r['outcome']] = oc.get(r['outcome'], 0) + 1
    print(label, 'n=', len(rs), oc, 'win_rate', round(oc.get('won',0)/max(1,oc.get('won',0)+oc.get('lost',0)),4))
    print('   lost_no_yard', sum(1 for r in rs if r['outcome']=='lost' and r.get('last_yards')==0),
          'median_peak_pts', med(rs,'peak_pts'), 'median_rate', med(rs,'observed_tick_rate'),
          'factory_stalled', tot(rs,'factory_handoff_stalled'),
          'front_guard', tot(rs,'front_guard_veto_reports'),
          'assault_commits', tot(rs,'assault_commits'), 'assault_ends', tot(rs,'assault_ends'),
          'assault_loss_aborts', tot(rs,'assault_loss_aborts'), 'assault_prog_aborts', tot(rs,'assault_progress_aborts'),
          'assault_max_cooldown', med(rs,'assault_max_retry_cooldown'),
          'empty_fist', tot(rs,'empty_fist_samples'), 'native_spent', med(rs,'native_spent_delta'))
tr = {}
for s in seeds:
    a, z = r48[s]['outcome'], r52[s]['outcome']
    if a != z: tr[(a,z)] = tr.get((a,z),0)+1
print('transitions', {f'{a}->{z}': n for (a,z),n in sorted(tr.items())})
won52 = [s for s in seeds if r52[s]['outcome']=='won']
won48 = [s for s in seeds if r48[s]['outcome']=='won']
print('won48 only', [s for s in won48 if s not in won52])
print('won52 only', [s for s in won52 if s not in won48])
