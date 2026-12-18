//! Optional, bounded production intelligence. Raw rule projection is not
//! native SelectWeapon/GetFireError. Unknown or partial evidence falls back.
use super::*;
use skylyn::ra2::l0::combat::*;
use skylyn::ra2::runtime::reinforce::Candidate;


const MAX_TARGETS: usize = 12;
const MAX_CHOICES: usize = 24;

fn flag(section: &str, key: &str, default: bool) -> Option<bool> {
    match rule(section, key)?.to_ascii_lowercase().as_str() {
        "" => Some(default),
        "yes" | "true" | "1" => Some(true),
        "no" | "false" | "0" => Some(false),
        _ => None,
    }
}
fn name(t: TypeRef) -> Option<String> {
    let mut buf = [0; 128];
    Some(client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()?.to_owned())
}

#[derive(Clone)]
struct Target {
    armor: usize,
    immune: bool,
    airborne: bool,
}
fn target(ty: i64, airborne: bool) -> Option<Target> {
    let n = name(TypeRef(ty))?;
    // Do not infer live altitude from a jumpjet/balloon type.
    for key in ["JumpJet", "BalloonHover", "Naval", "Underwater"] {
        if flag(&n, key, false)? { return None; }
    }
    if !airborne && rule(&n, "Locomotor")?.eq_ignore_ascii_case("{92612C46-F71F-11d1-AC9F-006008055BB5}") {
        return None;
    }
    Some(Target {
        armor: {
            let armor = retail_armor(&rule(&n, "Armor")?)?;
            // Cross-check the processed native armor index.
            if client::get(TypeRef(ty), Prop::Armor).ok()? != armor as i64 { return None; }
            armor
        },
        immune: flag(&n, "Immune", false)?,
        airborne,
    })
}

struct Weapon {
    facts: WeaponFacts,
    verses: String,
}
fn weapon(n: &str) -> Option<Weapon> {
    if client::budget_left() < 230_000 { return None; }
    let w = TypeRef::new(NameKind::Weapon, client::lookup(NameKind::Weapon, n).ok()?);
    let head = rule(n, "Warhead")?;
    let projectile = rule(n, "Projectile")?;
    if head.is_empty() || projectile.is_empty() { return None; }
    let damage = i32::try_from(client::get(w, Prop::Damage).ok()?).ok()?;
    let mut effect = if damage > 0 { WeaponEffect::Direct } else if damage < 0 { WeaponEffect::Repair } else { WeaponEffect::Unknown };
    for (section, key, special) in [
        (n, "AreaFire", WeaponEffect::Area),
        (head.as_str(), "MindControl", WeaponEffect::MindControl),
        (head.as_str(), "Temporal", WeaponEffect::Temporal),
        (head.as_str(), "IsLocomotor", WeaponEffect::Locomotor),
        (head.as_str(), "Parasite", WeaponEffect::Parasite),
        (head.as_str(), "IvanBomb", WeaponEffect::Bomb),
        (head.as_str(), "BombDisarm", WeaponEffect::Repair),
        (n, "Spawner", WeaponEffect::Indirect),
        (n, "Suicide", WeaponEffect::Sacrifice),
        (n, "NeverUse", WeaponEffect::Disabled),
    ] {
        if flag(section, key, false)? { effect = special; }
    }
    let get = |p| i32::try_from(client::get(w, p).ok()?).ok();
    Some(Weapon {
        facts: WeaponFacts {
            effect,
            aa: Some(flag(&projectile, "AA", false)?),
            ag: Some(flag(&projectile, "AG", true)?),
            damage: Some(damage),
            burst: Some(get(Prop::Burst)?),
            rof: Some(get(Prop::ROF)?),
            range_leptons: Some(get(Prop::Range)?),
            minimum_range_leptons: Some(get(Prop::MinimumRange)?),
            armor_multiplier: None,
            armor_allows_fire: None,
        },
        verses: rule(head.as_str(), "Verses")?,
    })
}

fn weapons(ty: i64) -> Option<Vec<Weapon>> {
    let n = name(TypeRef(ty))?;
    // Dynamic/alternate weapon systems are not modeled by two static slots.
    for key in ["Gunner", "OpenTopped", "IsGattling", "DeployFire", "TurretCount"] {
        if key == "TurretCount" {
            let v = rule(&n, key)?;
            if !v.is_empty() && v.parse::<u32>().ok()? > 1 { return None; }
        } else if flag(&n, key, false)? { return None; }
    }
    let mut weapons = Vec::new();
    for slot in ["Primary", "Secondary"] {
        let w = rule(&n, slot)?;
        if !w.is_empty() { weapons.push(weapon(&w)?); }
    }
    if weapons.is_empty() { return None; }
    Some(weapons)
}
fn estimate(weapons: &[Weapon], t: &Target) -> FireEstimate {
        let mut estimate = FireEstimate::default();
        for w in weapons {
            let mut facts = w.facts;
            facts.armor_multiplier = retail_verses(&w.verses, t.armor);
            facts.armor_allows_fire = facts.armor_multiplier.map(|v| v > 0.0);
            estimate.add(weapon_match(&facts, TargetFacts {
                airborne: Some(t.airborne), immune: Some(t.immune),
            }));
        }
        estimate
}
fn score(c: &Candidate, targets: &[Target]) -> Option<u64> {
    let weapons = weapons(c.ty)?;
    let estimates: Vec<_> = targets.iter().map(|t| estimate(&weapons, t)).collect();
    counter_score(c.cost, &estimates)
}

