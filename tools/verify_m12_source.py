#!/usr/bin/env python3
"""M12 static integration checks + exact pinned native source witnesses.
No Rust execution or engine behavior is inferred from matching text."""
import argparse,hashlib,json,re,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p):return (ROOT/p).read_text(encoding="utf-8")
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--sdk",required=True,type=Path)
    p.add_argument("--engine",required=True,type=Path)
    a=p.parse_args()
    bot=read("adapters/vera20k-bot/src/lib.rs")
    cop=read("adapters/vera20k-copilot/src/lib.rs")
    host=read("adapters/shared/host.rs")
    seat=read("src/ra2/runtime/seat.rs")
    runtime=read("src/ra2/runtime.rs")
    rec=read("src/ra2/runtime/recovery.rs")
    ledger=read("src/core/snapshot.rs")
    gate=read("src/core/gateway.rs")
    ex=read("src/ra2/runtime/expansion.rs")
    assert all(s in seat for s in ["production:mask&1!=0","forces:mask&2!=0","abilities:mask&4!=0","!(0..=7).contains(&mask)","live==Some(planned)"])
    assert "Prop::ControlDomains" in bot and "seat::delegation" in bot
    assert bot.index("let live=native_grant(h);")<bot.index("let ok=h.order(order)")
    assert "st.delegation!=grant" in bot and "st.suspended.remove(&me.0)" in bot
    assert "st.suspended.get_mut(&me.0)" in bot and "st.suspended.clear()" in bot
    assert "current_grant(me,st.delegation)" in host and "send(me, &order,u,domain,grant,dual)" in host
    assert "u64::try_from(client::frame()).ok()==Some(self.frame) && unselected(u)" in host
    assert "Ctrl+Alt+H" in cop and "st.protected.toggle(me.0,&selected)" in cop
    assert "st.protected.reserve(sim.house,sim.subject)" in cop and "st.protected.clear_match()" in cop
    assert "scan::<128>(MAX_SCAN_PAGES" in cop and "client::get(obj,Prop::Selected)" in cop
    assert "protected.contains(&id.native)" in host and "protected.contains(&carrier.id.native)" in host and "protected.contains(&passenger.id.native)" in host
    assert "own_handles: handles" in host and "pages::<128>(" in host and "session.identities.mark_gap()" in host
    assert "identities.has_gap()" in host and "Runtime::new(now,st.session,st.epoch)" in host
    assert "if self.gap{return None;}" in ledger and "self.gap=false;" in ledger
    assert "actor.native==p.actor.native" in gate and "CommandScope::Deployment(_)" in gate
    assert "q.admitted(f)" in runtime and "self.observe_initial_deployment(f)" in runtime
    assert "self.recovered.initial_pending()" in runtime and "self.recovered.initial_pending()" in ex
    assert "q.actor==p.actor" in rec and "f.own_handles.contains(&p.raw)" in rec
    assert "p.origins.contains(&a.cell)" in rec and "!p.before.contains(&a.id.native)" in rec and "f.own_pages==0" in rec
    assert "j.source.id==actor" in rec and "self.gateway.effect(scope,task,&action,f.now)" in rec
    assert "initial_sites:&f.aux_production.initial_sites" in host and "dual&&!grant.domain_enabled(Domain::Production)" in host
    assert "a.post.is_some()||f.auth.permits(p.actor,Domain::Production)" in ex
    sources={
        "src/sim/ext_modules/claims.rs":["(0..=DOMAIN_ALL).contains(&value)","ControlDomains"],
        "src/sim/ext_modules/orders.rs":["ModuleSource::Bot(_) => target.is_some() && target == self.seat_house()"],
        "src/sim/ext_modules/mod.rs":['"ControlDomains" => self.ext_modules.claims().mask(index)',"fn find_objects(","store.owned_ids(owner, category)","ids.partition_point(|&id| id < after)","merge_ascending(owned)","page.examine"],
        "src/sim/mcv_deploy.rs":["TryToDeploy's fallback sites","can_place_building_at("],
        "src/sim/world/world_spawn/mcv_deploy.rs":["if width > 2 || height > 2","(x.wrapping_sub(1), y.wrapping_sub(1))"],
    }
    witnesses={}
    with zipfile.ZipFile(a.engine) as z:
        for path,needles in sources.items():
            b=z.read("vera20k-main/"+path);lines=b.decode().splitlines()
            anchors={n:[i+1 for i,l in enumerate(lines) if n in l] for n in needles}
            assert all(anchors.values()),(path,anchors)
            witnesses[path]={"sha256":sha(b),"line_anchors":anchors}
    with zipfile.ZipFile(a.sdk) as z:
        for name in ["src/sys.rs","src/props.rs","src/lib.rs","src/client.rs","src/triggers.rs"]:
            assert z.read("wasm-sdk-main/rust/vera20k-sdk/"+name)==(ROOT/"migration2/reference/sdk"/name).read_bytes()
    tests=re.findall(r"#\[test\]\s*fn\s+(\w+)",read("tests/runtime_m12.rs"))
    assert len(tests)==7,tests
    print(json.dumps({"scope":"S0 static integration and native-source witnesses; not compilation",
        "sdk_sha256":sha(a.sdk.read_bytes()),"engine_sha256":sha(a.engine.read_bytes()),
        "witnesses":witnesses,"authored_rust_tests_not_executed":tests},indent=2))
if __name__=="__main__":main()
