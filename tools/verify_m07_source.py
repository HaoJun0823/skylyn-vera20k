"""M07 source-only sentinels. Optionally check the exact supplied SDK and engine ZIPs.
No Rust compile, native execution, ABI result or parity claim is implied."""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p): return (ROOT/p).read_text(encoding='utf-8')
def digest(data): return hashlib.sha256(data).hexdigest()
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--sdk',type=Path)
    p.add_argument('--engine',type=Path)
    args=p.parse_args()
    dom=read('src/ra2/runtime/specialist.rs')
    host=read('adapters/shared/host/specialist.rs')
    writer=read('adapters/shared/host.rs')
    bot=read('adapters/vera20k-bot/src/lib.rs')
    runtime=read('src/ra2/runtime.rs')
    mobility=read('src/ra2/runtime/mobility.rs')
    ferry=read('adapters/shared/host/mobility.rs')
    service=read('src/ra2/runtime/service.rs')
    aux=read('src/ra2/runtime/aux_production.rs')
    sdk_dir=ROOT/'migration2/reference/sdk'
    props=dict(re.findall(r'pub const (\w+): Prop = Prop\((\d+)\);',read('migration2/reference/sdk/src/props.rs')))
    used=set(re.findall(r'Prop::(\w+)',host))
    assert used<=props.keys()
    sdk=read('migration2/reference/sdk/src/lib.rs')
    events=read('migration2/reference/sdk/src/triggers.rs')
    commands={'Move':0,'UnloadPassengers':16,'CaptureBuilding':17,'Enter':25}
    event_ids={'TRANSPORT_ENTERED':1012,'TRANSPORT_EXITED':1013,'SPIED_BY':2}
    assert all(re.search(rf'\b{k}\s*=\s*{n}\b',sdk) for k,n in commands.items())
    assert all(re.search(rf'pub const {k}: i32 = {n};',events) for k,n in event_ids.items())
    assert 'vera20k_sdk' not in dom and 'client::' not in dom and 'send(me' not in host
    assert 'pub mod specialist;' in runtime and 'self.specialist_step(f,frame,sink)' in runtime
    assert 'specialist_report,specialist_attempted' in runtime and '&& !specialist_attempted' in runtime
    assert 'specialists:Option<super::specialist::Frame>' in aux
    assert 'self.l2.assign_batch(specs,&f.auth,now)' in dom and 'self.submit_order(proposal,f,sink)' in dom
    assert 'scope,p.task,&p.order,now' in dom and 'self.gateway.time_out(scope)' in dom
    assert 'self.specialist_blocked()' in mobility and 'self.blocked_specialist.contains(&id.native)' in writer
    assert 'Order::new(Command::Enter,carrier.id.native,0,&units)' in writer
    assert 'Order::new(Command::UnloadPassengers,0,0,&units)' in writer
    assert 'Order::capture_building(&units,Techno(target.raw))' in writer
    assert 'specialist::admit(' in writer and 'AUTONOMOUS&&self.combat&&who.id==id&&who.ty==t' in writer
    assert 'e.garrison||e.space!=1' in dom and 'e.value2!=0||e.value!=1' in bot
    assert 'e.at<p.sent' in dom and 'p.event_at.is_some_and(|at|at<=now)' in dom
    assert 'c.count==1&&c.passenger==Some(q.who)' in dom and '!f.own_handles.contains(&q.who.id.native)' in dom
    assert 'a.who.id!=passenger.id' in dom and 'distance(a.at,anchor.at)<=4' in dom
    assert 'self.seed_ferry_goal' in dom and 'self.clear_ferry_goal' in dom
    assert 'cargo_matches(me,grant,u,native.passengers,&cargo)' in ferry
    assert 'Trigger::on(Event::SPIED_BY).house(me)' in bot and '.where_other(Prop::Owner,Op::Eq,me.0).enqueue(SPIED)' in bot
    assert 'target.raw==building&&p.choice.who.id.native==spy' in dom
    assert 'p.confirmed&&!f.own_handles.contains' in dom and 't.hp==t.strength' in dom
    assert 't.owner!=target.owner&&t.own.is_some()&&target_live(f,*t)' in dom
    assert 'target_cooldown' in dom and 'specialist_transfer_manifest' in writer
    assert 'Prop::Visible,Op::Eq,1' in host and '.seen_by(me)' in host
    assert 'client::get(u,Prop::Visible)' not in host # Visible is a query predicate, not direct seen ACL.
    assert 'landing(anchor.at)' in host and 'engagement::clear_segment' in host
    assert 'read_actor(me,who)!=Some(*a)' in host and 'read_carrier(me,grant,who,Some(trip))==Some(*c)' in host
    assert 'self.choose_specialist(f,d)' in service and 'self.purchase(f,a,ty,cost,Product::Infantry,sink)' in service
    assert 'specialist::recruit_admit(me,ty,self.specialist_quote)' in writer and 'record(q.ty,q.cost)' in writer
    assert 'specialist_quote: None' in read('adapters/vera20k-copilot/src/lib.rs')
    tests=len(re.findall(r'#\[test\]',read('tests/runtime_specialist_m07.rs')))
    assert tests==24,tests
    results={'scope':'S0 static source/integration sentinels only','sdk_properties_used':sorted(used),
        'command_ids':commands,'event_ids':event_ids,'rust_contract_test_functions':tests,
        'transport':'one own size-1 infantry, empty verified ferry, exact transfer event plus later own state, tracked anchor and cargo, fresh passenger incarnation on exit',
        'specialists':'current objective quote and shared infantry lane; reversible staging; own capture; exact prior repair intent and later full HP; SpiedBy pair + own absence',
        'deferred':'paid repair/hospital/Grinder, garrison, IFV/open-topped/multi-load, bridge repair, C4/drain/psychic/special weapons, class-specific spy benefit, full routing and native acceptance',
        'rust_compilation':'Not Run: cargo unavailable','native_effects_and_gameplay':'Not Run'}
    if args.sdk:
        with zipfile.ZipFile(args.sdk) as z:
            files={}
            for rel in ('Cargo.toml','src/lib.rs','src/props.rs','src/triggers.rs','src/sys.rs'):
                raw=z.read('wasm-sdk-main/rust/vera20k-sdk/'+rel)
                assert raw==(sdk_dir/rel).read_bytes(),rel
                files[rel]=digest(raw)
            results['supplied_sdk']={'zip_sha256':digest(args.sdk.read_bytes()),'byte_equal_frozen_files':files}
    if args.engine:
        paths=['src/sim/ext_state/event_types.rs','src/sim/passenger.rs','src/sim/passenger/departure.rs',
            'src/sim/world/world_orders.rs','src/sim/mission/capture.rs','src/sim/spy_infiltration.rs',
            'src/sim/ext_modules/orders.rs','src/sim/ext_modules/client_reads.rs','src/sim/ext_modules/triggers.rs',
            'src/sim/trigger_runtime/module_events.rs','src/sim/ext_modules/events.rs']
        with zipfile.ZipFile(args.engine) as z:
            files={k:z.read('vera20k-main/'+k) for k in paths}
            e=files[paths[0]].decode();w=files[paths[3]].decode();o=files[paths[6]].decode()
            acl=files[paths[7]].decode();t=files[paths[8]].decode()
            assert '(EVENT_TRANSPORT_ENTERED, passenger, carrier)' in e
            assert '(EVENT_TRANSPORT_EXITED, passenger, carrier)' in e and 'value2: 0' in e and 'value2: 1' in e
            assert 'ModuleEvent::infiltration(2, building_id, infantry_id)' in w
            assert 'infiltrate_building(' in w and 'EngineerBuildingAction::Repair(true)' in w
            assert 'other: other.unwrap_or(0)' in e and 'Self::stock_object(kind, subject, Some(actor), stock)' in e
            assert '(16, ..) => C::UnloadPassengers' in o and '(17, Target::Object(id), _) => C::CaptureBuilding(id)' in o
            assert '(25, Target::Object(id), _) => C::Enter(id)' in o
            assert 'FilterSubject::Other(prop) => reader.read_in(event.other as i64, prop, view)' in t
            assert 'record_house.map_or(0, |index| house_ref(index as usize))' in t
            seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
            assert {'Type','Owner','Category','Health','Strength','Cell','OnMap','UnderConstruction'}<=seen
            results['supplied_engine']={'zip_sha256':digest(args.engine.read_bytes()),'reference_file_sha256':{k:digest(v) for k,v in files.items()},
                'native_contracts':'actual receiver codes, transport/garrison discriminator, SpiedBy post-entry source, trigger clauses, foreign seen ACL; no executable engine validation'}
    print(json.dumps(results,indent=2,ensure_ascii=False))
if __name__=='__main__': main()
