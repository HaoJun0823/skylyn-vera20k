#!/usr/bin/env python3
"""M17 S0: exact SDK/engine source checks and integrated policy guard audit.
No Rust compilation, gameplay, native effect, or autoplay-v4 parity claim.
"""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p): return (ROOT/p).read_text(encoding='utf-8')
def sha(b): return hashlib.sha256(b).hexdigest()
def require(s,terms):
    for term in terms: assert term in s,term

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--sdk',type=Path,required=True);p.add_argument('--engine',type=Path,required=True)
    a=p.parse_args()
    m=read('src/ra2/runtime/mobility.rs')
    j=read('src/ra2/runtime/mobility/joint.rs')
    g=read('src/ra2/runtime/specialist/group.rs')
    native=read('adapters/shared/host/mobility.rs')
    ng=read('adapters/shared/host/specialist/group.rs')
    h=read('adapters/shared/host.rs')
    rt=read('src/ra2/runtime.rs')
    require(j,['frame.defense()','frame.contacts_complete','frame.fighters_complete','frame.force()',
               'c.at==frame.at&&c.advance()','d.targets.contains(&(c.id,c.ty))','local.len()<4||pressing<2',
               'sea<2','f.auth.permits(u.id,Domain::Forces)','self.specialist_blocked()',
               'self.mobility_protected(f)','self.mobility.joint.filter(|f|f.at==now)'])
    require(rt,['self.refresh_joint(f)','self.mobility_step(f,operations,sink)',
                'self.mobility_observe(f,operations,sink)','mobility::Action::Recover{pad}=>(25,actor.native,pad.id.native,0,None)'])
    require(m,['const MAX_ACTIVE:usize=6','const WATCH_GAP:Tick=180','const ORPHAN_DWELL:Tick=120',
               'pub fn escape_clear','Action::Patrol{goal,post}','Action::Escort{convoy,post}','Action::Recover{pad}',
               'frame.observed_at!=f.now||f.stamp.tick!=f.now||f.own_pages==0',
               'w.at==u.at&&w.ammo==n.ammo','w.last==now&&now.saturating_sub(w.first)>=ORPHAN_DWELL',
               'state.failed_air.insert','state.visited.insert','d.departed&&n.landed',
               'n.destination==pad.id.native||n.target==pad.id.native','u.pad==Some(pad)',
               'n.capacity>0&&n.ammo==n.capacity','d.confirmed&&u.at==post','Evidence::Unknown // missing detailed manifest',
               'if !allow||state.active.len()>=MAX_ACTIVE','air>=1','sea>=2',
               't.manifest().rows()!=u.cargo','t.anchor!=Some(anchor)','t.manifest().rows()==v.cargo',
               'self.l2.holder(&Resource::Actor(u.id))','self.gateway.submit(&self.l2,&f.auth,now,p,sink)'])
    assert not re.search(r'\b(client::|vera20k_sdk::|Command::)',m+j+g)
    require(native,['const ACTORS:usize=3','const ACTIVE_REVIEW:usize=6','checked>=32','Prop::Passable_Winged',
                    'Prop::Revealed','fn air_leg_known','compatible_dock','Prop::Online','"Carryall"',
                    'm::escape_clear','air_leg_known(target.at,pad.at','m::fire_ring','"NavalTargeting"',
                    'matches!(integer(&n,"NavalTargeting",0)?,1|2)','c.seen<now&&now-c.seen<=900',
                    'let g=Post{cell:c.cell,xy:c.xy}','fn patrol_candidates','m::distance(post,v.at)>=3',
                    'ledger.own(carrier.0)','cargo_matches(me,grant,carrier','current_pad(me,convoy.anchor,false,ledger)',
                    'read_native(u,ty,unit.kind,unit.at)!=Some(unit.native)','!unit.choices.iter().any(|q|q.action==action)',
                    'if native.passengers==0{Some(vec![])}','if allow_new{'])
    # Patrol may compare raw/type to suppress already-current memories; never query memory handles.
    patrol=native.split('fn patrol_candidates(',1)[1].split('/// Avoid taking ground-director',1)[0]
    assert 'Techno(' not in patrol and 'Action::Fire' not in patrol
    require(g,['pub struct Diversion','pub diversions:Vec<Diversion>','t.travel&&t.anchor==Some(self.from)',
               'site.cargo==Some(self.manifest)&&t.manifest()==self.manifest','!f.own_types.iter().any',
               'frame.complete&&let Some(q)=frame.groups.diversions','self.l2.holder(&Resource::Actor(id)).is_none()',
               'self.seed_ferry_manifest(id,anchor,t.manifest().rows())'])
    require(ng,['!own.iter().any(|(id,ty)|id.native==old.id.native&&*ty==old.ty)',
                'mobility::anchors(assets,s.at,s.ty,true)','landing(to.at)','mobility::risk_clear(s.at,to.at,&h)',
                'mobility::best_step(s.ty,s.at,to.at,None,&h)','f.groups.diversions.push(g::Diversion'])
    require(h,['let mobility_observation=AUTONOMOUS','mobility_phase||mobility_observation',
               '&session.runtime.mobility_watch_priority(now)','&session.runtime.mobility_patrol_goals(now)',
               '&session.runtime.mobility_patrol_recent(now)','&session.runtime.sea_contacts(now)',
               'Action::Patrol{post,..}|Action::Escort{post,..}','Action::Recover{pad}=>Order::new(Command::Enter,pad.id.native,0,&units)',
               '!mobility_phase && !specialist_phase'])
    require(read('adapters/shared/host/front.rs'),['.seen_by(me)','.where_prop(Prop::Visible, Op::Eq, 1)'])
    props=set(re.findall(r'pub const (\w+): Prop = Prop\(',read('migration2/reference/sdk/src/props.rs')))
    used=set(re.findall(r'Prop::(\w+)',native+ng))
    assert used<=props,used-props
    tests={name:len(re.findall(r'#\[test\]',read('tests/'+name))) for name in ('runtime_m17.rs','runtime_m17_group.rs')}
    assert tests=={'runtime_m17.rs':16,'runtime_m17_group.rs':5},tests
    assert sha(a.sdk.read_bytes())=='394ed9b14a49e972b302f8c11f923cdd1c07d8f867e4b1ea0c9995598726b394'
    assert sha(a.engine.read_bytes())=='57921799dd2f3633ec79bf5ec007cc4eb9f3f4dd4da4023a9f8b69080ad0e6e8'
    with zipfile.ZipFile(a.sdk) as z:
        for k in ('src/props.rs','src/lib.rs','src/triggers.rs','src/sys.rs','Cargo.toml'):
            assert z.read('wasm-sdk-main/rust/vera20k-sdk/'+k)==(ROOT/'migration2/reference/sdk'/k).read_bytes(),k
    refs={
        'src/sim/ext_modules/client_reads.rs':['const SEEN_OBJECT:','object_seen_by','current sight under FogOfWar; cloaking','sensors and `Invisible=`'],
        'src/sim/ext_modules/props.rs':['"Destination" => match entity.navigation.nav_com()','Some(NavTargetRef::Object { id }) => id as i64'],
        'src/sim/ext_modules/cells.rs':['name.strip_prefix("Passable.")','"Winged" => SpeedType::Winged'],
        'src/sim/ext_modules/orders.rs':['(25, Target::Object(id), _) => C::Enter(id)','C::Enter(target) =>','MissionType::Enter'],
        'src/sim/aircraft/enter_mission.rs':['EnterNav::Building(building) = host.nav_com()','host.set_dock(Some(building))','host.dock_now()'],
        'src/sim/aircraft/airfield.rs':['CAN_LOAD ROGER','object.dock.as_slice()'],
        'src/sim/docking/airfield_reload.rs':['fn reload_visit','RadioMessage::QueryReloaded','reload_rate'],
    }
    hashes={}
    with zipfile.ZipFile(a.engine) as z:
        for path,terms in refs.items():
            b=z.read('vera20k-main/'+path);require(b.decode(),terms);hashes[path]=sha(b)
        acl=z.read('vera20k-main/src/sim/ext_modules/client_reads.rs').decode()
        seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
        assert {'Type','Owner','Cell','OnMap','Health','OnBridge'}<=seen
        assert not {'Ammo','Destination','Target','Mission','PassengerCount','Transport'}&seen
    print(json.dumps({'scope':'S0 source assertions and exact native source extraction, no compile or native run',
        'sdk_zip_sha256':sha(a.sdk.read_bytes()),'engine_zip_sha256':sha(a.engine.read_bytes()),'native_reference_file_sha256':hashes,
        'rust_mock_fixture_counts':tests,'native_properties':sorted(used),
        'new_actor_cap':3,'active_review_cap':6,'joint_target_cap':{'ships':2,'aircraft':1},
        'orphan_dwell_ticks':120,'max_sample_gap_ticks':180,'patrol_memory_ticks':900,
        'limitations':'no dock reservation or exact sortie damage; no hidden contacts; no full-route or terrain-control guarantee; S1/S2/S3 NOT_RUN'},ensure_ascii=False,indent=2))
if __name__=='__main__':main()
