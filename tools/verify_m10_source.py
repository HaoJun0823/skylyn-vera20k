"""M10 source and supplied native/SDK text witnesses. Not compiler or game evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import zipfile

ROOT=Path(__file__).resolve().parents[1]
def src(p):return (ROOT/p).read_text(encoding="utf-8")
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sdk",required=True,type=Path)
    p.add_argument("--engine",required=True,type=Path)
    a=p.parse_args()
    special=src("src/ra2/runtime/specialist.rs")
    recovery=src("src/ra2/runtime/recovery.rs")
    hospital=src("src/ra2/runtime/hospital.rs")
    runtime=src("src/ra2/runtime.rs")
    sh=src("adapters/shared/host/specialist.rs")
    hh=src("adapters/shared/host/hospital.rs")
    eh=src("adapters/shared/host/expansion.rs")
    host=src("adapters/shared/host.rs")
    bot=src("adapters/vera20k-bot/src/lib.rs")
    # Same-house pending event reconciliation, no copy of old task authority.
    for word in ["p.restored=true","self.moves.clear()","self.detached_trip=r.trip","record_spy","record_transfer",
                 "p.sent.saturating_add(1200)","if !p.restored","scope,p.task,&p.order,now",
                 "raw_identity(c.who,carrier)&&own(f,c.who)","c.passenger==Some(q.who)",
                 "rebound_anchor(f,t.anchor)","self.seed_ferry_goal(fresh.carrier.id,fresh.anchor",
                 "p.confirmed&&!f.own_handles.contains","f.own_types.contains(&(a.id,a.ty))"]:
        assert word in special,word
    for word in ["self.specialist.suspend()","self.specialist.restore(suspended.specialist)",
                 "pub fn spy_event","pub fn transport_event","p.detached=true",
                 "a.task==p.task&&a.action==p.action&&a.tick==p.sent",
                 "f.native_line(scope)!=Line::Empty","a.ty==ty&&a.cell==cell&&a.ready",
                 "!p.before.contains(&a.id.native)","gateway.effect(scope,task,&action,f.now)","f.complete_after(p.sent)","j.source.id==actor"]:
        assert word in recovery,word
    assert "self.recovered.placed(scope,actor,task,action,f)" in runtime
    assert "detached_observed|=self.observe_detached_placements(f)" in runtime
    assert "self.observe_specialists(f,frame)" in runtime
    assert "specialist_observation_due()" in host and "specialist_phase||specialist_observation" in host
    assert "e.house!=me.0" in bot and "Prop::SeatHouse" in bot
    assert "s.spy_event(me.0,at,e.subject,e.other)" in bot and "s.transport_event(me.0,event)" in bot
    assert "mobility::cargo_matches(me,grant,u,1" in sh
    assert "let review_limit=if contacts.complete{n.max(36)}else{n}" in sh
    assert "if !f.complete{return f;}" in sh and "Some((1,1))" not in sh
    assert "offset(t.at,-1,0),offset(t.at,0,-1)" in sh
    for word in ["pub struct Approach","(1..=4).contains","self.leg=None","Observation::Approached",
                 "self.gateway.submit(&self.l2","Resource::Shared(format!(\"combat.post:",
                 "self.hospital.retry=now.saturating_add(15)"]:
        assert word in hospital,word
    assert "hospital::admit_approach(" in host
    assert "f.approach==Some(a)" in hh and "clear_approach(a,t,MIN_BUDGET+20_000)" in hh
    assert "patient(me,grant,q.patient)==Some((a.start,q.hp,q.strength))" in hh
    assert "Order::move_to(&units,Cell(a.q.from.cell.0))" in host
    assert "size(me,into,f,true)" in eh and "size(me,p.into,f,false)" in eh
    assert "size(me,q.into,f,false)" in eh and "if !verify_origins" in eh
    assert "empty_footprint(me,p,FLOOR)" in eh and "empty_site(me,site,None,FLOOR)" in eh
    assert "expansion-review tick=" in host and "product!=Some(Product::Maker)||client::budget_left()>=FIND_RESERVE" in host
    props=set(re.findall(r"pub const (\w+): Prop",src("migration2/reference/sdk/src/props.rs")))
    used=set(re.findall(r"Prop::(\w+)",sh+hh+eh))
    assert used<=props,used-props
    sdk_names=["Cargo.toml","src/lib.rs","src/props.rs","src/sys.rs","src/triggers.rs","src/client.rs"]
    with zipfile.ZipFile(a.sdk) as z:
        sdk={k:z.read("wasm-sdk-main/rust/vera20k-sdk/"+k) for k in sdk_names}
    assert all(v==(ROOT/"migration2/reference/sdk"/k).read_bytes() for k,v in sdk.items())
    witnesses={
        "src/sim/ext_modules/orders.rs":["fn queue_order(","C::PlaceReadyBuilding(id, rx, ry)","C::Enter(id)"],
        "src/sim/world/world_commands.rs":["production::ProductionPlacement::Building {","cell: (*rx, *ry)"],
        "src/sim/production/production_placement.rs":["sim.reveal_constructed_object_at_height(","held.entity_id(),","rx,","ry,"],
        "src/sim/ext_modules/mod.rs":['"Cell" => cell_ref(entity.position.rx(), entity.position.ry())'],
        "src/sim/ext_state/event_types.rs":["(EVENT_TRANSPORT_ENTERED, passenger, carrier)","(EVENT_TRANSPORT_EXITED, passenger, carrier)","fn infiltration","value2: 0"],
        "src/sim/ext_modules/triggers.rs":["record_house.map_or(0, |index| house_ref(index as usize))","event.house.or(house)"],
        "src/sim/trigger_runtime/module_events.rs":["value_filters_actor_house(kind)","return (admitted, actor)"],
        "src/sim/ext_modules/props.rs":['"Transport" => entity','"OnMap" =>','"PassengerCount" =>'],
        "src/sim/passenger.rs":["add_cargo_members(","Hospital=yes with Passengers=0"],
        "src/sim/docking/hospital.rs":["DepartureRoute::Hospital","exit_produced_object("],
        "src/sim/ext_modules/cells.rs":['"Obstructed" =>','"Overlay" => match overlay()'],
    }
    with zipfile.ZipFile(a.engine) as z:
        native={p:z.read("vera20k-main/"+p) for p in witnesses}
    for path,items in witnesses.items():
        for item in items:assert item in native[path].decode(),(path,item)
    tests=re.findall(r"#\[test\]\s*fn\s+(\w+)",src("tests/runtime_m10.rs"))
    assert len(tests)==11
    print(json.dumps({"scope":"S0 source assertions and supplied SDK/native text; no executable proof",
        "sdk_sha256":sha(a.sdk.read_bytes()),"engine_sha256":sha(a.engine.read_bytes()),
        "sdk_byte_equal_files":{k:sha(v) for k,v in sdk.items()},
        "native_reference_sha256":{k:sha(v) for k,v in native.items()},
        "native_text_witnesses":witnesses,"sdk_properties_used":sorted(used),
        "tests_authored_not_executed":tests,
        "actual_s1_status":"see m10_acceptance results; this checker cannot run Rust or WASM",
        "s2_s3":"NOT RUN"},indent=2))
if __name__=="__main__":main()
