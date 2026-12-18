#!/usr/bin/env python3
"""M20 source-level audit: verify provenance, native contract anchors and quarantine.
No inference of Rust build, WASM load, native effects or competitive parity.
"""
from pathlib import Path
import argparse, collections, csv, hashlib, json, re, zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE = 'adc4b77e53a982f8728d2ae94821432676b053c051497b0ce4471cd26eced853'
SDK = '394ed9b14a49e972b302f8c11f923cdd1c07d8f867e4b1ea0c9995598726b394'
ENGINE = '57921799dd2f3633ec79bf5ec007cc4eb9f3f4dd4da4023a9f8b69080ad0e6e8'
RESEARCH = '13cac6791b0e1e3a01b93fdc513cfd94186d01a2ebe63705a6cf655c2c4c0ce6'
def sha(data): return hashlib.sha256(data).hexdigest()

def read_zip(z, suffix):
    files = [n for n in z.namelist() if n == suffix or n.endswith('/'+suffix)]
    assert len(files) == 1, (suffix, files)
    return z.read(files[0])

def evidence(data, filename, marker):
    lines = data.decode('utf-8-sig').splitlines()
    hits = [i for i, l in enumerate(lines, 1) if marker in l]
    assert hits, (filename, marker)
    return {'path': filename, 'sha256': sha(data), 'line': hits[0], 'snippet': lines[hits[0]-1].strip()}

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    for k in ('engine','sdk','base'): ap.add_argument('--'+k, type=Path, required=True)
    ap.add_argument('--research', type=Path, help='optional original research file')
    ap.add_argument('--output', type=Path, help='write verified evidence (new path only)')
    a=ap.parse_args()
    for p,h in [(a.engine,ENGINE),(a.sdk,SDK),(a.base,BASE)]:
        assert sha(p.read_bytes())==h, p
    if a.research: assert sha(a.research.read_bytes())==RESEARCH

    mdir=ROOT/'migration2'
    old=list(csv.DictReader((mdir/'evidence/M11-audit-matrix.csv').open(encoding='utf-8-sig')))
    new=list(csv.DictReader((mdir/'M20-function-matrix.csv').open(encoding='utf-8-sig')))
    assert len(old)==len(new)==103
    assert len({x['id'] for x in new})==103
    assert [x['id'] for x in old]==[x['id'] for x in new]
    assert len(json.loads((mdir/'M20-function-matrix.json').read_text()))==103
    issue=(mdir/'M20-issue-6400.md').read_text()
    keys={'VIEW','RECEIPT','COMBAT','PATH','PROD','LINEAGE','SUPER','ECON','PROJECTILE','RULES','SNAPSHOT','STATUS','PLACEMENT','SERVICE','MANIFEST','MAP'}
    for k in keys: assert k in issue, k
    for x,y in zip(old,new):
        assert (x['scope'],x['feature'],x['status'],x['original_source'])==(y['scope'],y['feature'],y['M11_status'],y['original_source'])
        assert all(y[k] for k in ('M20_status','M20_source','residual','next_work','priority','enhancement_flag'))
        assert all(y[s]=='NOT_RUN' for s in ('S1','S2','S3'))
        assert set(y['upstream_or_local'].split(',')) <= keys|{'NOW','VERIFY','NONE'}
        for anchor in y['M20_source'].split('; '):
            m=re.fullmatch(r'(.+):(\d+) \[(.+)\]',anchor)
            assert m, anchor
            path,line,label=m.groups()
            lines=(ROOT/path).read_text(encoding='utf-8-sig').splitlines()
            assert 1<=int(line)<=len(lines),anchor
            if label!='module/file': assert label in lines[int(line)-1],anchor
    default=[x for x in new if x['scope']=='default']
    counts=collections.Counter(x['M20_status'] for x in default)
    assert counts=={'CORE':14,'PART':63,'MISSING':11,'QUARANTINED':2,'BENCH':1,'SCOPE':1}, counts
    assert {x['id'] for x in default if x['M20_status']=='QUARANTINED'}=={'ECO05','ECO09'}
    assert sum(x['M11_status']=='M' and x['M20_status'] in ('CORE','PART') for x in default)==16
    assert sum(x['enhancement_flag']=='SOURCE_DESIGN' for x in default)==50
    # Historical archive and every previously delivered file remain byte-identical
    # except the explicit seven-file production/probe patch.
    changed=[]
    allow={'adapters/shared/host.rs','adapters/shared/host/service.rs','adapters/shared/host/mobility.rs',
           'adapters/shared/host/long_game.rs','adapters/shared/host/economy_ops.rs',
           'adapters/shared/host/expansion.rs','adapters/vera20k-bot/src/probe.rs'}
    with zipfile.ZipFile(a.base) as z:
        assert z.testzip() is None
        names={n for n in z.namelist() if not n.endswith('/')}
        assert len(names)==3985
        for n in names:
            assert (ROOT/n).is_file(),n
            if (ROOT/n).read_bytes()!=z.read(n): changed.append(n)
        assert set(changed)==allow,changed

    def guarded(rel, definition, expected):
        s=(ROOT/rel).read_text()
        start=s.index(definition)
        begin=s.index('{',start)
        first=s[begin+1:].lstrip()
        assert first.startswith(f'if !native_mineral_view_available() {{ return {expected}; }}'),(rel,definition)
    guardlist=[('service','fn reachable(','false'),('service','fn ore_evidence(','None'),
        ('mobility','fn regional_ore(','None'),('long_game','fn panel(','None'),
        ('economy_ops','fn stalled(','false'),('expansion','fn ore_site(','None'),
        ('expansion','fn project(','None'),('expansion','fn admit(','false'),
        ('expansion','fn recruit(','None'),('expansion','fn recruit_admit(','false')]
    for f,definition,expected in guardlist:
        guarded('adapters/shared/host/'+f+'.rs',definition,expected)
    host=(ROOT/'adapters/shared/host.rs').read_text()
    assert re.search(r'fn native_mineral_view_available\(\) -> bool\s*\{\s*!AUTONOMOUS\s*\}',host)
    service=(ROOT/'adapters/shared/host/service.rs').read_text()
    assert service.index('d.working.push') < service.index('if !plan_economy || !native_mineral_view_available()') < service.index('.near(from, 24 * 256)')
    assert 'Some(d)' in service
    probe=(ROOT/'adapters/vera20k-bot/src/probe.rs').read_text()
    assert 'm20 viewpoint own_cell' in probe and 'Find::cells().within(point, 1, 1).seen_by(seat)' in probe
    assert 'client::get(Techno(shooter), Prop::Cell)' in probe
    assert 'client::get(point, Prop::Revealed)' in probe

    native=[
      ('VIEW','src/sim/ext_modules/mod.rs','gate: None,'),
      ('VIEW','src/sim/ext_modules/mod.rs','self.reader().read(reference, prop)'),
      ('VIEW','src/sim/ext_modules/mod.rs','self.reader().find(query, cap)'),
      ('VIEW','src/sim/ext_modules/mod.rs','self.read_in(reference, prop, View::default())'),
      ('VIEW','src/sim/ext_modules/props.rs','let index = view.house.ok_or(Status::Unsupported)?;'),
      ('VIEW','src/sim/ext_modules/cells.rs','shows_objects_to(house, x, y, false, Some(terrain))'),
      ('VIEW','src/sim/ext_modules/client_reads.rs','sim.effective_fog_of_war(Some(viewer))'),
      ('VIEW','src/sim/ext_modules/client_reads.rs','gate: Some(view),'),
      ('VIEW','src/sim/ext_modules/client_reads.rs','("Owner", _) => (house_ref(house), Status::Ok)'),
      ('COMBAT','src/sim/ext_modules/props.rs','let Some(shooter) = view.object else'),
      ('COMBAT','src/sim/ext_modules/props.rs','"TargetInRange" | "CanFireAtTarget" =>'),
      ('PATH','crates/wasm-ext/abi/src/decide.rs','PathFound'),
      ('PATH','src/sim/ext_modules/cells.rs','"Obstructed" =>'),
      ('RECEIPT','crates/wasm-ext/abi/src/lib.rs','pub struct Order {'),
      ('RECEIPT','src/sim/ext_modules/orders.rs','value2'),
      ('RECEIPT','src/sim/ext_modules/orders.rs','receiver names'),
      ('PROD','src/sim/ext_modules/props.rs','FactoryRegistry::owner_view'),
      ('LINEAGE','src/sim/ext_modules/events.rs','before the unit\'s UnInit'),
      ('LINEAGE','src/sim/ext_modules/events.rs','before the building\'s UnInit'),
      ('LINEAGE','src/sim/ext_modules/events.rs','Birth\x60 is not raised'),
      ('SUPER','src/sim/ext_modules/supers.rs','"ChargePercent" if ready'),
      ('SUPER','src/sim/superweapon/two_stage.rs','next_paid_super_weapon_selection'),
      ('ECON','src/sim/ext_modules/cells.rs','"Ore" =>'),
      ('PROJECTILE','src/sim/ext_modules/client_reads.rs','const SEEN_PROJECTILE'),
      ('RULES','src/sim/ext_modules/mod.rs','fn rules_get('),
      ('SNAPSHOT','src/sim/ext_modules/cells.rs','A later page starts at its key'),
      ('STATUS','src/sim/ext_modules/props.rs','"Parasite" =>'),
      ('PLACEMENT','src/sim/ext_modules/cells.rs','fn placeable('),
      ('SERVICE','src/sim/ext_modules/orders.rs','(14, ..) => C::ToggleRepair'),
      ('MANIFEST','src/sim/ext_modules/orders.rs','EjectBunker\x60 answers \x60Unsupported'),
      ('MANIFEST','src/sim/ext_modules/props.rs','"PassengerCount" =>'),
      ('MAP','src/sim/ext_modules/cells.rs','"Overlay" =>'),
      ('MAP','src/sim/ext_modules/events.rs','A repair raises nothing'),
      ('EXISTING','src/sim/ext_modules/orders.rs','(5, Target::Cell(x, y), _) => C::GuardArea(x, y)')]
    facts=[]
    with zipfile.ZipFile(a.engine) as z:
        for k,p,marker in native:
            facts.append({'contract':k,**evidence(read_zip(z,p),p,marker)})
    sdk_refs=[('VIEW','lib.rs','without automatically hiding fogged objects'),
              ('VIEW','lib.rs','pub fn seen_by(mut self, house: House)'),
              ('VIEW','lib.rs','pub fn get(reference: impl Ref, prop: Prop)'),
              ('RECEIPT','lib.rs','pub struct Order<'),
              ('RECEIPT','sys.rs','pub struct EventRecord'),
              ('SNAPSHOT','lib.rs','pub fn get_many('),
              ('SNAPSHOT','client.rs','pub fn get_many('),
              ('LINEAGE','triggers.rs','BirthEvent {'),
              ('MANIFEST','triggers.rs','TransportEnteredEvent {'),
              ('STATUS','triggers.rs','HouseTransferredEvent {'),
              ('SUPER','triggers.rs','SuperWeaponLaunchedEvent {'),
              ('SERVICE','lib.rs','ToggleRepair = 14'),
              ('EXISTING','lib.rs','Guard = 5')]
    for k,p,marker in sdk_refs:
        data=(mdir/'reference/sdk/src'/p).read_bytes()
        facts.append({'contract':k,**evidence(data,'migration2/reference/sdk/src/'+p,marker)})
    # Confirm actual SDK property surface from the pinned source, not inference from a missing string in one adapter.
    props=(mdir/'reference/sdk/src/props.rs').read_text()
    for prop in ('Ore','Overlay','Engage','Revealed','Transport','PassengerCount','BridgeDeck','CanFireAtTarget','WeaponReady','Money','Factory_Vehicle_Ready'):
        assert re.search(r'pub const '+prop+r': Prop',props),prop
    for prop in ('Repairing','ControlSource','SnapshotGeneration','PrimaryFactory','GrossIncome','CurrentVisible'):
        assert not re.search(r'pub const '+prop+r': Prop',props),prop
    original=ROOT/'legacy/vera20k/src/sim/strategy/assist/mod.rs'
    facts.append({'contract':'BASELINE',**evidence(original.read_bytes(),str(original.relative_to(ROOT)),'honest: std::env::var("AUTOPLAY_HONEST").map_or(true')})
    result={'round':'M20','level':'S0 source-only','base_sha256':BASE,'sdk_archive_sha256':SDK,
            'engine_archive_sha256':ENGINE,'research_sha256':RESEARCH,'research_checked':a.research is not None,
            'default_counts':counts,'matrix_rows':len(new),'changed_source_files':sorted(changed),
            'contract_anchors':facts,'s1':'NOT_RUN','s2':'NOT_RUN','s3':'NOT_RUN'}
    if a.output:
        with a.output.open('x',encoding='utf-8') as f: json.dump(result,f,ensure_ascii=False,indent=2);f.write('\n')
    print('M20 matrix: 103/103 IDs, source anchors and baseline checked; counts:',dict(counts))
    print('M20 provenance: all 3985 baseline files retained, 7 authorized changed paths, 10 guard entrypoints + district gate')
    print('M20 native/SDK/legacy source anchors:',len(facts))
    print('S0 PASS; S1/S2/S3 NOT_RUN')
if __name__=='__main__': main()
