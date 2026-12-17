//! Opening capability projection from current rules. Missing optional flags
//! use the INI default; unreadable or malformed evidence stays unknown.
use super::{
    build_candidates::{CoreGroup, CoreTypeFacts, FactoryKind, core_role},
    plan_policy::BuildPlanItem as Item,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Maker(i64),
    Yard,
    Truck,
    Building(Item),
    Other,
}

pub fn classify(
    name: &str,
    building: bool,
    power: i64,
    read: impl Fn(&str, &str) -> Option<String>,
    resolve_building: impl Fn(&str) -> Option<i64>,
) -> Option<Role> {
    let flag = |sec: &str, key: &str| match read(sec, key)?.to_ascii_lowercase().as_str() {
        "true" | "yes" | "1" => Some(true),
        "" | "false" | "no" | "0" => Some(false),
        _ => None,
    };
    if !building {
        let target = read(name, "DeploysInto")?;
        if target.is_empty()
            && (flag(name, "Harvester")? || flag(name, "ResourceGatherer")?)
            && read(name, "Enslaves")?.is_empty()
            && !flag(name, "Naval")?
        {
            return Some(Role::Truck);
        }
        return if !target.is_empty() && flag(&target, "ConstructionYard")? {
            Some(Role::Maker(resolve_building(&target)?))
        } else {
            Some(Role::Other)
        };
    }
    if flag(name, "ConstructionYard")? {
        return Some(Role::Yard);
    }
    if flag(name, "IsBaseDefense")? || read(name, "BuildCat")?.eq_ignore_ascii_case("combat") {
        return Some(Role::Other);
    }
    if flag(name, "Radar")?
        || read("AI", "BuildRadar")?
            .split(',')
            .any(|x| x.trim().eq_ignore_ascii_case(name))
    {
        return Some(Role::Building(Item::Radar));
    }
    if read("AI", "BuildTech")?
        .split(',')
        .any(|x| x.trim().eq_ignore_ascii_case(name))
    {
        return Some(Role::Building(Item::Tech));
    }
    let factory = match read(name, "Factory")?.to_ascii_lowercase().as_str() {
        "infantrytype" => FactoryKind::Infantry,
        "unittype" => FactoryKind::Vehicle,
        "" => FactoryKind::None,
        _ => FactoryKind::Other,
    };
    let naval = flag(name, "Naval")?;
    if naval {
        return Some(Role::Other);
    }
    let facts = CoreTypeFacts {
        is_building: true,
        positive_power: power > 0 && factory == FactoryKind::None,
        resource_destination: flag(name, "Refinery")? || flag(name, "ResourceDestination")?,
        factory,
        naval,
        configured_shipyard: read("AI", "BuildNavalYard")?
            .split(',')
            .any(|x| x.trim().eq_ignore_ascii_case(name)),
    };
    let result = [
        (CoreGroup::Proc, Item::Refinery),
        (CoreGroup::Barracks, Item::Barracks),
        (CoreGroup::Factory, Item::Weapons),
        (CoreGroup::Power, Item::Power),
    ]
    .into_iter()
    .find(|(g, _)| core_role(facts, *g));
    Some(result.map_or(Role::Other, |(_, item)| Role::Building(item)))
}
