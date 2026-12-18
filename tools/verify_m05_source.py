"""M05 S0 sentinels against the active source and archived SDK/ACL.
No Rust type check, native command execution, or gameplay is implied.
"""
from pathlib import Path
import json
import re

ROOT=Path(__file__).resolve().parents[1]
def read(name):return (ROOT/name).read_text(encoding="utf-8")
def main():
    host=read("adapters/shared/host.rs")
    front=read("adapters/shared/host/front.rs")
    project=read("adapters/shared/host/engagement.rs")
    runtime=read("src/ra2/runtime.rs")
    battle=read("src/ra2/runtime/front/engagement.rs")
    board=read("src/ra2/runtime/front/formation.rs")
    tactical=read("src/ra2/runtime/front/tactical.rs")
    acl=read("legacy/vera20k/src/sim/ext_modules/client_reads.rs")
    props=dict(re.findall(r"pub const (\w+): Prop = Prop\((\d+)\);",read("migration2/reference/sdk/src/props.rs")))
    seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
    object_reads=set(re.findall(r"client::get\(t,\s*Prop::(\w+)\)",front.split("pub(super) fn ready")[0]))
    assert {"Category","Cell","Type","Health"}<=object_reads<=seen
    assert ".seen_by(me)" in front and "Prop::Visible, Op::Eq, 1" in front
    public_cell=re.search(r'const PUBLIC_CELL:.*?= &\[(.*?)\];',acl,re.S).group(1)
    own_cell=re.search(r'const OWN_CELL:.*?= &\[(.*?)\];',acl,re.S).group(1)
    assert '"Obstructed"' not in public_cell+own_cell
    assert "view.cell_in_sight(x, y)" in acl.split("fn cell_read(",1)[1].split("pub fn find(",1)[0]
    assert "client::get(Cell(cell.0),Prop::Obstructed).is_ok()" in front
    assert "combat_recon_goals()" in host and "combat_objectives()" in host
    assert "state.board.update" in battle and "mod formation;" in read("src/ra2/runtime/front.rs")
    assert "MAX_FRONTS:usize=2" in board and "RESERVE:usize=2" in board
    assert "MIN_ASSEMBLED:usize=6" in board and "ARMY_TO_ATTACK" in board
    assert "front.bases.iter().any(|&home|dist(u.xy,home)<=BASE_RAID_CELLS)" in board
    assert "MAX_DEFENDERS:usize=3" in board and "MAX_RAIDS:usize=4" in board
    assert "FRONT_SEPARATION" in board and "self.members.get(&u.id)==Some(&u.ty)" in board
    assert "front.complete" in board and "self.raided||protect" in board
    assert "screen_geometry" in tactical and "rear_post" in tactical
    assert "self.l2.holder(&Resource::Actor(other.id))==Some(l.task)" in battle
    assert "native(other,super::idle(other))==a.native" in project
    assert "segment_within" in tactical and "check(x-sx,y)&&check(x,y-sy)" in tactical
    assert "extra_threats.push(h)" in project and "for (index,c) in candidates.into_iter().enumerate()" in project
    assert "hazards_complete&=incoming!=Incoming::Unknown" in project
    assert "MAX_ACTORS: usize = 4" in project and "MAX_PAIRS: usize = 8" in project
    assert "native_basic(u)" in front and "enrich(Techno(units[i].id.native),basic)" in project
    assert "ground_memo.entry(c.target)" in project
    assert "state.remember_stall" in battle and "EndReason::NoProgress" in battle
    assert "r.lease.native_matches(native)" in battle and "blocked_posts.contains_key(&(u.id,p.cell))" in battle
    assert "self.l2.assign_replacing" in battle and "self.gateway.submit" in battle
    assert "Resource::Shared(format!(\"combat.post:{}\"" in battle
    assert "Request::ReconMove" in host and "engagement::admit_recon" in host
    assert "Order::ReconMove { post, .. }" in runtime and "Order::CombatMove { post, .. }" in runtime
    assert "s.safe_step_where(unit,goal.xy,eligible)==Some(post)" in project
    assert "scout_seen.contains(&goal.cell)" in project
    assert "self.coverage.contains_key(&r.post.cell)" in board and "recon_policy::separated" in board
    # This policy board and the actor-local interpretation are read-only;
    # no second command channel or SDK in domain modules.
    for module in [board,tactical,battle]:
        assert "vera20k_sdk" not in module and "client::" not in module
    tests=read("tests/runtime_formation_m05.rs")
    count=len(re.findall(r"#\[test\]",tests))
    assert count==15,count
    print(json.dumps({
        "scope":"S0 source sentinels / archived client ACL only",
        "sdk_properties":len(props),
        "lawful_ground_contact_reads":sorted(object_reads),
        "sight_gate":"Obstructed read is current-sight gated, not Revealed-only",
        "actor_sample_cap":4,"pair_sample_cap":8,"enemy_scan_cap":48,
        "offensive_cohort_cap":2,"members_per_cohort":10,"minimum_assembled":6,
        "home_reserve":2,"raid_objectives_cap":4,"defender_approach_cap_per_objective":3,
        "scout_cap":2,"formation_gateway_integration":"source sentinels pass",
        "rust_contract_test_functions":count,"rust_compilation":"not run: cargo unavailable",
        "native_and_gameplay":"not run"
    },indent=2))
if __name__=="__main__":main()
