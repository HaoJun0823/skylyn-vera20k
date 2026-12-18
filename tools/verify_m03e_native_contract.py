"""Source-only witness checks for M03E; no live engine or SDK execution."""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile
from verify_m03d_native_contract import verify as previous
from verify_m03c_native_contract import read

def verify(engine: Path, sdk: Path) -> dict:
    inherited = previous(engine, sdk)
    with ZipFile(engine) as e, ZipFile(sdk) as s:
        host = read(e, 'src/sim/ext_modules/mod.rs')
        cells = read(e, 'src/sim/ext_modules/cells.rs')
        props = read(e, 'src/sim/ext_modules/props.rs')
        orders = read(e, 'src/sim/ext_modules/orders.rs')
        sp = read(s, 'rust/vera20k-sdk/src/props.rs')
        assert 'self.read_in(reference, prop, View::default())' in host
        assert '"Revealed" => match self.viewpoint(view)' in cells
        assert '"Water" => MovementZone::Water' in cells
        assert '"Float" => SpeedType::Float' in cells
        for witness in ['"Armor" => object.armor_id().index() as i64',
                        '"Strength" => i64::from(object.strength)',
                        '"Damage" => i64::from(weapon.damage)',
                        '"ROF" => i64::from(weapon.rof)',
                        '"Burst" => i64::from(weapon.burst)',
                        '"Naval" => ProductionCategory::Ship',
                        '"Aircraft" => ProductionCategory::Aircraft']:
            assert witness in props, witness
        assert '4 => ProductionCategory::Ship' in orders
        assert '5 => ProductionCategory::Aircraft' in orders
        obj = host.split('fn find_objects(', 1)[1].split('fn find_modifiers(', 1)[0]
        for witness in ['EntityCategory::Aircraft', 'store.owned_ids(owner, category)',
                        'self.passes(reference, query)?']:
            assert witness in obj, witness
        names = ['Revealed', 'Passable_Float', 'BridgeDeck', 'Zone_Water',
                 'Zone_WaterBeach', 'Health', 'HealthPercent', 'Armor', 'Strength',
                 'Burst', 'ROF', 'Damage', 'Range', 'MinimumRange', 'Target',
                 'Ammo', 'Mission', 'Passengers', 'Buildable', 'Placeable']
        for p in names:
            assert f'pub const {p}: Prop' in sp, p
    return dict(evidence_level='S0 source-only',
                engine_sha256=inherited['engine_sha256'], sdk_sha256=inherited['sdk_sha256'],
                matched_properties=inherited['checked_abi_properties'],
                auxiliary_properties=names, ship_take_product_index=4, aircraft_take_product_index=5,
                direct_revealed_has_explicit_viewpoint=False,
                find_objects_owned_aircraft_index=True,
                limbo_stock_live_verified=False, historical_revision_verified=False,
                native_execution_verified=False)

if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('engine',type=Path)
    p.add_argument('sdk',type=Path)
    a=p.parse_args()
    print(json.dumps(verify(a.engine,a.sdk), indent=2))
