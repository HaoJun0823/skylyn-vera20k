"""M04 S0 source/archived-contract sentinels; NOT Rust or native execution."""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
def read(p):
    return (ROOT/p).read_text(encoding="utf-8")

def main():
    host=read("adapters/shared/host.rs")
    front=read("adapters/shared/host/front.rs")
    projection=read("adapters/shared/host/engagement.rs")
    runtime=read("src/ra2/runtime.rs")
    director=read("src/ra2/runtime/front.rs")
    combat=read("src/ra2/runtime/front/engagement.rs")
    tactical=read("src/ra2/runtime/front/tactical.rs")
    gateway=read("src/core/gateway.rs")
    acl=read("legacy/vera20k/src/sim/ext_modules/client_reads.rs")
    seen=set(re.findall(r'"(\w+)"', re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
    # Every direct read of a visible foreign object in the new module must
    # remain on the archived seen-object ACL, not the own-object properties.
    props=set(re.findall(r'client::get\(target,\s*Prop::(\w+)\)',projection))
    props.update(re.findall(r'client::get\(Techno\(c.target\),\s*Prop::(\w+)\)',projection))
    assert props == {"Type","Health","Cell","OnMap","OnBridge"}
    assert props <= seen
    assert not {"Rank","Target","Layer","PassengerCount","WeaponRangeMultiplier","WeaponRangeExtra","Unkillable"} & seen
    sdk=dict(re.findall(r"pub const (\w+): Prop = Prop\((\d+)\);",read("migration2/reference/sdk/src/props.rs")))
    expected={"Mission":12,"Target":13,"Rank":14,"Ammo":16,"Transport":18,"TargetInRange":34,
        "CanFireAtTarget":35,"WeaponRangeMultiplier":42,"WeaponRangeExtra":43,"DisableWeapons":55,
        "Destination":181,"WeaponReady":182,"Parasite":185,"OnBridge":241}
    assert all(int(sdk[k])==n for k,n in expected.items())
    assert ".seen_by(me)" in front and "Prop::Visible, Op::Eq, 1" in front
    assert "combat_priority()" in host and "engagement::project" in front
    assert "return self.respond_bot(f, front, available, sink)" in director
    assert "f.autonomous || matches!(result, Report::Waiting | Report::Observed)" in runtime
    assert "self.l2.assign_replacing" in combat and "self.gateway.submit(" in combat
    assert "holder == Some(l.task)" in combat and "l.confirmed && l.native_matches(native)" in combat
    assert "front.contacts.contains(&target.victim.contact)" in combat
    assert "front.contacts.contains(&pair.victim.contact)" in combat
    assert "self.gateway.observe_reversible" in combat and "Evidence::Satisfied" in combat
    assert "No success/kill" in combat or "no success/kill" in combat
    assert "self.unresolved.values().any(|a| *a == actor)" in gateway
    assert "now <= attempt.tick" in gateway
    assert "engagement::admit" in host and "Order::attack(&units, Techno(victim.contact.target))" in host
    assert "Order::move_to(&units,Cell(post.cell.0))" in host
    assert "if !AUTONOMOUS && self.combat" in host
    assert "clear_segment" in projection and "Prop::Obstructed" in projection and "Prop::BridgeDeck" in projection
    assert "native(u,super::idle(u))!=Some(n)" in projection
    assert "MAX_ACTORS: usize = 4" in projection and "MAX_PAIRS: usize = 8" in projection
    assert "Incoming::Unknown" in projection and "hazards_complete" in tactical
    assert "WeaponRangeMultiplier" in projection and "step_out_where" in tactical
    assert "if self.hp <= 0 || native.weapon_ready != Some(true)" in tactical
    assert "native.target_in_range == Some(true) && native.can_fire == Some(true)" in tactical
    assert not re.search(r"\b(?:send|queue_production|move_to|attack)\s*\(",projection)
    tests=read("tests/runtime_combat_m04.rs")
    count=len(re.findall(r"#\[test\]",tests))
    assert count==13, count
    assert "rustc" not in tests
    print(json.dumps({
        "scope":"S0 source sentinels / archived declarations and ACL only",
        "sdk_properties":len(sdk),
        "visible_enemy_reads":sorted(props),
        "own_native_property_ids":expected,
        "actor_sample_cap":4,
        "pair_sample_cap":8,
        "live_gateway_wiring_and_exact_recheck":"source sentinel pass",
        "rust_contract_test_functions":count,
        "rust_compilation":"not run: cargo unavailable",
        "native_and_gameplay":"not run"
    },indent=2))
if __name__=="__main__":
    main()
