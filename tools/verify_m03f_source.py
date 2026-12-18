"""Source-only checks against the cumulative archive's SDK reference.
No native engine, Rust type checking, or gameplay claim is made.
"""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]

def main():
    props_file = ROOT / 'migration2/reference/sdk/src/props.rs'
    props = {name: int(num) for name, num in re.findall(r'pub const (\w+): Prop = Prop\((\d+)\);', props_file.read_text())}
    assert len(props) == 243 and len(set(props.values())) == 243
    sources = list((ROOT/'adapters/shared').rglob('*.rs'))
    used = set().union(*(set(re.findall(r'Prop::(\w+)', p.read_text())) for p in sources))
    assert used <= set(props), sorted(used-set(props))
    sdk = (ROOT/'migration2/reference/sdk/src/lib.rs').read_text()
    layer = re.search(r'pub enum Layer\s*\{([^}]+)\}',sdk).group(1)
    assert all(re.search(rf'\b{name}\s*=\s*{value}\b', layer) for name,value in [('Surface',1),('Ground',2),('Air',3)])
    host = (ROOT/'adapters/shared/host.rs').read_text()
    project = (ROOT/'adapters/shared/host/composition.rs').read_text()
    service = (ROOT/'src/ra2/runtime/service.rs').read_text()
    reinforcement = (ROOT/'src/ra2/runtime/reinforce.rs').read_text()
    # Wiring assertions are source sentinels, not a call-graph proof.
    assert 'composition::survey(me,now,&assets,roster,d.vehicle)' in host
    assert '.seen_by(me)' in project and 'Prop::Visible,Op::Eq,1' in project and '.complete().ok()?' in project
    assert 'roster.plan(f,d,&self.gateway' in service and 'self.purchase(f,a,c.ty,c.cost,c.kind,sink)' in service
    assert 'matchup_need(row.near, row.far, fighters)' in reinforcement
    assert 'send(' not in project and 'queue_production(' not in project
    result = {'scope':'S0 source sentinels / archived SDK declaration check only', 'sdk_property_count':len(props),
              'shared_adapter_distinct_property_references':len(used), 'all_referenced_properties_declared':True,
              'layer_values':{'Surface':1,'Ground':2,'Air':3},'visible_query_and_production_wiring':'pass',
              'native_engine_semantics':'not revalidated; engine ZIP not in current input', 'rust_compile':'not run'}
    print(json.dumps(result,indent=2))

if __name__ == '__main__':
    main()
