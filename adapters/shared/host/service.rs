use super::*;
use skylyn::ra2::{
    l0::{
        plan_policy::BuildPlanItem as Item,
        special_buildings::{Buildability, HarvesterCandidate, harvester},
    },
    runtime::service::{District, Field, OreEvidence},
};
pub(super) fn vehicle(me: House) -> Option<Line> {
    read_line(
        me,
        Prop::Factory_Vehicle_Type,
        Prop::Factory_Vehicle_Queued,
        Prop::Factory_Vehicle_Ready,
    )
}
pub(super) fn read_line(me: House, product: Prop, queued: Prop, ready: Prop) -> Option<Line> {
    Some(Line::from_native(client::get(me, product).ok()?,
        client::get(me, queued).ok()?, client::get(me, ready).ok()?))
}
pub(super) fn naval(me: House) -> Option<Line> {
    read_line(me, Prop::Factory_Naval_Type, Prop::Factory_Naval_Queued, Prop::Factory_Naval_Ready)
}
pub(super) fn aircraft(me: House) -> Option<Line> {
    read_line(me, Prop::Factory_Aircraft_Type, Prop::Factory_Aircraft_Queued, Prop::Factory_Aircraft_Ready)
}
pub(super) fn defense(me:House)->Option<Line> {
    read_line(me,Prop::Factory_Defense_Type,Prop::Factory_Defense_Queued,Prop::Factory_Defense_Ready)
}
pub(super) fn auxiliary(me: House) -> AuxiliaryLines {
    AuxiliaryLines {
        defense: defense(me).unwrap_or(Line::Contested),
        naval: naval(me).unwrap_or(Line::Contested),
        aircraft: aircraft(me).unwrap_or(Line::Contested),
    }
}
fn xy(c: Cell) -> (u16, u16) {
    (c.x(), c.y())
}
pub(super) fn empty(u: Techno) -> bool {
    idle(u) && client::get(u, Prop::Storage) == Ok(0) && client::get(u, Prop::Deployed) == Ok(0)
}
pub(super) fn zone(ty: TypeRef) -> Option<Prop> {
    let mut buf = [0; 128];
    let name = client::name_of(NameKind::TechnoType, ty.id(), &mut buf).ok()?;
    match rule(name, "MovementZone")?.to_ascii_lowercase().as_str() {
        "crusher" => Some(Prop::Zone_Crusher),
        "normal" => Some(Prop::Zone_Normal),
        "destroyer" => Some(Prop::Zone_Destroyer),
        _ => None,
    }
}
pub(super) fn reachable(from: Cell, to: Cell, zone: Prop) -> bool {
    if !native_mineral_view_available() { return false; }
    client::get(to, Prop::Ore).is_ok_and(|x| x > 0)
        && client::get(to, Prop::Obstructed) == Ok(0)
        && client::get(from, Prop::BridgeDeck) == Ok(0)
        && client::get(to, Prop::BridgeDeck) == Ok(0)
        && client::get(from, zone).is_ok_and(|z| z > 0 && client::get(to, zone) == Ok(z))
}
pub(super) fn legal(u: Techno, t: TypeRef, c: Cell) -> bool {
    empty(u)
        && zone(t).is_some_and(|z| {
            client::get(u, Prop::Cell).is_ok_and(|from| reachable(Cell(from), c, z))
        })
}
/// One bounded visible ore query per requested survey. Use a known miner's
/// movement zone and the nearest live bay. Currency Ore > 0 proves a mineral
/// tile but not its growth stage, so count each distinct tile as one stage.
/// This is a lower-bound proxy, not the historical whole-map survey.
pub(super) fn ore_evidence(me: House, assets: &[Asset], now: u64) -> Option<OreEvidence> {
    if !native_mineral_view_available() { return None; }
    let mut bays: Vec<_> = assets.iter().filter(|a| a.ready && a.role == Role::Building(Item::Refinery)).collect();
    bays.sort_unstable_by_key(|a| a.id);
    let miner = assets.iter().filter(|a| a.role == Role::Truck).min_by_key(|a| a.id)?;
    let from = Cell(miner.cell.0);
    let z = zone(TypeRef(miner.ty))?;
    let zone_id = client::get(from, z).ok()?;
    if zone_id <= 0 || client::get(from, Prop::BridgeDeck) != Ok(0) { return None; }
    let distance = |a: Cell, b: Cell| skylyn::ra2::l0::site_risk::cell_distance(xy(a), xy(b));
    let bay = bays.iter().min_by_key(|a| (distance(from, Cell(a.cell.0)), a.id))?;
    let raw = pages::<256>(Find::cells().near(Cell(bay.cell.0), 24*256)
        .seen_by(me).where_prop(Prop::Ore, Op::Gt, 0), 1);
    if raw.incomplete.is_some_and(|r| r != Incomplete::PageLimit) { return None; }
    let mut complete = raw.incomplete.is_none() && bays.len() == 1;
    let mut lower_stock = 0u32;
    let mut haul = 0u32;
    for h in raw.handles {
        if client::budget_left() < 220_000 { complete = false; break; }
        let c = Cell(h);
        let (Ok(value), Ok(blocked), Ok(deck), Ok(zone)) = (client::get(c, Prop::Ore),
            client::get(c, Prop::Obstructed), client::get(c, Prop::BridgeDeck), client::get(c, z))
        else { complete = false; continue; };
        if value <= 0 || blocked != 0 || deck != 0 || zone != zone_id { continue; }
        let d = bays.iter().map(|a| distance(c, Cell(a.cell.0))).min()?;
        if d <= 24 {
            lower_stock = lower_stock.saturating_add(1);
            haul = haul.saturating_add(d as u32);
        }
    }
    Some(OreEvidence { at: now, bays: bays.iter().map(|a| a.id).collect(), lower_stock,
        mean_distance: haul.checked_div(lower_stock).unwrap_or(0), complete })
}
fn bay_waiting(assets: &[Asset]) -> Option<usize> {
    let mut returning = BTreeMap::<i64, usize>::new();
    for miner in assets.iter().filter(|a| a.role == Role::Truck) {
        if client::budget_left() < MIN_BUDGET * 2 { return None; }
        let unit = Techno(miner.id.native);
        let cargo = client::get(unit, Prop::Storage).ok()?;
        if cargo < 0 { return None; }
        if cargo == 0 { continue; }
        let dest = client::get(unit, Prop::Destination).ok()?;
        if let Some(bay) = assets.iter().find(|a| a.ready
            && a.role == Role::Building(Item::Refinery) && a.id.native == dest)
        {
            if skylyn::ra2::l0::site_risk::cell_distance(
                xy(Cell(bay.cell.0)), xy(Cell(miner.cell.0))) <= 7
            {
                *returning.entry(dest).or_default() += 1;
            }
        }
    }
    Some(returning.values().map(|n| n.saturating_sub(1)).sum())
}
pub(super) fn district(
    me: House,
    assets: &[Asset],
    auth: &Authority,
    cash: i64,
    plan_economy: bool,
    shared_truck_quote: bool,
    stalled:&[ActorId],
) -> Option<District> {
    let vehicle = vehicle(me)?;
    let mut d = District {
        vehicle,
        truck: None,
        roster: None,
        fields: BTreeMap::new(),
        working: vec![],
        ore: None,
        bay_waiting: None,
    };
    let bays: Vec<_> = assets
        .iter()
        .filter(|a| a.role == Role::Building(Item::Refinery) && a.ready)
        .map(|a| xy(Cell(a.cell.0)))
        .collect();
    if bays.is_empty() {
        return Some(d);
    }
    let trucks: Vec<_> = assets.iter().filter(|a| a.role == Role::Truck).collect();
    if plan_economy && !shared_truck_quote
        && (trucks.is_empty() || AUTONOMOUS && trucks.len() < bays.len().saturating_mul(3) && cash >= 2500)
        && vehicle == Line::Empty
        && assets.iter().any(|a| {
            a.role == Role::Building(Item::Weapons)
                && a.ready
                && auth.permits(a.id, Domain::Production)
        })
    {
        let mut choices = vec![];
        for raw in collect(
            Find::types(TypeRef::any(NameKind::TechnoType))
                .seen_by(me)
                .where_prop(Prop::Buildable, Op::Eq, 1)
                .where_prop(Prop::Category, Op::Eq, Category::Vehicle as i64),
        )
        .unwrap_or_default()
        {
            if client::budget_left() < MIN_BUDGET {
                return None;
            }
            let t = TypeRef(raw);
            if classify(t)? == Role::Truck
                && client::get(t, Prop::Cost).is_ok_and(|c| c > 0 && c <= cash)
            {
                choices.push(HarvesterCandidate {
                    type_id: raw,
                    is_vehicle: true,
                    resource_gatherer: true,
                    buildability: Buildability::Yes,
                    house_owns: true,
                    producer_available: true,
                });
            }
        }
        d.truck = harvester(&choices).and_then(|ty| {
            client::get(TypeRef(ty), Prop::Cost)
                .ok()
                .map(|cost| (ty, cost))
        });
    }
    // Legacy miner_queue counts excess *loaded* miners with the same own
    // resource destination within seven cells. Destination is a tagged
    // native reference: only exact own live refinery handles qualify.
    // A cell reference or a different object is not a bay.
    if AUTONOMOUS {
        d.bay_waiting = bay_waiting(assets);
    }
    let mut traffic = BTreeMap::new();
    for m in &trucks {
        let u = Techno(m.id.native);
        if client::get(u, Prop::Mission) == Ok(Mission::Harvest as i64) {
            d.working.push(m.id);
            if let Ok(dest) = client::get(u, Prop::Destination) {
                *traffic.entry(dest).or_insert(0usize) += 1
            }
        }
    }
    // Keep native mining missions, production, cargo and bay accounting.
    // Only the optional explicit mineral-target chooser is quarantined.
    if !plan_economy || !native_mineral_view_available() {
        return Some(d);
    }
    for m in trucks {
        if (!m.ready&&!stalled.contains(&m.id)) || !auth.permits(m.id, Domain::Forces) {
            continue;
        }
        if client::budget_left() < MIN_BUDGET * 2 {
            break;
        }
        let Some(z) = zone(TypeRef(m.ty)) else {
            continue;
        };
        let from = Cell(m.cell.0);
        let mut q = Find::cells()
            .near(from, 24 * 256)
            .seen_by(me)
            .where_prop(Prop::Ore, Op::Gt, 0);
        let mut page = [0; 24];
        let mut fields = vec![];
        let Ok((n, _)) = read_page(&mut q, &mut page, 0) else {
            break;
        };
        for &raw in page.get(..n)? {
            if client::budget_left() < MIN_BUDGET * 2 {
                break;
            }
            let c = Cell(raw);
            if raw == NO_HANDLE || !reachable(from, c, z) {
                continue;
            }
            let haul = bays
                .iter()
                .map(|&b| skylyn::ra2::l0::site_risk::cell_distance(xy(c), b))
                .min()?;
            if haul <= 24 {
                fields.push(Field {
                    cell: CellKey(raw),
                    xy: xy(c),
                    haul,
                    workers: traffic.get(&raw).copied().unwrap_or(0),
                })
            }
        }
        if !fields.is_empty() {
            d.fields.insert(m.id, (xy(from), fields));
        }
    }
    Some(d)
}
