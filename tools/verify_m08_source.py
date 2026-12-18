"""M08 active-path/static native-contract checks, not Rust compile/runtime."""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def r(p):return (ROOT/p).read_text(encoding='utf-8')
def h(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--sdk',type=Path,required=True)
    p.add_argument('--engine',type=Path,required=True)
    args=p.parse_args()
    native=['theater','ability','expansion']
    policy={n:r('src/ra2/runtime/'+n+'.rs') for n in native}
    host={n:r('adapters/shared/host/'+n+'.rs') for n in native}
    runtime=r('src/ra2/runtime.rs');writer=r('adapters/shared/host.rs');bot=r('adapters/vera20k-bot/src/lib.rs')
    sdk=r('migration2/reference/sdk/src/lib.rs');trig=r('migration2/reference/sdk/src/triggers.rs')
    props=dict(re.findall(r'pub const (\w+): Prop = Prop\((\d+)\);',r('migration2/reference/sdk/src/props.rs')))
    used=set(re.findall(r'Prop::(\w+)','\n'.join(host.values())))
    assert used<=props.keys(),used-props.keys()
    for n in native:
        assert 'vera20k_sdk' not in policy[n] and 'client::' not in policy[n]
        assert f'pub mod {n};' in runtime and f'{n}::project(' in writer and f'{n}::admit(' in writer
        assert f'self.{n}_step(' in runtime and 'self.l2.assign(' in policy[n]
        assert 'send(me' not in host[n] and 'self.gateway.' in policy[n]
    assert 'points.and_then(|p|self.observe_force(now,p))' in r('src/ra2/l0/strategy_policy.rs')
    assert 'new_points(f.now)' in runtime and 'if f.autonomous {current_points}' in runtime
    assert 'self.cohort.iter().all' in policy['theater'] and 'frame.contacts_complete{self.alarm=None;}' in policy['theater']
    assert 'local.len()>=3' in policy['theater'] and 'reserves>=2' in policy['theater'] and 'reserves<2' in host['theater']
    assert 'm::distance(s.post,s.destination.at)<m::distance(s.actor.at,s.destination.at)' in policy['theater']
    assert 'self.theater_focus' in r('src/ra2/runtime/front/engagement.rs')
    assert 'focus!=Some((c.target,c.ty))' in r('src/ra2/runtime/front/formation.rs')
    assert 'focus!=Some((c.id,c.ty))' in r('adapters/shared/host/mobility.rs')
    assert 'Order::move_to(&units,Cell(s.post.cell.0))' in writer
    assert 'self.gateway.submit_guarded(scope' in policy['ability'] and 'p.event.is_some_and(|t|now>t)' in policy['ability']
    assert 'self.gateway.effect(scope,p.task,&order,now)' in policy['ability'] and 'self.gateway.time_out(scope)' in policy['ability']
    assert 'Order::launch_super_weapon(TypeRef(q.ty),Cell(q.target.cell.0))' in writer
    assert 'Find::super_weapons().owned_by(me)' in host['ability'] and 'Money.Amount' in host['ability']
    assert 'Prop::ControlDomains' in host['ability'] and 'b&4==4' in host['ability']
    assert 'Trigger::on(Event::SUPER_WEAPON_LAUNCHED).house(me)' in bot and 'e.house!=me.0' in bot
    assert 'Order::deploy_mcv(&units)' in writer and 'offset(p.goal,-1,-1)' in host['expansion']
    assert 'before.contains(&u.id)' in policy['expansion'] and '!present&&yard' in policy['expansion']
    assert 'Find::cells().near' in host['expansion'] and '.seen_by(me).where_prop(Prop::Ore' in host['expansion']
    assert 'empty_footprint(me,p' in host['expansion'] and 'engagement::clear_segment' in host['expansion']
    assert 'Prop::Placeable' not in host['expansion']
    assert 'self.gateway.time_out(scope)' in policy['expansion'] and 'CommandScope::Deployment(p.actor.native)' in policy['expansion']
    assert 'ground_available && !mobility_attempted' in runtime and 'mobility_attempted||specialist_attempted||theater_attempted' in runtime
    assert 'observed_ability:None' in r('adapters/vera20k-copilot/src/lib.rs')
    assert re.search(r'\bLaunchSuperWeapon\s*=\s*19\b',sdk)
    assert re.search(r'pub const SUPER_WEAPON_LAUNCHED: i32 = 1024;',trig)
    sdk_files=['Cargo.toml','src/lib.rs','src/props.rs','src/sys.rs','src/triggers.rs']
    with zipfile.ZipFile(args.sdk) as z:
        files={n:z.read('wasm-sdk-main/rust/vera20k-sdk/'+n) for n in sdk_files}
        assert all(v==(ROOT/'migration2/reference/sdk'/n).read_bytes() for n,v in files.items())
    paths=['crates/wasm-ext/abi/src/lib.rs','src/sim/ext_modules/supers.rs','src/sim/ext_modules/orders.rs',
        'src/sim/ext_state/event_types.rs','src/sim/ext_modules/triggers.rs','src/sim/ext_modules/cells.rs',
        'src/sim/mcv_deploy.rs','src/sim/world/world_spawn.rs','src/sim/world/world_spawn/mcv_deploy.rs',
        'src/sim/superweapon/paradrop.rs','src/rules/superweapon_type.rs','src/sim/ext_modules/client_reads.rs']
    with zipfile.ZipFile(args.engine) as z:
        raw={n:z.read('vera20k-main/'+n) for n in paths}
    e={n:raw[n].decode() for n in paths}
    assert 'DOMAIN_ABILITIES: i64 = 1 << 2' in e[paths[0]]
    assert '"ChargePercent" if ready => 100' in e[paths[1]] and 'granted Supers only' in e[paths[1]]
    assert '(19, Target::Cell(x, y), Some(id)) => C::LaunchSuperWeapon' in e[paths[2]]
    assert 'ModuleOffer::SuperWeaponLaunched { id, cell, house }' in e[paths[3]] and '.global(EVENT_SUPER_WEAPON_LAUNCHED)' in e[paths[3]]
    assert 'record_house.map_or(0, |index| house_ref(index as usize))' in e[paths[4]]
    assert 'Obstructed\x60 leaves out trees' in e[paths[5]] and 'is_within_build_area' in e[paths[5]]
    assert 'can_place_building_at(' in e[paths[6]] and 'can_deploy_slash_unload(' in e[paths[7]]
    assert 'if width > 2 || height > 2' in e[paths[8]] and '(x.wrapping_sub(1), y.wrapping_sub(1))' in e[paths[8]]
    assert 'Case 5, `Type=ParaDrop`' in e[paths[9]] and 'Money.Amount' in e[paths[10]]
    tests=len(re.findall(r'#\[test\]',r('tests/runtime_theater_m08.rs')))
    assert tests>=14
    print(json.dumps({'scope':'S0 static source and supplied native contract references only',
        'sdk_sha256':h(args.sdk.read_bytes()),'sdk_byte_equal_files':{k:h(v) for k,v in files.items()},
        'engine_sha256':h(args.engine.read_bytes()),'native_reference_sha256':{k:h(v) for k,v in raw.items()},
        'sdk_properties_used':sorted(used),'ability_command':19,'ability_event':1024,'abilities_domain_bit':4,
        'model_force':'current bounded ordinary land/surface navy/airport-air cohort, HP-weighted cost; missing sample is not zero',
        'relief':'positive current core alarm, exact actor, two local donor reserves, <=4 cell witnessed segment',
        'expansion':'existing spare MCV, distinct positive ore cells, fixed plot, native NW origin, exact new yard later',
        'ability':'existing Abilities grant, no-money ordinary paradrop, exact own launch event and later charge transition',
        'rust_contract_test_functions':tests,'rust_compile_and_tests':'NOT RUN: cargo unavailable','native_wasm_gameplay':'NOT RUN'},indent=2))
if __name__=='__main__':main()
