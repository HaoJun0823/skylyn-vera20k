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

pub(super) fn contacts(me: House) -> Option<(Vec<Contact>, bool, Vec<skylyn::ra2::runtime::mobility::Contact>,Vec<skylyn::ra2::runtime::aux_production::Contact>)> {
    let scan = pages::<24>(visible_enemies(me), if AUTONOMOUS { 2 } else { 4 });
    if matches!(scan.incomplete, Some(Incomplete::InvalidPage)) {
        return None;
    }
    let mut complete = scan.incomplete.is_none();
    let mut out = Vec::new();
    let mut air = Vec::new();
    let mut sea = Vec::new();
    for target in scan.handles {
        if client::budget_left() < if AUTONOMOUS { 155_000 } else { MIN_BUDGET } {
            complete = false;
            break;
        }
        let t = Techno(target);
        let category = client::get(t, Prop::Category).ok()?;
        if category==Category::Aircraft as i64 {
            let c=Cell(client::get(t,Prop::Cell).ok()?);
            if c.0!=NO_HANDLE {
                match (client::get(t,Prop::Type),client::get(t,Prop::Health)){
                    (Ok(ty),Ok(hp)) if ty!=NO_HANDLE&&hp>0=>air.push(skylyn::ra2::runtime::mobility::Contact{
                        id:target,ty,hp,at:Post{cell:CellKey(c.0),xy:xy(c)},
                        domain:skylyn::ra2::runtime::mobility::TargetDomain::Air,building:false}),
                    _=>{
                        // Preserve the positive air-defense sighting even if
                        // its detailed mobility facts are unavailable.
                        complete=false;
                        air.push(skylyn::ra2::runtime::mobility::Contact{id:target,ty:0,hp:0,
                            at:Post{cell:CellKey(c.0),xy:xy(c)},
                            domain:skylyn::ra2::runtime::mobility::TargetDomain::Air,building:false});
                    }
                }
            }else{complete=false;}
            continue; // Not a ground engagement candidate.
        }
        if ![Category::Building, Category::Infantry, Category::Vehicle]
            .iter()
            .any(|&k| k as i64 == category)
        {
            continue;
        }
        if AUTONOMOUS && category==Category::Vehicle as i64 {
            let Some(ty)=client::get(t,Prop::Type).ok() else{complete=false;continue;};
            match aux_production::sea_type(ty){
                Some(true)=>{
                    if let Ok(now)=u64::try_from(client::frame()){
                        if let Some(c)=aux_production::contact(t,ty,now){sea.push(c);}else{complete=false;}
                    }
                    continue; // Maritime observations are not land attack targets.
                }
                Some(false)=>{},
                None=>{complete=false;continue;}
            }
        }
        let c = Cell(client::get(t, Prop::Cell).ok()?);
        if c.0 != NO_HANDLE {
            let (ty,hp)=if AUTONOMOUS {
                match (client::get(t,Prop::Type),client::get(t,Prop::Health)){
                    (Ok(ty),Ok(hp)) if ty!=NO_HANDLE&&hp>0=>(ty,hp),
                    _=>{complete=false;continue;}
                }
            }else{(0,0)};
            out.push(Contact {
                target,ty,hp,
                cell: CellKey(c.0),
                xy: xy(c),
                building: category == Category::Building as i64,
            });
        }else{complete=false;}
    }
    Some((out, complete, air, sea))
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
    sampled: Option<(Vec<Contact>, bool, bool)>,
    priorities: &[ActorId],
    objectives: &[(ActorId,i64)],
    recon_goals: &[Post],
    memory_goals: &[Post],
    captured:&[skylyn::ra2::runtime::specialist::CapturedSite],
    own:&[(ActorId,i64)],
    ground_review:bool,now: u64,
) -> Option<Front> {
    let mut bases:Vec<_> = assets
        .iter()
        .filter(|a| a.ready && (a.role == Role::Yard || AUTONOMOUS && matches!(
            a.role, Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Refinery
                |skylyn::ra2::l0::plan_policy::BuildPlanItem::Weapons
                |skylyn::ra2::l0::plan_policy::BuildPlanItem::Barracks
                |skylyn::ra2::l0::plan_policy::BuildPlanItem::Power))))
        .map(|a| xy(Cell(a.cell.0)))
        .collect();
    // Recent completed captures are defense anchors, not additional yards
    // or inferred economic capacity. A currently lost/replaced prize is
    // never resurrected from its remembered raw handle.
    if AUTONOMOUS{
        for s in captured.iter().take(8){
            if client::budget_left()<MIN_BUDGET+55_000{break;}
            let u=Techno(s.id.native);
            if now<s.until&&own.contains(&(s.id,s.ty))
                &&client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(s.ty)
                &&client::get(u,Prop::OnMap)==Ok(1)&&client::get(u,Prop::Category)==Ok(Category::Building as i64)
                &&client::get(u,Prop::Cell)==Ok(s.at.cell.0)&&client::get(u,Prop::UnderConstruction)==Ok(0)
                &&client::get(u,Prop::HealthPercent).is_ok_and(|h|h>0)&&!bases.contains(&s.at.xy){
                bases.push(s.at.xy);
            }
        }
    }
    let (contacts, complete, other_hazards) = match sampled {
        Some(frame) => frame,
        None => { let (ground, complete, air, sea) = contacts(me)?; (ground,complete,!air.is_empty()||!sea.is_empty()) },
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
        let interruptible = if AUTONOMOUS { engagement::interruptible(u) } else { free(u) };
        let native=if AUTONOMOUS { engagement::native_basic(u) } else { None };
        let idle_now=if AUTONOMOUS {native.is_some_and(|n|n.mission==skylyn::ra2::runtime::front::tactical::Mission::Idle)}else{idle(u)};
        let posts = if !AUTONOMOUS && complete && hp < 1000 && interruptible && client::budget_left() > 260_000 {
            posts(u, TypeRef(ty), c)
        } else {
            vec![]
        };
        let target=native.filter(|n|n.target_in_range==Some(true))
            .map(|n|n.target).filter(|&t| contacts.iter().any(|c|c.target==t));
        let firing=native.is_some_and(|n|n.can_fire==Some(true) && target.is_some());
        units.push(Unit {
            target,
            firing,
            hp,
            posts,
            interruptible,
            id,
            ty,
            xy: xy(c),
            cell:CellKey(c.0),
            native,
            tactical:None,
            idle: if AUTONOMOUS {idle_now&&interruptible} else {ready(u)},
        });
    }
    // Only legal waypoint coordinates and known coordinate objectives; a
    // successful Obstructed read is sight-gated in the archived cell ACL.
    // Revealed alone is NOT fresh sight, and a positive read is not a kill.
    let mut points:Vec<_> =
        if AUTONOMOUS && client::budget_left() > 165_000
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
    if AUTONOMOUS{
        campaign::add_memory_points(&mut points,memory_goals);
        if complete&&!other_hazards&&!ground_review&&client::budget_left()>=255_000{
            for p in campaign::frontier(&units,&bases,now){if !points.contains(&p){points.push(p);}}
        }
    }
    let mut scout_seen=vec![];
    if AUTONOMOUS {
        for cell in points.iter().map(|p|p.0).chain(recon_goals.iter().map(|p|p.cell)) {
            if client::budget_left()<160_000{break;}
            if !scout_seen.contains(&cell) && client::get(Cell(cell.0),Prop::Revealed)==Ok(1)
                && client::get(Cell(cell.0),Prop::Obstructed).is_ok(){
                scout_seen.push(cell);
            }
        }
        let want_recon=complete&&!other_hazards&&(points.iter().any(|p|!scout_seen.contains(&p.0))||!recon_goals.is_empty());
        engagement::project(&mut units,&contacts,complete&&!other_hazards,now,priorities,objectives,want_recon,ground_review);
    }
    Some(Front {
        points,
        units,
        bases,
        contacts,
        complete,
        scout_seen,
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
pub(super) fn ground(t: TypeRef) -> Option<(Prop, Prop)> {
    let mut buf = [0; 128];
    let name = client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()?;
    if AUTONOMOUS && !rule(name,"MovementRestrictedTo")?.is_empty(){return None;}
    let zone = match rule(name, "MovementZone")?.to_ascii_lowercase().as_str() {
        "normal" => Prop::Zone_Normal,
        "" if AUTONOMOUS => Prop::Zone_Normal,
        "crusher" => Prop::Zone_Crusher,
        "infantry" => Prop::Zone_Infantry,
        "destroyer" => Prop::Zone_Destroyer,
        _ => return None,
    };
    let pass = match rule(name, "SpeedType")?.to_ascii_lowercase().as_str() {
        "track" => Prop::Passable_Track,
        "wheel" => Prop::Passable_Wheel,
        "foot" => Prop::Passable_Foot,
        "" if AUTONOMOUS && client::get(t,Prop::Category)==Ok(Category::Infantry as i64) => Prop::Passable_Foot,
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
