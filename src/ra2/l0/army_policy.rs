//! One-frame army projection migrated from Legacy `assist/army.rs`.
//! The host supplies living census facts; this module gives every strategic
//! reader the same main-fist membership, anchor, and ground-guard roster.

pub type Cell = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmyUnitFacts {
    pub actor: u64,
    pub cell: Cell,
    pub combat: bool,
    pub main_available: bool,
    pub hand_controlled: bool,
    pub in_service: bool,
    pub aircraft: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArmyProjection {
    pub members: Vec<u64>,
    pub anchor: Cell,
}

impl ArmyProjection {
    pub fn len(&self) -> usize { self.members.len() }

    pub fn is_empty(&self) -> bool { self.members.is_empty() }
}

/// The main army is the stable census-order list of available combat units.
/// Its first member remains the deterministic target-selection anchor.
pub fn project_army(units: &[ArmyUnitFacts]) -> ArmyProjection {
    let members: Vec<_> = units.iter()
        .filter(|unit| unit.combat && unit.main_available)
        .map(|unit| unit.actor)
        .collect();
    let anchor = units.iter()
        .find(|unit| unit.combat && unit.main_available)
        .map_or((0, 0), |unit| unit.cell);
    ArmyProjection { members, anchor }
}

/// Ground guards deliberately include combat units outside the main fist,
/// including spawned or otherwise non-orderable defenders projected by the
/// host. Aircraft are excluded because Guard would steal their rearm mission.
pub fn ground_guards(units: &[ArmyUnitFacts]) -> Vec<u64> {
    units.iter()
        .filter(|unit| unit.combat && !unit.hand_controlled && !unit.in_service
            && !unit.aircraft)
        .map(|unit| unit.actor)
        .collect()
}