pub(super) fn scores(me: House, choices: &[Candidate]) -> Option<BTreeMap<i64, u64>> {
    if choices.len() > MAX_CHOICES { return None; }
    let (contacts, complete) = super::front::contacts(me)?;
    if !complete || contacts.len() > MAX_TARGETS { return None; }
    let mut targets = Vec::new();
    let mut cache: BTreeMap<i64, Target> = BTreeMap::new();
    for c in contacts {
        if client::budget_left() < 230_000 { return None; }
        let ty = client::get(Techno(c.target), Prop::Type).ok()?;
        if !cache.contains_key(&ty) {
            cache.insert(ty, target(ty, false)?);
        }
        targets.push(cache.get(&ty)?.clone());
    }
    // Aircraft category is a potential airborne threat, even when parked.
    // Never pass these sightings into ground movement or attack admission.
    if client::budget_left() >= 330_000 {
        let air = pages::<12>(Find::objects().seen_by(me)
            .where_prop(Prop::OnMap, Op::Eq, 1)
            .where_prop(Prop::Visible, Op::Eq, 1)
            .where_prop(Prop::HealthPercent, Op::Gt, 0)
            .where_prop(Prop::Relation, Op::Eq, vera20k_sdk::Relation::Enemy as i64)
            .where_prop(Prop::Category, Op::Eq, Category::Aircraft as i64), 1);
        if air.incomplete.is_none() && targets.len()+air.handles.len() <= MAX_TARGETS {
            let expected=air.handles.len();
            let mut extra=Vec::new();
            for raw in air.handles {
                if client::budget_left()<280_000 { break; }
                if let Ok(ty)=client::get(Techno(raw),Prop::Type) {
                    if let Some(t)=target(ty,true) { extra.push(t); }
                }
            }
            if extra.len()==expected { targets.extend(extra); }
        }
    }
    if targets.is_empty() { return None; }
    let mut scores = BTreeMap::new();
    for c in choices {
        if client::budget_left() < 230_000 { return None; }
        if let Some(value) = score(c, &targets) {
            scores.insert(c.ty, value);
        }
    }
    // Compare only fully modeled lanes. Unknown candidates must not be
    // silently treated as weak weapons or starved by a numerical estimate.
    for kind in [Product::Infantry, Product::Armor] {
        if choices.iter().any(|c| c.kind == kind && !scores.contains_key(&c.ty)) {
            for c in choices.iter().filter(|c| c.kind == kind) { scores.remove(&c.ty); }
        }
    }
    if client::budget_left() < 230_000 { return None; }
    Some(scores)
}

/// Optional current-frame type-pair projection. Never reads hidden contacts.
pub(super) fn battle(units: &[skylyn::ra2::runtime::front::Unit],
    contacts: &[skylyn::ra2::runtime::front::Contact]) -> skylyn::ra2::runtime::front::force::Battle {
    use skylyn::ra2::runtime::front::force::Battle;
    let mut result = Battle::default();
    if units.len() > 24 || contacts.len() > 12 || client::budget_left() < 330_000 {
        return result;
    }
    let mut types = std::collections::BTreeSet::new();
    for u in units { types.insert(u.ty); }
    for c in contacts {
        if client::budget_left() < 280_000 { return Battle::default(); }
        let Ok(ty) = client::get(Techno(c.target), Prop::Type) else { return Battle::default(); };
        result.types.insert(c.target, ty);
        types.insert(ty);
        if let (Ok(strength), Ok(percent)) = (client::get(TypeRef(ty), Prop::Strength),
            client::get(Techno(c.target), Prop::HealthPercent)) {
            if strength > 0 && (1..=100).contains(&percent) {
                result.hp_milli.insert(c.target, (strength as u64).saturating_mul(percent as u64).saturating_mul(10));
            }
        }
    }
    if types.len() > 8 { return Battle::default(); }
    let mut profiles = BTreeMap::new();
    let mut armor = BTreeMap::new();
    for ty in types {
        if client::budget_left() < 280_000 { return Battle::default(); }
        profiles.insert(ty, weapons(ty));
        armor.insert(ty, target(ty, false));
    }
    for (&a, w) in &profiles {
        for (&b, t) in &armor {
            if client::budget_left() < 280_000 { return Battle::default(); }
            if let (Some(w), Some(t)) = (w, t) {
                let f = estimate(w, t);
                if !f.uncertain { result.pairs.insert((a,b), f); }
            }
        }
    }
    result
}
