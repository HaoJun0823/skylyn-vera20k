//! Capability boundary for the current WASM runtime, not the native engine.
use crate::ra2::l0::plan_policy::BuildPlanItem as Item;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability { Aircraft, Naval, Capture, RepairDispatch, Transport, Superweapon }
/// Production/dispatch is not complete merely because the engine exposes an opcode.
pub const fn execution_ready(_: Capability) -> bool { false }
pub fn facility_admitted(item: Item) -> bool {
    match item {
        Item::Defense => false, // independent native defense lane not wired
        Item::Aircraft => execution_ready(Capability::Aircraft),
        Item::Shipyard => execution_ready(Capability::Naval),
        Item::Superweapon | Item::SupportSuperweapon => execution_ready(Capability::Superweapon),
        _ => true,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_facilities_are_not_autonomous_purchase_goals() {
        for item in [Item::Defense, Item::Aircraft, Item::Shipyard, Item::Superweapon, Item::SupportSuperweapon] {
            assert!(!facility_admitted(item));
        }
        assert!(facility_admitted(Item::Refinery));
    }
}
