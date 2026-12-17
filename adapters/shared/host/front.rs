use super::*;
use skylyn::ra2::runtime::front::{Contact, Front, Unit};
use vera20k_sdk::Relation;
fn xy(c: Cell) -> (u16, u16) {
    (c.x(), c.y())
}
fn visible_enemies(me: House) -> Find {
    Find::objects()
        .seen_by(me)
        .where_prop(Prop::OnMap, Op::Eq, 1)
        .where_prop(Prop::Visible, Op::Eq, 1)
        .where_prop(Prop::HealthPercent, Op::Gt, 0)
        .where_prop(Prop::Relation, Op::Eq, Relation::Enemy as i64)
}

pub(super) fn contacts(me: House) -> Option<(Vec<Contact>, bool)> {
    let scan = pages::<24>(visible_enemies(me), if AUTONOMOUS { 2 } else { 4 });
    if matches!(scan.incomplete, Some(Incomplete::InvalidPage)) {
        return None;
    }
    let mut complete = scan.incomplete.is_none();
    let mut out = Vec::new();
    for target in scan.handles {
        if client::budget_left() < if AUTONOMOUS { 155_000 } else { MIN_BUDGET } {
            complete = false;
            break;
        }
        let t = Techno(target);
        let category = client::get(t, Prop::Category).ok()?;
        if ![Category::Building, Category::Infantry, Category::Vehicle]
            .iter()
            .any(|&k| k as i64 == category)
        {
            continue;
        }
        let c = Cell(client::get(t, Prop::Cell).ok()?);
        if c.0 != NO_HANDLE {
            out.push(Contact {
                target,
                cell: CellKey(c.0),
                xy: xy(c),
                building: category == Category::Building as i64,
            });
        }
    }
    Some((out, complete))
}
pub(super) fn ready(u: Techno) -> bool {
    idle(u)
        && client::get(u, Prop::Deployed) == Ok(0)
        && unselected(u)
        && client::get(u, Prop::PassengerCount) == Ok(0)
        && client::get(u, Prop::OnBridge) == Ok(0)
}
pub(super) fn survey(
    me: House,
    grant: Delegation,
    assets: &[Asset],
    roster: &skylyn::ra2::runtime::reinforce::Roster,
    auth: &mut Authority,
    sampled: Option<(Vec<Contact>, bool)>,
) -> Option<Front> {
    let bases = assets
        .iter()
        .filter(|a| a.role == Role::Yard && a.ready)
        .map(|a| xy(Cell(a.cell.0)))
        .collect();
    let (contacts, complete) = match sampled {
        Some(frame) => frame,
        None => contacts(me)?,
    };
    let mut units = vec![];
    for &(id, ty, _) in &roster.mobile {
        if client::budget_left() < if AUTONOMOUS { 155_000 } else { MIN_BUDGET } {
            return None;
        }
        let u = Techno(id.native);
        if !grant.allows_entity(Domain::Forces, grouped(u))
            || !client::get(TypeRef(ty), Prop::Speed).is_ok_and(|s| s > 0)
        {
            continue;
        }
        let c = Cell(client::get(u, Prop::Cell).ok()?);
        if c.0 == NO_HANDLE {
            continue;
        }
        auth.allowed.insert((id, Domain::Forces));
        let hp = u16::try_from(client::get(u, Prop::HealthPercent).ok()?)
            .ok()?
            .min(100)
            * 10;
        let interruptible = free(u);
        let posts = if complete && hp < 1000 && interruptible && client::budget_left() > 260_000 {
            posts(u, TypeRef(ty), c)
        } else {
            vec![]
        };
        let target = if AUTONOMOUS && !contacts.is_empty() {
            client::get(u, Prop::Target)
                .ok()
                .filter(|&t| contacts.iter().any(|c| c.target == t))
        } else {
            None
        };
        let firing = target.is_some() && client::get(u, Prop::CanFireAtTarget) == Ok(1);
        let target = target.filter(|_| client::get(u, Prop::TargetInRange) == Ok(1));
        units.push(Unit {
            target,
            firing,
            hp,
            posts,
            interruptible,
            id,
            ty,
            xy: xy(c),
            idle: ready(u),
        });
    }
    let points =
        if AUTONOMOUS && client::budget_left() > MIN_BUDGET && client::frame().rem_euclid(120) < 30
        {
            (0..8)
                .filter_map(|i| {
                    client::get(vera20k_sdk::Waypoint::number(i), Prop::Cell)
                        .ok()
                        .filter(|&c| c != NO_HANDLE)
                        .map(|c| (CellKey(c), xy(Cell(c))))
                })
                .collect()
        } else {
            vec![]
        };
    Some(Front {
        points,
        units,
        bases,
        contacts,
        complete,
    })
}
pub(super) fn valid(
    me: House,
    u: Techno,
    t: TypeRef,
    goal: Contact,
    frame: Option<&Front>,
) -> bool {
    if !ready(u) || reinforce::profile(t).is_none() {
        return false;
    }
    if AUTONOMOUS {
        // This snapshot was captured in the same callback. No simulation
        // advance or earlier submission can invalidate its visibility test.
        return frame.is_some_and(|f| f.contacts.contains(&goal))
            && client::get(Techno(goal.target), Prop::Cell) == Ok(goal.cell.0)
            && client::get(Techno(goal.target), Prop::OnMap) == Ok(1);
    }
    // Object cursors are native IDs. Seek the exact current sighting, using a
    // bounded spatial query so preflight does not rescan the full enemy list.
    let mut query = visible_enemies(me).near(Cell(goal.cell.0), 2 * 256);
    let mut candidate = [NO_HANDLE; 1];
    read_page(&mut query, &mut candidate, goal.target)
        .is_ok_and(|(count, _)| count == 1 && candidate[0] == goal.target)
        && client::get(Techno(goal.target), Prop::Cell) == Ok(goal.cell.0)
}
use skylyn::ra2::runtime::front::rotation::Post;
fn free(u: Techno) -> bool {
    unselected(u)
        && client::get(u, Prop::PassengerCount) == Ok(0)
        && client::get(u, Prop::Deployed) == Ok(0)
        && client::get(u, Prop::OnBridge) == Ok(0)
        && (idle(u) || client::get(u, Prop::Mission) == Ok(Mission::AttackMove as i64))
}
fn ground(t: TypeRef) -> Option<(Prop, Prop)> {
    let mut buf = [0; 128];
    let name = client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()?;
    let zone = match rule(name, "MovementZone")?.to_ascii_lowercase().as_str() {
        "normal" => Prop::Zone_Normal,
        "crusher" => Prop::Zone_Crusher,
        "infantry" => Prop::Zone_Infantry,
        "destroyer" => Prop::Zone_Destroyer,
        _ => return None,
    };
    let pass = match rule(name, "SpeedType")?.to_ascii_lowercase().as_str() {
        "track" => Prop::Passable_Track,
        "wheel" => Prop::Passable_Wheel,
        "foot" => Prop::Passable_Foot,
        _ => return None,
    };
    Some((zone, pass))
}
fn posts(u: Techno, t: TypeRef, from: Cell) -> Vec<Post> {
    let Some((zone, pass)) = ground(t) else {
        return vec![];
    };
    let Ok(z) = client::get(from, zone) else {
        return vec![];
    };
    if z <= 0 || !free(u) {
        return vec![];
    }
    let mut out = vec![];
    for (dx, dy) in [
        (4, 0),
        (-4, 0),
        (0, 4),
        (0, -4),
        (3, 3),
        (-3, 3),
        (-3, -3),
        (3, -3),
    ] {
        if client::budget_left() < if AUTONOMOUS { 155_000 } else { MIN_BUDGET } {
            break;
        }
        let (Some(x), Some(y)) = (
            from.x().checked_add_signed(dx),
            from.y().checked_add_signed(dy),
        ) else {
            continue;
        };
        let c = Cell::at(x, y);
        if client::get(c, Prop::Revealed) == Ok(1)
            && client::get(c, Prop::BridgeDeck) == Ok(0)
            && client::get(c, Prop::Obstructed) == Ok(0)
            && client::get(c, pass) == Ok(1)
            && client::get(c, zone) == Ok(z)
        {
            out.push(Post {
                cell: CellKey(c.0),
                xy: (x, y),
            })
        }
    }
    out
}
pub(super) fn withdrawal(u: Techno, t: TypeRef, post: Post) -> bool {
    client::get(u, Prop::Cell)
        .is_ok_and(|raw| raw != NO_HANDLE && posts(u, t, Cell(raw)).contains(&post))
}
