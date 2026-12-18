"""M16 static source/native-reference sentinels; not an executable Rust or engine check."""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p):return (ROOT/p).read_text(encoding="utf-8")
def digest(b):return hashlib.sha256(b).hexdigest()
def require(source, checks):
    for check in checks:assert check in source,check
def main():
    a=argparse.ArgumentParser()
    a.add_argument("--sdk",required=True,type=Path);a.add_argument("--engine",required=True,type=Path)
    args=a.parse_args()
    core=read("src/ra2/runtime/specialist/group.rs")
    host=read("adapters/shared/host/specialist/group.rs")
    specialist=read("src/ra2/runtime/specialist.rs")
    projection=read("adapters/shared/host/specialist.rs")
    writer=read("adapters/shared/host.rs")
    bot=read("adapters/vera20k-bot/src/lib.rs")
    gateway=read("src/core/gateway.rs")
    require(core,["pub const MAX:usize=3","rows.windows(2)","e.at<p.sent","e.carrier!=q.site.raw",
        "p.last_event.is_some_and(|at|at<=now)","p.events==mask","s.cargo==Some(expected)",
        "!f.own_handles.contains(&m.id.native)","a.who.id!=m.id","p.zero_seen",
        "self.gateway.effect(mode.scope(),p.task,&p.order,now)","self.gateway.time_out(mode.scope())",
        "self.l2.assign_batch(specs,&f.auth,f.now)","self.seed_ferry_manifest(id,anchor,t.manifest().rows())",
        "self.specialist_transfer_manifest()","t.manifest().len()>=usize::from(t.want)",
        "now.saturating_sub(t.started)>=240","self.specialist.groups.trips.remove(&mode)"])
    assert "vera20k_sdk" not in core and "client::" not in core
    require(host,["CanBeOccupied","MaxNumberOccupants","Occupier","GapGenerator","Bunker.Raidable","IsTrench",
        "mobility::exact_cargo","mobility::cargo_matches","Prop::TransportSpaceLeft","Prop::PassengerCount",
        "Prop::Relation,Op::Eq,Relation::Neutral as i64","Prop::Visible,Op::Eq,1","ledger.own(s.raw)",
        "perimeter_ready","target_choice(*a,t,&h)","mobility::risk_clear","landing(p.at)",
        "candidates.len()<2","s.cargo!=Some(t.manifest())","(25..=60).contains(&site.hp)"])
    assert "send(me" not in host and "client::get(u,Prop::Visible)" not in host
    require(specialist,["EnemyCapture","groups:self.groups.suspend()","self.groups=r.groups",
        "self.specialist.groups.event(e)","self.observe_groups(f,frame)","self.group_step(f,frame,sink)",
        "self.specialist.groups.interests()","CapturedSite","now.saturating_add(3600)"])
    require(projection,["TargetKind::EnemyCapture","Relation::Enemy as i64","EngineerCaptureLevel",
        "target_priority","SpyEffect.Custom","group::project(","group::admit("])
    require(writer,["Action::GroupBoard{q}","Action::GroupUnload{..}","Order::capture_building(&units,Techno(q.site.raw))",
        "Order::new(Command::Enter,q.site.raw,0,&units)","Order::new(Command::UnloadPassengers,0,0,&units)",
        "&session.runtime.group_plans()","&session.runtime.captured_sites(now)"])
    require(bot,["e.value2!=0||e.value!=1","e.value2==0&&client::get(Techno(e.other),Prop::Owner)!=Ok(me.0)",
        "garrison:e.value2==1","Trigger::on(Event::TRANSPORT_ENTERED).house(me).where_prop(Prop::Owner,Op::Eq,me.0).enqueue(ENTERED)",
        "Trigger::on(Event::TRANSPORT_EXITED).house(me).where_prop(Prop::Owner,Op::Eq,me.0).enqueue(EXITED)"])
    require(gateway,["CommandScope::SpecialistGarrison|CommandScope::SpecialistConvoy"])
    require(read("src/ra2/runtime/front/engagement.rs"),["protected.extend(self.group_sites()"])
    require(read("adapters/shared/host/front.rs"),["own.contains(&(s.id,s.ty))","client::get(u,Prop::Cell)==Ok(s.at.cell.0)","bases.push(s.at.xy)"])
    props=set(re.findall(r"pub const (\w+): Prop = Prop\(",read("migration2/reference/sdk/src/props.rs")))
    used=set(re.findall(r"Prop::(\w+)",host+projection))
    assert used<=props,used-props
    tests=len(re.findall(r"#\[test\]",read("tests/runtime_m16.rs")));assert tests==15,tests
    with zipfile.ZipFile(args.sdk) as z:
        for k in ("src/props.rs","src/lib.rs","src/triggers.rs","src/sys.rs","Cargo.toml"):
            assert z.read("wasm-sdk-main/rust/vera20k-sdk/"+k)==(ROOT/"migration2/reference/sdk"/k).read_bytes(),k
    paths={
        "src/sim/ext_state/event_types.rs":["fn garrison_entered","fn garrison_left","value2: 1","value2: 0","value: i64::from(occupants)"],
        "src/sim/ext_modules/props.rs":['"Transport" => entity','"PassengerCount" =>','"TransportSpaceLeft" =>',"role.occupants().count()"],
        "src/sim/ext_modules/client_reads.rs":["const SEEN_OBJECT:"],
        "src/sim/ext_modules/orders.rs":["(16, ..) => C::UnloadPassengers","(17, Target::Object(id), _) => C::CaptureBuilding(id)","(25, Target::Object(id), _) => C::Enter(id)"],
        "src/sim/passenger.rs":["fn add_garrison_occupant","garrison_entered(building_id, pax_id, count)","attach_garrison_occupant"],
        "src/sim/passenger/garrison_eject.rs":["garrison_left(building_id, pax_id, index as i32)","uninit_garrison_passenger_without_exit"],
        "src/sim/world/world_commands.rs":["Command::UnloadPassengers { transport_id }","A garrison's Unload is its own mission"],
        "src/sim/spy_infiltration.rs":["InfiltrationEffect::Power","InfiltrationEffect::Tech","InfiltrationEffect::Cash","InfiltrationEffect::Factory"],
        "src/rules/ruleset/general.rs":["engineer_capture_level: NativeF32Bits::ONE"],
    }
    native={}
    with zipfile.ZipFile(args.engine) as z:
        for path,checks in paths.items():
            b=z.read("vera20k-main/"+path);require(b.decode(),checks);native[path]=digest(b)
        acl=z.read("vera20k-main/src/sim/ext_modules/client_reads.rs").decode()
        seen=set(re.findall(r'"(\w+)"',re.search(r"const SEEN_OBJECT:.*?= &\[(.*?)\];",acl,re.S).group(1)))
        assert {"Type","Owner","OnMap","Cell","HealthPercent","UnderConstruction"}<=seen
        assert not {"PassengerCount","Transport","TransportSpaceLeft"}&seen
    # Public SDK includes a deck predicate, but this is not a certified hut
    # association, bridge damage transaction or bomb attachment identity.
    assert "BridgeDeck" in props and not {"Bomb","AttachedBomb","BridgeHut","BridgeDamage"}&props
    print(json.dumps({"scope":"S0 static/source extraction, no compilation/native execution",
        "sdk_zip_sha256":digest(args.sdk.read_bytes()),"engine_zip_sha256":digest(args.engine.read_bytes()),
        "reference_file_sha256":native,"sdk_properties_used":sorted(used),"rust_fixtures_authored_not_run":tests,
        "garrison":"positive current owner + exact off-map own manifest + occupant-count event; exit requires all returned fresh actor IDs",
        "convoy":"bounded sequential 2–3 initial candidate size-1 infantry/specialists, exact tracked manifest, M06 ferry goal, exact exit effects",
        "enemy_capture":"current visible enemy owner, positive capturable rule and health threshold, no deliberate damage; captured-site local defense anchor",
        "blocked":"bridge-hut damage/link, bombs, IFV, C4, construction yard pack and native effect parity remain open"},ensure_ascii=False,indent=2))
if __name__=="__main__":main()
