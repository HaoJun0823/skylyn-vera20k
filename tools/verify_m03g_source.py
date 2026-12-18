"""S0 sentinels for M03G's activity and archived declarations, not Rust/native tests."""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
def read(p):
    return (ROOT / p).read_text(encoding="utf-8")

def main():
    runtime = read("src/ra2/runtime.rs")
    recovery = read("src/ra2/runtime/recovery.rs")
    service = read("src/ra2/runtime/service.rs")
    defense = read("src/ra2/runtime/defense.rs")
    host = read("adapters/shared/host.rs")
    host_service = read("adapters/shared/host/service.rs")
    copilot = read("adapters/vera20k-copilot/src/lib.rs")
    props = dict(re.findall(r"pub const (\w+): Prop = Prop\((\d+)\);", read("migration2/reference/sdk/src/props.rs")))
    assert len(props) == 243 and len(set(props.values())) == 243
    for offset, lane in enumerate(("Building", "Defense", "Infantry", "Vehicle", "Naval", "Aircraft")):
        for i, field in enumerate(("Type", "Progress", "Ready", "Queued")):
            assert int(props[f"Factory_{lane}_{field}"]) == 189 + offset * 4 + i
    assert props["Storage"] == "17" and props["Destination"] == "181" and props["Money"] == "82"
    assert not {"Earned", "Spent", "Repairing", "RepairCost"} & props.keys()
    sdk = read("migration2/reference/sdk/src/lib.rs")
    assert "ToggleRepair = 14" in sdk and "fn toggle_repair(" in sdk
    assert "A unit or building: kind 0, its creation serial." in sdk
    assert "A cell: kind 2, " in sdk
    assert "income_per_minute: None" in runtime and "self.income.per_minute" not in runtime
    assert "SAVING_QUOTE_TTL: Tick = 300" in runtime and "self.last_miner_reserve(f)" in runtime
    assert "self.last_miner_reserve(f)" in defense
    assert "Line::OpaqueDebt" in runtime and "f.native_land.is_some()" in runtime
    assert "service::vehicle(me).unwrap_or(Line::Contested)" in host
    assert "reinforce::infantry(me).unwrap_or(Line::Contested)" in host
    assert "self.runtime.suspend_production()" in host and "self.runtime.restore_production(" in host
    assert "self.capture_unpaid();" in runtime and "self.capture_unpaid();" in recovery
    assert "self.service.unpaid_quotes()" in recovery and "self.recovered.record(scope, p.ty, p.cost, p.sent)" in service
    assert "f.native_line(scope) == Line::Ready(quote.ty)" in recovery
    assert "self.purchase_quotes.get(&ty) == Some(&Some(cost))" in host
    assert "purchase_quotes: Default::default()" in copilot
    assert "defense_preflight.iter().flatten().any" in host
    assert "self.bay_load.sustained(f.now, 1)" in runtime
    assert "a.id.native == dest" in host_service and "Prop::Storage" in host_service and "Prop::Destination" in host_service
    assert "toggle_repair(" not in host and "toggle_repair(" not in host_service
    tests = read("tests/runtime_production_lanes.rs")
    count = len(re.findall(r"#\[test\]", tests))
    assert count == 54, count
    result = {
        "scope": "S0 source sentinels / archived SDK only; not compile or native execution",
        "native_factory_lanes": 6, "archived_sdk_properties": len(props),
        "wallet_is_not_income": True, "essential_quote_bank": True,
        "opaque_debt_and_independent_land_reads": True,
        "same_house_quote_restore_wired": True,
        "snapshot_quote_checked_at_writer": True, "all_defense_preflights_retained": True,
        "sustained_refinery_queue_wired": True,
        "repair_toggle_deliberately_not_wired": True,
        "runtime_production_test_functions": count,
        "rust_compile_and_tests": "not run: cargo unavailable",
        "native_observation_and_effects": "not run",
    }
    print(json.dumps(result, indent=2))

if __name__ == "__main__":
    main()
