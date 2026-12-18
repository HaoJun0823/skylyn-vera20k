"""S0 current integration and frozen SDK/native/legacy witnesses. No Rust or gameplay proof."""
import argparse, hashlib, json, re, zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def src(p):return (ROOT/p).read_text(encoding="utf-8")
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sdk",type=Path,required=True);p.add_argument("--engine",type=Path,required=True);a=p.parse_args()
    checks={
        "src/ra2/runtime/ground_ops.rs":["fn observe_poses","f.complete_after(p.sent)","a.action==order&&a.tick==p.sent",
            "a.deployed==p.q.desired()&&a.stable_pose()","p.detached||a.id==p.q.actor","a.at==p.q.at",
            "self.gateway.time_out(scope)","self.recovered.poses.len()>=8","self.gateway.pending(CommandScope::InfantryPose(a.id.native))",
            "f.now.saturating_sub(*since)>=180","f.now-*last<=150","q.target.is_some_and(|v|!front.contacts.contains(&v.contact)",
            "fn legal(&self","if d0<=h.radius{d>=d0}else{d>h.radius}","ok(x-sx,y)&&ok(x,y-sy)"],
        "src/ra2/runtime/front/engagement.rs":["Order::EvadeGround{post,..}","a.mission==crate::ra2::runtime::ground_ops::Intent::Guard&&a.idle()",
            "matches!(lease.command,Order::GuardGround{at,..} if at==a.at.cell)","state.remember_stall(id,lease,now,ground",
            "allow_guard&&matches!(lease.command,Order::Engage{..})","if recovering&&native.mission==Mission::Attack{continue;}",
            "Order::GuardGround{ty:u.ty","Order::EvadeGround{ty:u.ty","g.scene&&front.complete","self.l2.assign_replacing",
            "self.gateway.observe_reversible"],
        "src/core/gateway.rs":["InfantryPose(i64)","actor.native==p.actor.native","CommandScope::InfantryPose(_)"],
        "src/ra2/runtime/recovery.rs":["pub(super) poses:BTreeMap","for p in self.recovered.poses.values_mut(){p.detached=true;}"],
        "src/ra2/runtime.rs":["Self::InfantryPose{..}=>Some(CommandScope::InfantryPose(actor.native))","self.observe_poses(f)",
            "self.start_pose(f,sink)","ground_available && !mobility_attempted && pose!=Report::Submitted",
            "Order::InfantryPose{..}=>(20","Order::GuardGround{..}=>(5","Order::EvadeGround{post,..}=>(0"],
        "adapters/shared/host/ground_ops.rs":["flag(&n,\"Deployer\")","flag(&n,\"DeployFire\")","integer(&n,\"DeployFireWeapon\",1)",
            'integer(&w,"RadLevel",0)?>0','flag(&w,"AreaFire")','Prop::Deployed','Prop::IgnoreOrders','Prop::Transport',
            "f.contacts.contains(&v.contact)","deployed_ring(fresh,v.contact)",
            "let Some(h)=envelope(c)else{return out;}","out.danger.len()>=2","f.contacts.len()>24",
            "review.legal(source,post)","engagement::clear_segment","row.mission==before",
            "row.quiet&&scene.contacts.iter().all","fn same_native"],
        "adapters/shared/host/engagement.rs":["if !deploy_fire||slot==0","single:guns==1&&!deploy_fire","if ground_review{continue;}"],
        "adapters/shared/host.rs":["ground_scene_complete","ground_ops::project","ground_ops::admit_pose","ground_ops::admit_guard",
            "ground_ops::admit_evade","Order::new(Command::ToggleInfantryDeploy,0,0,&units)","Order::guard(&units,Techno(NO_HANDLE))",
            "Order::move_to(&units,Cell(post.cell.0))"],
    }
    for path,keys in checks.items():
        for key in keys:assert key in src(path),(path,key)
    files=["Cargo.toml","src/lib.rs","src/props.rs","src/sys.rs","src/triggers.rs","src/client.rs"]
    with zipfile.ZipFile(a.sdk) as z:
        for path in files:assert z.read("wasm-sdk-main/rust/vera20k-sdk/"+path)==(ROOT/"migration2/reference/sdk"/path).read_bytes()
    sdk=src("migration2/reference/sdk/src/lib.rs");assert "ToggleInfantryDeploy = 20" in sdk and "Guard = 5" in sdk
    props=set(re.findall(r"pub const (\w+): Prop",src("migration2/reference/sdk/src/props.rs")))
    host=src("adapters/shared/host/ground_ops.rs")
    used=set(re.findall(r"Prop::(\w+)",host));assert used<=props,used-props
    native={
        "src/sim/ext_modules/orders.rs":["(20, ..) => C::ToggleInfantryDeploy","C::ToggleInfantryDeploy => each","(5, Target::None, _) => C::Guard(None)"],
        "src/sim/world/world_commands.rs":["Command::ToggleInfantryDeploy { entity_id }","object.deployer","MissionType::Unload","MissionType::AreaGuard"],
        "src/sim/ext_modules/props.rs":['"Deployed" => i64::from(entity.is_fully_deployed())'],
        "src/sim/combat/combat_weapon.rs":["TechnoKind::Infantry if obj.deploy_fire","obj.deploy_fire_weapon","attacker.open_transport_weapon.unwrap_or(0)"],
        "src/sim/ext_modules/events.rs":["events answer `Unsupported`","`ProjectileIncoming`"],
        "src/sim/ext_modules/mod.rs":["fn find_objects(","store.iter_sorted_from(after)","gate.lists(id as i64)"],
        "src/sim/ext_modules/client_reads.rs":["const SEEN_OBJECT","const SEEN_PROJECTILE"],
    }
    witnesses={}
    with zipfile.ZipFile(a.engine) as z:
        for path,keys in native.items():
            b=z.read("vera20k-main/"+path);lines=b.decode().splitlines()
            anchors={k:[i for i,line in enumerate(lines,1) if k in line] for k in keys}
            assert all(anchors.values()),(path,anchors)
            witnesses[path]={"sha256":sha(b),"line_anchors":anchors}
        acl=z.read("vera20k-main/src/sim/ext_modules/client_reads.rs").decode()
        seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
        enemy=host[host.index("fn enemy_same("):host.index("pub(super) fn project(")]
        enemy_reads=set(re.findall(r"Prop::(\w+)",enemy))
        assert enemy_reads=={"Type","Cell","OnMap","Health"} and enemy_reads<=seen
        engine=z.read("vera20k-main/src/sim/ext_modules/mod.rs").decode()
        find=engine[engine.index("fn find_objects("):engine.index("fn find_modifiers(")]
        assert "store.iter_sorted_from(after)" in find and "self.projectiles" not in find
    legacy=src("legacy/vera20k/src/sim/strategy/assist/orders.rs")
    for key in ["fn pose_to_take","Command::ToggleInfantryDeploy","UNDEPLOY_RANGE_CELLS","DEPLOY_RANGE_CELLS"]:assert key in legacy
    tests=re.findall(r"#\[test\]\s*fn\s+(m14_\w+)",src("tests/runtime_m14.rs"))
    assert len(tests)==9,tests
    print(json.dumps({"scope":"S0 source and exact native text only","sdk_sha256":sha(a.sdk.read_bytes()),
        "engine_sha256":sha(a.engine.read_bytes()),"sdk_byte_equal":files,"native_witnesses":witnesses,
        "direct_foreign_props":sorted(enemy_reads),"authored_rust_tests_not_executed":tests,
        "limits":["No projectile enumeration or native incoming event","No foreign live immunity or controller attribution","No native effect claim"]},indent=2))
if __name__=="__main__":main()
