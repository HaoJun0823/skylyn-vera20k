//! Rule-based economic and combat role interpretation.
//! Adapted from legacy/vera20k/src/rules/unit_role.rs (is_army and role
//! evaluation), with explicit Unknown and per-mode alternatives. The
//! original full normalized role table is not yet ported.
use crate::core::Fact;
use crate::ra2::economy::{Role,ProductOffer,DeliveryKind};
use super::combat::{FireEstimate,WeaponMatch};
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ObjectKind { Infantry, Vehicle, Aircraft, Building }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FactoryKind { Infantry, Vehicle, Aircraft, Building, Other }

/// These are effective rule fields. Unknown is not a default value. In
/// particular the caller must resolve actual armed/seat/deployment semantics.
#[derive(Clone,Debug)]
pub struct RuleUnit {
    pub kind:Fact<ObjectKind>,
    pub armed:Fact<bool>,
    pub engineer:Fact<bool>,
    pub infiltrate:Fact<bool>,
    pub harvester:Fact<bool>,
    pub gatherer:Fact<bool>,
    pub resource_destination:Fact<bool>,
    pub passengers:Fact<i32>,
    pub open_topped:Fact<bool>,
    pub spawned:Fact<bool>,
    pub yard_maker:Fact<bool>,
    pub naval:Fact<bool>,
    pub factory:Fact<Option<FactoryKind>>,
    pub power:Fact<i32>,
}
pub const TRANSPORT_SEATS:i32=5;
pub fn army(unit:&RuleUnit)->Fact<bool> {
    if unit.kind.known()==Some(&ObjectKind::Building)
        || unit.armed.known()==Some(&false)
        || [&unit.engineer,&unit.infiltrate,&unit.harvester,&unit.gatherer,&unit.spawned,&unit.yard_maker]
            .iter().any(|f|f.known()==Some(&true))
        || (unit.passengers.known().is_some_and(|&n|n>=TRANSPORT_SEATS)
            && unit.open_topped.known()==Some(&false))
    {return Fact::Known(false);}
    let (Some(kind),Some(&armed),Some(&engineer),Some(&infiltrate),Some(&harvester),Some(&gatherer),
        Some(&seats),Some(&spawned),Some(&yard_maker)) =
        (unit.kind.known(),unit.armed.known(),unit.engineer.known(),unit.infiltrate.known(),
            unit.harvester.known(),unit.gatherer.known(),unit.passengers.known(),
            unit.spawned.known(),unit.yard_maker.known())
    else {return Fact::Unknown;};
    if seats<0 {return Fact::Unknown;}
    let carrier_ok=if seats<TRANSPORT_SEATS {true}
        else if let Some(&open)=unit.open_topped.known() {open}
        else {return Fact::Unknown;};
    Fact::Known(matches!(kind,ObjectKind::Infantry|ObjectKind::Vehicle|ObjectKind::Aircraft)
        && armed && !engineer && !infiltrate && !harvester && !gatherer && carrier_ok && !spawned && !yard_maker)
}

/// Best known compatible direct fire across mutually exclusive weapons.
/// Role cohorts must be derived from actual target rules; no fixed armour
/// IDs or default Verses. Do not turn an unmodeled weapon into free damage.
/// A positive result describes only the modeled direct-fire lower estimate,
/// not the value of the unit's unmodeled special abilities.
pub fn direct_quality(weapons:impl IntoIterator<Item=WeaponMatch>)->Fact<u64> {
    let mut fire=FireEstimate::default();
    for weapon in weapons {fire.add(weapon);}
    if fire.uncertain && fire.output90_milli==0 {Fact::Unknown} else {Fact::Known(fire.output90_milli)}
}

/// Derive the supported economic roles for the current strategy. A product
/// can offer multiple roles, e.g. a refinery that also provides generation.
/// Unknown effects are not promoted into positive roles. The adapter must
/// additionally provide legal native buildability and complete delivery support.
pub fn product_offer(unit:&RuleUnit,quality:Fact<u64>,delivery_supported:Fact<bool>)->Option<ProductOffer> {
    let kind=*unit.kind.known()?;
    let power=*unit.power.known()?;
    let mut roles=BTreeSet::new();
    if kind==ObjectKind::Building {
        if power>0 {roles.insert(Role::Generator);}
        if unit.resource_destination.known()==Some(&true) {roles.insert(Role::Refinery);}
        match unit.factory.known() {
            Some(Some(FactoryKind::Infantry))=>{roles.insert(Role::InfantryFactory);}
            Some(Some(FactoryKind::Vehicle))=>{roles.insert(Role::VehicleFactory);}
            _=>{}
        }
    } else {
        if unit.harvester.known()==Some(&true) || unit.gatherer.known()==Some(&true) {roles.insert(Role::Miner);}
        if army(unit)==Fact::Known(true) {
            if kind==ObjectKind::Infantry {roles.insert(Role::InfantryCombat);}
            if kind==ObjectKind::Vehicle && unit.naval.known()==Some(&false) {roles.insert(Role::GroundCombat);}
        }
    }
    Some(ProductOffer{roles,kind:if kind==ObjectKind::Building {DeliveryKind::PlacedStructure} else {DeliveryKind::Unit},
        power:Fact::Known(power),quality,delivery_supported})
}
