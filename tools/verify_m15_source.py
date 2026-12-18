"""M15 S0 source-integration and exact reference witness, not Rust execution."""
import argparse,hashlib,json,re,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def src(path):return (ROOT/path).read_text(encoding="utf-8")
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sdk",type=Path,required=True);p.add_argument("--engine",type=Path,required=True);a=p.parse_args()
    checks={
      "src/ra2/runtime/campaign.rs":[
        "MEMORY_LIMIT:usize=192","STATIC_AGE:Tick=5400","MOBILE_AGE:Tick=900","AIR_AGE:Tick=450",
        "x.at==f.now","f.own_pages>0","!theater.contacts.contains(&s.contact)",
        "frame.complete&&theater.contacts_complete&&frame.sightings.len()==theater.contacts.len()",
        "if complete{","!front.scout_seen.contains(&m.sight.contact.at.cell)",
        "self.campaign.update(f.now,Picture","f.auth.permits(u.id,Domain::Forces)",
        "if donors.len()<2","f.now.saturating_sub(t)>FORCE_AGE",
        "Phase::Contain|Phase::Stockpile=>Mode::Stage","Phase::Commit=>Mode::Commit",
        "self.pressure_near(s.contact.at.xy,f.now)","s.matches(c)",
        "frame.sightings.len()<=4","soft.len()==frame.sightings.len()","d.mode==Mode::Hold||whole_soft",
        "f.now-*last<=150","f.now.saturating_sub(since)>=CLEANUP_DWELL","d.minimum=3",
        "if refitting{d.mode=Mode::Hold","sites.into_iter().take(8)"],
      "src/ra2/runtime/front/formation.rs":[
        "directive:Option<&Directive>","if !advance{return true;}","wave.owner!=d.owner(c)",
        "reserves_ok&=local.len()>=RESERVE","if front.complete&&allow&&reserves_ok",
        "directive.map_or(c.building,|d|d.rank(*c).is_some()","self.region_blocked.insert",
        "pool.truncate(size)","!self.waves.iter().any(|w|w.members.contains_key(&u.id))"],
      "src/ra2/runtime/front/engagement.rs":["let mut campaign=self.campaign_directive(f.now)",
        "&eligible,&engaged,focus,campaign.as_ref()","self.gateway.submit","specialist.target:{}","d.targets.retain(|(raw,_)|!protected.contains(raw))",
        "front.contacts.contains(&pair.victim.contact)","Order::ReconMove"],
      "src/ra2/runtime.rs":["pub mod campaign;","self.campaign.observe(f,","self.strategy.rebuilding_force()"],
      "src/ra2/runtime/aux_production.rs":["pub campaign:Option<super::campaign::Frame>"],
      "adapters/shared/host.rs":["campaign::project(me,t,now)","aux_production.campaign=campaign_frame",
         "campaign_recon_sites(now)","campaign::invalidate()","engagement::admit_recon","engagement::admit"],
      "adapters/shared/host/front.rs":["campaign::frontier(&units,&bases,now)","campaign::add_memory_points",
        ".seen_by(me)","Prop::Relation, Op::Eq, Relation::Enemy","client::get(Cell(cell.0),Prop::Obstructed).is_ok()"],
      "adapters/shared/host/campaign.rs":["for &c in t.contacts.iter().take(48)","client::get(Techno(c.id),Prop::Owner)",
        "Kind::Unknown","k!=Kind::Unknown","cache.len()<128","Prop::Revealed)==Ok(0)",
        "client::get(cell,zone)==Ok(z)","candidates.into_iter().take(2)","out.len()>=8","FLOOR:i32=220_000"],
    }
    for path,anchors in checks.items():
        content=src(path)
        for key in anchors:assert key in content,(path,key)
    runtime=src("src/ra2/runtime/campaign.rs")
    assert "client::" not in runtime and "CommandSink" not in runtime and "gateway.submit" not in runtime
    host=src("adapters/shared/host/campaign.rs")
    assert "Find::" not in host and "order" not in host.lower().split("use super::*;")[1] # no command writer
    sdk_files=["Cargo.toml","src/lib.rs","src/props.rs","src/sys.rs","src/triggers.rs","src/client.rs"]
    with zipfile.ZipFile(a.sdk) as z:
        for path in sdk_files:
            assert z.read("wasm-sdk-main/rust/vera20k-sdk/"+path)==(ROOT/"migration2/reference/sdk"/path).read_bytes()
    props=set(re.findall(r"pub const (\w+): Prop",src("migration2/reference/sdk/src/props.rs")))
    assert set(re.findall(r"Prop::(\w+)",host))<=props
    native={}
    with zipfile.ZipFile(a.engine) as z:
        path="src/sim/ext_modules/client_reads.rs"
        b=z.read("vera20k-main/"+path);text=b.decode();lines=text.splitlines()
        seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',text,re.S).group(1)))
        own=set(re.findall(r'"(\w+)"',re.search(r'const OWN_CELL:.*?= &\[(.*?)\];',text,re.S).group(1)))
        public=set(re.findall(r'"(\w+)"',re.search(r'const PUBLIC_CELL:.*?= &\[(.*?)\];',text,re.S).group(1)))
        assert "Owner" in seen and "Revealed" in own and "Obstructed" not in own|public
        keys=["const SEEN_OBJECT","const OWN_CELL",'name.starts_with("Zone.")',"view.cell_in_sight(x, y)","resolved_terrain()"]
        native[path]={"sha256":sha(b),"line_anchors":{k:[i for i,l in enumerate(lines,1) if k in l] for k in keys}}
        assert all(native[path]["line_anchors"].values())
    for path,anchors in {
        "campaign.rs":["fn commitment_size","fn can_commit","fn update(","never_call_fog_silence_proof_of_suppression"],
        "strategic_board.rs":["fn read_regions","fn refresh_core","fn rank_region"],
        "advance.rs":["fn mop_up(","fn campaign_cleanup("],
        "intelligence.rs":["fn strategic_field","fn build_field"],
    }.items():
        legacy=src("legacy/vera20k/src/sim/strategy/assist/"+path)
        assert all(k in legacy for k in anchors),path
    tests=re.findall(r"#\[test\]\s*fn\s+(m15_\w+)",src("tests/runtime_m15.rs"));assert len(tests)==13,tests
    print(json.dumps({"scope":"S0 only","sdk_sha256":sha(a.sdk.read_bytes()),"engine_sha256":sha(a.engine.read_bytes()),
         "sdk_byte_equal":sdk_files,"native":native,"authored_rust_tests_not_executed":tests,
         "limits":["No enemy-global census or hidden handle reads","No confirmed victory from disappearance","No full pathfinding or shore director","No Rust/native execution"]},indent=2))
if __name__=="__main__":main()
