"""M06 source sentinels. No Rust/native execution is implied."""
from pathlib import Path
import json,re

ROOT=Path(__file__).resolve().parents[1]
def read(p):return (ROOT/p).read_text(encoding="utf-8")
def main():
    domain=read("src/ra2/runtime/mobility.rs")
    native=read("adapters/shared/host/mobility.rs")
    host=read("adapters/shared/host.rs")
    front=read("adapters/shared/host/front.rs")
    runtime=read("src/ra2/runtime.rs")
    aux=read("src/ra2/runtime/aux_production.rs")
    sdk=read("migration2/reference/sdk/src/props.rs")
    acl=read("legacy/vera20k/src/sim/ext_modules/client_reads.rs")
    props=dict(re.findall(r"pub const (\w+): Prop = Prop\((\d+)\);",sdk))
    seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
    # t is the visible enemy in admit only (mode uses a TypeRef).
    enemy_reads=set(re.findall(r"client::get\((?:Techno\(c.id\)|t),\s*Prop::(\w+)\)",native.split("fn fire(",1)[1]))
    assert enemy_reads<=seen and {"OnMap","Type","Cell","Health","OnBridge"}<=enemy_reads
    assert set(re.findall(r"Prop::(\w+)",native))<=props.keys()
    assert "vera20k_sdk" not in domain and "client::" not in domain and "send(me" not in native
    assert "pub mod mobility;" in runtime and "operations:Option<super::mobility::Frame>" in aux
    assert "self.mobility_step(f,operations,sink)" in runtime
    assert "ground_available && !mobility_attempted" in runtime
    assert "self.l2.assign(TaskSpec" in domain and "self.gateway.submit(&self.l2" in domain
    assert 'Resource::Shared(format!("combat.post:{}"' in domain
    assert "Request::Mobility" in host and "mobility::admit(" in host
    assert "Order::attack(&units,Techno(target.id))" in host and "Order::move_to(&units,Cell(post.cell.0))" in host
    assert "frame.observed_at!=f.now" in domain and "f.own_types.contains(&(u.id,u.ty))" in domain
    assert "frame.contacts.contains(&c)" in domain and "c.seen==now" in host
    assert ".seen_by(me)" in front and "Prop::Visible, Op::Eq, 1" in front
    assert "client::get(t,Prop::Cell)!=Ok(c.at.cell.0)" in native
    assert "read_native(u,ty,unit.kind,unit.at)!=Some(unit.native)" in native
    assert "aux_production::naval_slot" in native and "engagement::adjusted" in native
    assert "Prop::Zone_Water" in native and "Prop::Passable_Float" in native
    assert "engagement::clear_segment" in native and "m::intersects" in native
    assert "n.ammo==n.capacity" in domain and "d.departed&&n.landed" in domain and "u.pad.is_some()" in domain
    assert "Mission::Return" in native and 'rule(&n,"Dock")' in native
    assert "exact_cargo" in native and ".owned_by(me).where_prop(Prop::Transport,Op::Eq,u.0)" in native
    assert "rows.len()!=count as usize" in native and "u.cargo!=d.cargo" in domain
    assert "cargo_matches(me,grant,u,unit.native.passengers,&unit.cargo)" in native
    assert "UnloadPassengers" not in native+domain and "Command::Enter" not in native+domain
    assert "self.regional_yard(f).is_some()" in runtime and "&& paid_bay;" in runtime
    assert "regional_ore(me,&assets,&auth,&offers,now)" in host
    assert "super::placeable(me,offer.product,site)" in native and "stock>=55" in native
    assert "self.regional_preflight.is_none_or" in host and "a.id!=j.source.id||a.ty!=j.source.ty||a.cell!=j.source.cell" in runtime
    assert "const ACTORS:usize=3" in native and "const PAIRS:usize=6" in native
    assert "mobility_phase" in host and "!mobility_phase" in host and "mobility::has_actor" in host
    tests=len(re.findall(r"#\[test\]",read("tests/runtime_mobility_m06.rs")))
    assert tests==18,tests
    print(json.dumps({"scope":"S0 static source and archived SDK/ACL only",
        "sdk_properties":len(props),"foreign_current_visible_reads":sorted(enemy_reads),
        "active_operation_kinds":["ordinary surface naval fire","witnessed local sail","fixed-wing launch / observation of native return and rearm","loaded amphibious ferry leg"],
        "active_regional_refinery":"current separated owned yard, two local authorized miners, positive complete local stock, site and inherited financing guards",
        "actor_sample_cap":3,"pair_sample_cap":6,"scan_candidate_cap":32,"enemy_scan_cap":48,
        "cargo_limit":8,"shared_tactical_attempt":"one with ground director",
        "rust_contract_test_functions":tests,"rust_compilation":"Not Run: cargo unavailable",
        "native_effects_and_gameplay":"Not Run"},indent=2))
if __name__=="__main__":main()
