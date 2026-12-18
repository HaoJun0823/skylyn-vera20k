"""M13 S0 source/native text witnesses. No execution claim for Rust or engine."""
import argparse,hashlib,json,re,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def src(p):return (ROOT/p).read_text(encoding="utf-8")
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sdk",type=Path,required=True);p.add_argument("--engine",type=Path,required=True)
    a=p.parse_args()
    checks={
        "src/ra2/runtime/recovery.rs":["fn unique_delivery","!before.contains(&id.native)","self.stamp.tick==self.now&&self.own_pages>0&&self.now>sent",
            "f.unique_delivery(d.ty,&d.before,d.sent)","f.native_line(scope)!=Line::Empty","a.ty==ty&&a.cell==cell&&a.ready","j.source.id==actor","p.detached=true"],
        "src/ra2/runtime.rs":["self.settle_placement(CommandScope::Building,f)","self.observe_repair(f)","self.recovered.placed(scope,actor,task,action,f)",
            "self.economy_ops.wallet.sample(f.now,f.cash)","self.economy_ops.wallet.net_delta(f.now).is_some_and(|d|d>0)","self.start_repair(f,sink)"],
        "src/ra2/runtime/defense.rs":["self.settle_placement(scope,f)","f.stamp.tick==f.now&&f.now>j.sent"],
        "src/ra2/runtime/service.rs":["f.unique_delivery(p.ty,&p.before,p.sent)","f.native_line(p.kind.scope())==Line::Ready(p.ty)",
            "if result==Report::Submitted","p.before=f.own_handles.iter().copied().collect()","self.recover_miner(f,d,sink)"],
        "src/ra2/runtime/economy_ops.rs":["const STALL:Tick=300","const COOLDOWN:Tick=450","now-last>SAMPLE_GAP","sample==s","min(2000).min(cash/4)","Order::RecoverHarvest"],
        "src/ra2/runtime/maintenance.rs":["pub fn repair_reserve","f.auth.permits(self.patient.id,Domain::Forces)","f.auth.permits(self.depot.id,Domain::Production)",
            "distance(c.at,self.location)>18","p.contact","p.healed_near","o.hp!=o.strength||o.entering||o.directed","self.recovered.repair=None",
            "self.gateway.pending(CommandScope::VehicleRepair)","self.recovered.repair=Some(Pending"],
        "src/ra2/l0/opening.rs":['flag(name,"FactoryPlant")','read(name,"PowersUnit")','flag(&powered,"PoweredUnit")'],
        "adapters/shared/host/economy_ops.rs":["Prop::Mission)==Ok(Mission::Harvest as i64)","Prop::Storage)==Ok(0)","Prop::Destination)==Ok(NO_HANDLE)",
            'positive("ProduceCashAmount")&&positive("ProduceCashDelay")','includes("Owner")!=Some(true)'],
        "adapters/shared/host/maintenance.rs":['yes(&n,"UnitRepair")','"Units.RepairStep","Units.RepairPercent","Units.UseRepairCost","Units.RepairRate"',
            'rule("General","URepairRate")','rule("General","RepairPercent")','fn vacant','fn backup_miner','fn admit','fn observe'],
        "adapters/shared/host/service.rs":["for miner in assets.iter().filter(|a| a.role == Role::Truck)","!m.ready&&!stalled.contains(&m.id)"],
        "adapters/shared/host.rs":["Request::RecoverHarvest{ty,at,cell}","economy_ops::stalled(u,at)","client::get(Cell(cell.0),Prop::Revealed)==Ok(1)",
            "maintenance::admit(me,grant,q","Order::new(Command::Enter,q.depot.id.native,0,&units)","Request::RepairVehicle{q}=>q.reserve","economy_ops::offer_admit(me,ty)"],
    }
    for path,keys in checks.items():
        for key in keys:assert key in src(path),(path,key)
    names=["Cargo.toml","src/lib.rs","src/props.rs","src/sys.rs","src/triggers.rs","src/client.rs"]
    with zipfile.ZipFile(a.sdk) as z:
        for name in names:assert z.read("wasm-sdk-main/rust/vera20k-sdk/"+name)==(ROOT/"migration2/reference/sdk"/name).read_bytes()
    props=set(re.findall(r"pub const (\w+): Prop",src("migration2/reference/sdk/src/props.rs")))
    used=set(re.findall(r"Prop::(\w+)",src("adapters/shared/host/maintenance.rs")+src("adapters/shared/host/economy_ops.rs")))
    assert used<=props,used-props
    native={
        "src/sim/ext_modules/events.rs":["events answer `Unsupported`","the modifier events and `ProductionCancelled`"],
        "src/sim/ext_modules/orders.rs":["(25, Target::Object(id), _) => C::Enter(id)","(26, Target::Cell(x, y), _) => C::Harvest(x, y)"],
        "src/sim/production/can_build.rs":["fn toggle_factory_primary","production.clear_primary_factory(id)"],
        "src/sim/production/production_repair.rs":["RepairControl::Toggle => entity.building.repairing.toggle()"],
        "src/sim/docking/building_dock.rs":["Admission is contact-slot capacity","RepairTick","Queue_Mission(Move)","Set_Destination(exit cell)"],
        "src/sim/radio/receive.rs":["fn unit_repair_terms","production::repair_step_cost","credit_income::spend_money"],
        "src/rules/native_processing/pass_references.rs":['section.read_double_bits("URepairRate"'],
        "src/sim/credit_income.rs":["stock_produce_cash_step","produce_cash_amount"],
    }
    witnesses={}
    with zipfile.ZipFile(a.engine) as z:
        for path,keys in native.items():
            b=z.read("vera20k-main/"+path);lines=b.decode().splitlines()
            anchors={k:[i for i,l in enumerate(lines,1) if k in l] for k in keys}
            assert all(anchors.values()),(path,anchors)
            witnesses[path]={"sha256":sha(b),"line_anchors":anchors}
    tests=re.findall(r"#\[test\]\s*fn\s+(m13_\w+)",src("tests/runtime_m13.rs"))
    assert len(tests)==8,tests
    print(json.dumps({"scope":"S0 source and exact reference text only","sdk_sha256":sha(a.sdk.read_bytes()),
        "engine_sha256":sha(a.engine.read_bytes()),"sdk_files_equal":names,"sdk_properties_used":sorted(used),
        "native_witnesses":witnesses,"authored_rust_tests_not_executed":tests,"s2_s3":"NOT_RUN"},indent=2))
if __name__=="__main__":main()
