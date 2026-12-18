"""M09 static integration / actual supplied native-source witnesses, not compilation."""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def r(p):return (ROOT/p).read_text(encoding="utf-8")
def h(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--sdk",type=Path,required=True)
    p.add_argument("--engine",type=Path,required=True)
    args=p.parse_args()
    policy={n:r("src/ra2/runtime/"+n+".rs") for n in ["hospital","ability","expansion","recovery","service","reinforce"]}
    host={n:r("adapters/shared/host/"+n+".rs") for n in ["hospital","ability","expansion","reinforce","composition"]}
    runtime=r("src/ra2/runtime.rs")
    writer=r("adapters/shared/host.rs")
    bot=r("adapters/vera20k-bot/src/lib.rs")
    copilot=r("adapters/vera20k-copilot/src/lib.rs")
    gateway=r("src/core/gateway.rs")
    attrs=set(re.findall(r"pub const (\w+): Prop",r("migration2/reference/sdk/src/props.rs")))
    used=set(re.findall(r"Prop::(\w+)","\n".join(host.values())))
    assert used<=attrs,used-attrs
    for n in ("hospital","ability","expansion"):
        assert "vera20k_sdk" not in policy[n] and "client::" not in policy[n]
        assert "send(me" not in host[n] and "pub mod "+n+";" in runtime
        assert f"self.{n}_step(" in runtime and f"{n}::project(" in writer and f"{n}::admit(" in writer
    assert "Self::Miner | Self::Armor | Self::Maker => Vehicle" in policy["reinforce"]
    assert "Self::Miner | Self::Armor | Self::Maker => 3" in policy["reinforce"]
    assert "Self::Miner | Self::Armor | Self::Maker => Item::Weapons" in policy["reinforce"]
    assert "makers.push((raw,cost,into));continue;" in host["reinforce"]
    assert "native_products.push((ty,Product::Maker))" in host["reinforce"]
    assert "Product::Maker" in host["composition"] and "Product::Maker.producer(f)" in policy["expansion"]
    assert "free.saturating_sub(q.cost)<7000" in policy["expansion"]
    assert "self.purchase(f,source,q.ty,q.cost,Product::Maker,sink)" in policy["service"]
    assert policy["service"].index("self.purchase(f,a,ty,cost,kind,sink)")<policy["service"].index("self.choose_maker(f,d)")
    assert "self.expansion_ordered(q,f)" in policy["service"] and "self.observe_recruit(f)" in runtime
    assert "expansion::recruit_admit(" in writer and "Some(Product::Maker)=>self.reserve.map(|r|r.saturating_add(7000))" in writer
    assert "expansion_recruit:None" in copilot
    assert "Prop::Overlay" in host["expansion"] and "grid.insert((dx,dy),(ob,overlay))" in host["expansion"]
    assert "offset(p.goal,-1,-1)" in host["expansion"] and "Prop::Placeable" not in host["expansion"]
    assert "!d.before.iter().any(|old|old.native==u.id.native)" in policy["expansion"]
    for n in ["expansion","hospital","ability"]:
        assert f"self.{n}.suspend()" in policy["recovery"] and f"self.{n}.restore(suspended.{n})" in policy["recovery"]
        assert "restored" in policy[n] and "if !p.restored" in policy[n] if n!="expansion" else "if !d.restored" in policy[n]
    assert "self.service.detached_deliveries()" in policy["recovery"]
    assert "a.task==d.task&&a.action==d.action&&a.tick==d.sent" in policy["recovery"]
    assert "!before.contains(&id.native)" in policy["recovery"] and "f.unique_delivery(d.ty,&d.before,d.sent)" in policy["recovery"] and "new.next().is_none()||new.next().is_some()" in policy["recovery"]
    assert "f.native_line(scope)!=Line::Empty" in policy["recovery"] and "gateway.effect(scope,d.task,&d.action,f.now)" in policy["recovery"]
    assert "HospitalService" in gateway and "Order::new(Command::Enter,q.facility.id.native,0,&units)" in writer
    assert "p.inside&&patient.native==q.patient.id.native" in policy["hospital"] and "hp==strength&&strength==q.strength" in policy["hospital"]
    assert "carrier==b.0&&count==1" in host["hospital"] and "carrier==NO_HANDLE&&count==0" in host["hospital"]
    assert "Units.UseRepairCost" in host["hospital"] and "Grinding" in host["hospital"]
    assert "observed_hospital:None" in copilot
    assert "CommandScope::HospitalService" in r("src/ra2/runtime/specialist.rs")
    assert "Kind::Recon" in policy["ability"] and "self.target==self.threat.at" in policy["ability"]
    assert "SpyCameraWeapon" in host["ability"] and "SpyPlane.Mission" in host["ability"]
    assert "Prop::Revealed" in host["ability"] and "recon_target(me,q)" in host["ability"]
    assert "p.event.is_some_and(|t|now>t)" in policy["ability"] and "self.gateway.effect(scope,p.task,&order,now)" in policy["ability"]
    assert "st.suspended.get_mut(&me.0)" in bot and "s.ability_event(me.0,at,e.id,e.cell)" in bot
    sdk_files=["Cargo.toml","src/lib.rs","src/props.rs","src/sys.rs","src/triggers.rs"]
    with zipfile.ZipFile(args.sdk) as z:
        files={n:z.read("wasm-sdk-main/rust/vera20k-sdk/"+n) for n in sdk_files}
    assert all(v==(ROOT/"migration2/reference/sdk"/n).read_bytes() for n,v in files.items())
    paths=["src/sim/ext_modules/client_reads.rs","src/sim/ext_modules/cells.rs","src/sim/ext_modules/props.rs",
           "src/sim/ext_modules/orders.rs","src/sim/mcv_deploy.rs","src/sim/world/world_spawn/mcv_deploy.rs",
           "src/sim/passenger.rs","src/sim/passenger/departure.rs","src/sim/docking/hospital.rs","src/sim/radio/receive.rs",
           "src/sim/production/production_repair.rs","src/sim/superweapon/spy_plane.rs",
           "src/sim/aircraft/spyplane_mission.rs","src/sim/superweapon/spy_plane_tests.rs"]
    with zipfile.ZipFile(args.engine) as z:
        native={n:z.read("vera20k-main/"+n) for n in paths}
    d={n:native[n].decode() for n in native}
    witnesses={
        paths[0]:["rules_ini","client_rules_get"],
        paths[1]:['"Overlay" => match overlay()', '"Obstructed" =>'],
        paths[2]:['"Transport" => entity',"inside_transport_id()",'"PassengerCount" =>','"OnMap" =>','"Ammo" => i64::from(object.ammo)'],
        paths[3]:["at a `Grinding=` building","the Enter mission"],
        paths[4]:["can_place_building_at("],
        paths[5]:["if width > 2 || height > 2","(x.wrapping_sub(1), y.wrapping_sub(1))"],
        paths[6]:["Hospital=yes with Passengers=0","A building's cargo shares VERA's carrier relation","add_cargo_members("],
        paths[7]:["DepartureRoute::Hospital","inside_transport_id()"],
        paths[8]:["RadioMessage::RepairTick","DepartureRoute::Hospital","exit_produced_object("],
        paths[9]:["phobos_units_use_repair_cost","custom_use_cost.unwrap_or(!infantry)"],
        paths[10]:["BuildingClass+0x6E8","toggle_repair"],
        paths[11]:['SPY_PLANE: &str = "SPYP"',"lists.infantry.len() != lists.counts.len()","SpyPlane.Mission"],
        paths[12]:["weapon's `Damage=` as the radius","refresh_object_sight(","MissionType::SpyplaneOverfly"],
        paths[13]:["Primary=SpyCameraWeapon","It never fires the camera weapon."],
    }
    for path,rows in witnesses.items():
        for needle in rows:assert needle in d[path],(path,needle)
    test_names=re.findall(r"#\[test\]\s*fn\s+(\w+)",r("tests/runtime_m09.rs"))
    assert len(test_names)>=11
    print(json.dumps({"scope":"S0 source assertions + original native text evidence; no executable validation",
        "sdk_sha256":h(args.sdk.read_bytes()),"engine_sha256":h(args.engine.read_bytes()),
        "sdk_byte_equal_files":{k:h(v) for k,v in files.items()},
        "native_reference_sha256":{k:h(v) for k,v in native.items()},
        "native_text_witnesses":witnesses,"sdk_properties_used":sorted(used),
        "actual_writer":"shared Port only; Copilot new quotes disabled",
        "tests_authored_not_executed":test_names,"rust_compile_and_tests":"NOT RUN: cargo not found",
        "wasm_and_gameplay":"NOT RUN"},indent=2))
if __name__=="__main__":main()
