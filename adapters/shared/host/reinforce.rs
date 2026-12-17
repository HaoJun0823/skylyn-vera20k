//! Visible mobile roster and currently buildable ground forces.
use super::*;
use skylyn::ra2::{
    l0::roles::{ObjectKind, RuleUnit, army},
    runtime::reinforce::{Candidate, Product, Roster},
};
pub(super) fn infantry(me: House) -> Option<Line> {
    service::read_line(
        me,
        Prop::Factory_Infantry_Type,
        Prop::Factory_Infantry_Queued,
        Prop::Factory_Infantry_Ready,
    )
}
pub(super) fn profile(t: TypeRef) -> Option<(Product, i64)> {
    if let Some(v) = ARMY.with(|c| c.borrow().get(&t.0).copied()) {
        return v;
    }
    let v = resolve_profile(t);
    ARMY.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() < 1024 {
            c.insert(t.0, v);
        }
    });
    v
}
fn resolve_profile(t: TypeRef) -> Option<(Product, i64)> {
    let kind = match client::get(t, Prop::Category).ok()? {
        x if x == Category::Infantry as i64 => Product::Infantry,
        x if x == Category::Vehicle as i64 => Product::Armor,
        _ => return None,
    };
    let mut buf = [0; 128];
    let name = client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()?;
    let flag = |k| match rule(name, k)?.to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" => Some(true),
        "no" | "false" | "0" | "" => Some(false),
        _ => None,
    };
    if flag("Naval")?
        || flag("Suicide")?
        || flag("Spawned")?
        || flag("C4")?
        || !rule(name, "Enslaves")?.is_empty()
        || !rule(name, "DeploysInto")?.is_empty()
    {
        return None;
    }
    let weapon = rule(name, "Primary")?;
    if weapon.is_empty() {
        return None;
    }
    let w = TypeRef::new(
        NameKind::Weapon,
        client::lookup(NameKind::Weapon, &weapon).ok()?,
    );
    let range = client::get(w, Prop::Range).ok()?;
    if range <= 0 || client::get(w, Prop::Damage).ok()? <= 0 || client::get(w, Prop::ROF).ok()? <= 0
    {
        return None;
    }
    let u = RuleUnit {
        kind: Fact::Known(if kind == Product::Infantry {
            ObjectKind::Infantry
        } else {
            ObjectKind::Vehicle
        }),
        armed: Fact::Known(true),
        engineer: Fact::Known(flag("Engineer")?),
        infiltrate: Fact::Known(flag("Infiltrate")?),
        harvester: Fact::Known(flag("Harvester")?),
        gatherer: Fact::Known(flag("ResourceGatherer")?),
        passengers: Fact::Known(client::get(t, Prop::Passengers).ok()?.try_into().ok()?),
        open_topped: Fact::Known(flag("OpenTopped")?),
        spawned: Fact::Known(false),
        yard_maker: Fact::Known(false),
        naval: Fact::Known(false),
        factory: Fact::Unknown,
        power: Fact::Unknown,
        resource_destination: Fact::Unknown,
    };
    (army(&u) == Fact::Known(true)).then_some((kind, range))
}
pub(super) fn roster(me: House, objects: &[(ActorId, i64)], select: bool) -> Option<Roster> {
    let infantry = infantry(me)?;
    let mut mobile = vec![];
    let mut choices = vec![];
    let mut reserve = None;
    let mut cache = BTreeMap::new();
    for &(id, ty) in objects {
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        if let Some((kind, _)) = *cache.entry(ty).or_insert_with(|| profile(TypeRef(ty))) {
            mobile.push((id, ty, kind));
        }
    }
    if select
        && (!AUTONOMOUS || client::frame().rem_euclid(30) < 15)
        && (AUTONOMOUS || infantry == Line::Empty)
        && (AUTONOMOUS || mobile.len() < skylyn::ra2::l0::strategy_policy::ARMY_TO_ATTACK)
    {
        for cat in [Category::Vehicle, Category::Infantry] {
            for raw in collect(
                Find::types(TypeRef::any(NameKind::TechnoType))
                    .seen_by(me)
                    .where_prop(Prop::Buildable, Op::Eq, 1)
                    .where_prop(Prop::Category, Op::Eq, cat as i64),
            )
            .unwrap_or_default()
            {
                if client::budget_left() < MIN_BUDGET {
                    return None;
                }
                let t = TypeRef(raw);
                let cost = client::get(t, Prop::Cost).ok()?;
                if cost <= 0 {
                    continue;
                }
                if classify(t) == Some(Role::Truck) {
                    reserve = Some(reserve.map_or(cost, |r: i64| r.min(cost)));
                    continue;
                }
                if let Some((kind, range)) = *cache.entry(raw).or_insert_with(|| profile(t)) {
                    choices.push(Candidate {
                        kind,
                        ty: raw,
                        cost,
                        range,
                    });
                }
            }
        }
    }
    Some(Roster {
        infantry,
        reserve,
        mobile,
        choices,
    })
}
