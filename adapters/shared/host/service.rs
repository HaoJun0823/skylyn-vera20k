use super::*;
use skylyn::ra2::{
    l0::{
        plan_policy::BuildPlanItem as Item,
        special_buildings::{Buildability, HarvesterCandidate, harvester},
    },
    runtime::service::{District, Field},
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
    let ty = client::get(me, product).ok()?;
    Some(
        match (
            client::get(me, queued).ok()?,
            client::get(me, ready).ok()?,
            ty,
        ) {
            (0, 0, 0) => Line::Empty,
            (1, 0, t) if t != 0 => Line::Busy(t),
            (1, 1, t) if t != 0 => Line::Ready(t),
            _ => Line::Contested,
        },
    )
}
fn xy(c: Cell) -> (u16, u16) {
    (c.x(), c.y())
}
pub(super) fn empty(u: Techno) -> bool {
    idle(u) && client::get(u, Prop::Storage) == Ok(0) && client::get(u, Prop::Deployed) == Ok(0)
}
fn zone(ty: TypeRef) -> Option<Prop> {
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
pub(super) fn district(
    me: House,
    assets: &[Asset],
    auth: &Authority,
    cash: i64,
    plan_economy: bool,
) -> Option<District> {
    let vehicle = vehicle(me)?;
    let mut d = District {
        vehicle,
        truck: None,
        roster: None,
        fields: BTreeMap::new(),
        working: vec![],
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
    if plan_economy
        && (trucks.is_empty() || AUTONOMOUS && trucks.len() < bays.len() * 2 && cash >= 2500)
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
    if !plan_economy {
        return Some(d);
    }
    for m in trucks {
        if !m.ready || !auth.permits(m.id, Domain::Forces) {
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
