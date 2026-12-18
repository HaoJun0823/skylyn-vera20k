"""Source-only ABI cross-check against the user-provided engine and SDK ZIPs.

Verifies property names/numbers and the precise original native source
witnesses used by M03C. This is not a build, host call, or game test, and does
not prove that either ZIP represents the historical v4 or locked SDK commit.
"""
import argparse
import hashlib
import json
import re
from pathlib import Path
from zipfile import ZipFile


def read(z: ZipFile, suffix: str) -> str:
    paths = [n for n in z.namelist() if n.endswith('/' + suffix)]
    if len(paths) != 1:
        raise ValueError(f'{suffix}: expected one path, got {paths}')
    return z.read(paths[0]).decode('utf-8')


def check(engine: Path, sdk: Path) -> dict:
    with ZipFile(engine) as e, ZipFile(sdk) as s:
        abi = read(e, 'crates/wasm-ext/abi/src/lib.rs')
        props = read(s, 'rust/vera20k-sdk/src/props.rs')
        array = abi.split('pub const PROPERTIES:', 1)[1].split('];', 1)[0]
        native = re.findall(r'"([^"\n]+)"', re.sub(r'//[^\n]*', '', array))
        defs = re.findall(r'pub const (\w+): Prop = Prop\((\d+)\)', props)
        assert len(defs) == len(native) == 243
        assert len({int(i) for _, i in defs}) == len(defs)
        assert all(native[int(i)] == n.replace('_', '.') for n, i in defs)
        factory = read(e, 'src/sim/ext_modules/props.rs')
        orders = read(e, 'src/sim/ext_modules/orders.rs')
        cells = read(e, 'src/sim/ext_modules/cells.rs')
        tiberium = read(e, 'src/map/tiberium_cell.rs')
        routing = read(e, 'src/sim/production/routing.rs')
        assert 'i64::from(factory.object.is_some()) + factory.queue.len() as i64' in factory
        assert 'i64::from(factory.complete_object().is_some())' in factory
        assert 'C::TakeProduct(kind) => vec![Command::PlaceProducedMobile' in orders
        for i, category in [(2, 'Infantry'), (3, 'Vehicle'), (4, 'Ship'), (5, 'Aircraft')]:
            assert f'{i} => ProductionCategory::{category}' in orders
        assert '"Ore" =>' in cells and 'tiberium_value(' in cells
        assert '.wrapping_mul(i32::from(overlay_data).wrapping_add(1))' in tiberium
        assert 'Some(BuildCategory::Combat) => ProductionCategory::Defense' in routing
        return {
            'evidence_level': 'source-only',
            'engine_sha256': hashlib.sha256(engine.read_bytes()).hexdigest(),
            'sdk_sha256': hashlib.sha256(sdk.read_bytes()).hexdigest(),
            'matched_property_ids': len(defs),
            'factory_lanes': {k: {f: native.index(f'Factory.{k}.{f}') for f in ['Type','Progress','Ready','Queued']}
                for k in ['Building','Defense','Infantry','Vehicle','Naval','Aircraft']},
            'native_take_product': {'Infantry':2,'Vehicle':3,'Naval':4,'Aircraft':5},
            'ore_semantics': 'credit value * (overlay_data + 1); not raw density',
            'factory_queued_semantics': 'current plus queue length, not bool',
            'defense_routing': 'Building with BuildCat=Combat',
            'historical_revision_verified': False,
            'native_execution_verified': False,
        }


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('engine', type=Path)
    p.add_argument('sdk', type=Path)
    args = p.parse_args()
    print(json.dumps(check(args.engine, args.sdk), indent=2))
