"""Check the uploaded engine/SDK source witnesses used by the Defense adapter.
Does not access the historical commit, compile, execute a guest or play a match.
"""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile
from verify_m03c_native_contract import check, read

def verify(engine: Path, sdk: Path) -> dict:
    inherited=check(engine,sdk)
    with ZipFile(engine) as e, ZipFile(sdk) as s:
        host=read(e,'src/sim/ext_modules/mod.rs')
        props=read(e,'src/sim/ext_modules/props.rs')
        orders=read(e,'src/sim/ext_modules/orders.rs')
        sdk_props=read(s,'rust/vera20k-sdk/src/props.rs')
        house=host.split('fn house_property(',1)[1].split('fn ',1)[0]
        assert 'type_ref(NAME_COUNTRY, u32::from(country.0))' in house
        assert '"PowerOutput" => i64::from(output)' in house
        assert '"PowerDrain" => i64::from(drain)' in house
        assert '"PowerOutage" =>' not in house
        assert 'NAME_COUNTRY => u16::try_from(id)' in host
        assert '"Range" => i64::from(weapon.range_leptons)' in props
        assert '(12, Target::Cell(x, y), Some(id)) => C::PlaceReadyBuilding(id, x, y)' in orders
        assert 'C::PlaceReadyBuilding(id, rx, ry) => vec![Command::PlaceReadyBuilding' in orders
        for p in ['Country','PowerOutput','PowerDrain','Range','Buildable','Placeable']:
            assert f'pub const {p}: Prop' in sdk_props
        # Locate the native engine category-specific placement source rather
        # than assume the SDK method name proves Defense is routed.
        world=read(e,'src/sim/world/world_commands.rs')
        native=read(e,'src/sim/production/production_placement.rs')
        assert 'Command::PlaceReadyBuilding { type_id, rx, ry } =>' in world
        assert 'production::ProductionPlacement::Building {' in world
        building=native.split('ProductionPlacement::Building { type_id, cell } => {',1)[1].split('ProductionPlacement::Mobile',1)[0]
        assert 'production_category_for_object(object)' in building
        witnesses=['src/sim/world/world_commands.rs','src/sim/production/production_placement.rs']
    return {
        'evidence_level':'source-only',
        'engine_sha256':inherited['engine_sha256'],
        'sdk_sha256':inherited['sdk_sha256'],
        'checked_abi_properties':inherited['matched_property_ids'],
        'country_handle':'native typed Country, not a side index',
        'range_unit':'leptons',
        'house_power':'effective native output/drain',
        'house_blackout_property_supported':False,
        'defense_queue_routing':inherited['defense_routing'],
        'place_ready_building_witnesses':witnesses,
        'historical_revision_verified':False,
        'native_execution_verified':False
    }

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('engine',type=Path)
    p.add_argument('sdk',type=Path)
    a=p.parse_args()
    print(json.dumps(verify(a.engine,a.sdk),indent=2))
