use skylyn::{core::*,ra2::*};
use skylyn::ra2::l0::{finance::*,roles::*,economy::EconomyFacts,combat::{DirectFire,WeaponEffect,WeaponMatch},ore};
use std::collections::{BTreeMap,BTreeSet};

fn id(native:i64)->ActorId {ActorId{session:1,native,incarnation:1}}
fn rule(kind:ObjectKind)->RuleUnit {
    RuleUnit{kind:Fact::Known(kind),armed:Fact::Known(true),engineer:Fact::Known(false),
        infiltrate:Fact::Known(false),harvester:Fact::Known(false),gatherer:Fact::Known(false),
        resource_destination:Fact::Known(false),passengers:Fact::Known(0),open_topped:Fact::Known(false),
        spawned:Fact::Known(false),yard_maker:Fact::Known(false),naval:Fact::Known(false),
        factory:Fact::Known(None),power:Fact::Known(0)}
}
fn economic_world()->World {
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(id(1),Domain::Production)])},
        ..World::default()};
    w.production.factories.insert(id(1),FactoryFacts{line:1,buildable:BTreeSet::from([42,77]),
        idle:Fact::Known(true),ready:Fact::Known(true)});
    w.production.finance=Some(FinanceFrame{observed_at:1,wallet:Fact::Known(1000),
        native_committed:Fact::Known(0),prices:BTreeMap::from([(42,800),(77,900)]),accounted:BTreeSet::new()});
    let mut miner=rule(ObjectKind::Vehicle); miner.harvester=Fact::Known(true);
    let roles=[Role::Generator,Role::Refinery,Role::Miner,Role::InfantryFactory,Role::VehicleFactory,Role::InfantryCombat,Role::GroundCombat];
    let live=BTreeMap::from([(Role::Generator,1),(Role::Refinery,1),(Role::Miner,0),
        (Role::InfantryFactory,1),(Role::VehicleFactory,1),(Role::InfantryCombat,0),(Role::GroundCombat,0)]);
    let products=BTreeMap::from([
        (42,product_offer(&miner,Fact::Known(0),Fact::Known(true)).unwrap()),
        (77,product_offer(&rule(ObjectKind::Vehicle),Fact::Known(2000),Fact::Known(true)).unwrap())]);
    w.economic=Some(EconomicFrame{observed_at:1,live,planned:roles.into_iter().map(|r|(r,0)).collect(),
        ore:EconomyFacts{reachable_stock:Fact::Known(100),mean_haul_distance:Fact::Known(8),refineries:Fact::Known(1)},
        planned_power:Fact::Known((300,80)),income_per_minute:Fact::Known(0),products});
    w
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink {
    fn submit(&mut self,a:ActorId,x:&Action)->bool{self.0.push((a,x.clone()));true}
}
#[test]
fn l1_restores_income_before_combat_without_using_fixed_unit_names() {
    let w=economic_world(); let mut c=Controller::default(); let mut s=Sink::default();
    let policy=EconomicPolicy{infantry_target:2,ground_combat_target:3,permit_ore_expansion:true};
    let review=c.economic_step(&policy,DecisionId(1),1000,180,&w).unwrap();
    let EconomicReview::Proposed{reason,decision}=review else {panic!("expected concrete decision");};
    assert_eq!(reason,EconomicReason::RestoreMining);
    assert_eq!(decision.product,42);
    assert_eq!(decision.factory,FactoryChoice::Delegated(BTreeSet::from([id(1)])));
    assert_eq!(decision.reserve_credits,0);
    assert_eq!(c.economic_step(&policy,DecisionId(2),1000,180,&w).unwrap(),EconomicReview::AlreadyReviewed);
    c.update(&w,&mut s,8);
    assert!(matches!(s.0.as_slice(),[(_,Action::Produce{product:42,..})]));
    let mut next=w.clone(); next.tick+=15;
    assert_eq!(c.economic_step(&policy,DecisionId(2),1000,180,&next).unwrap(),EconomicReview::ExistingCommitment);
}
#[test]
fn unavailable_structure_delivery_and_stale_facts_do_not_generate_orders() {
    let mut w=economic_world(); let mut c=Controller::default();
    let e=w.economic.as_mut().unwrap();
    e.live.insert(Role::Refinery,0);
    let mut refinery=rule(ObjectKind::Building);refinery.resource_destination=Fact::Known(true);
    e.products.insert(43,product_offer(&refinery,Fact::Known(0),Fact::Unknown).unwrap());
    w.production.factories.get_mut(&id(1)).unwrap().buildable.insert(43);
    w.production.finance.as_mut().unwrap().prices.insert(43,100);
    let policy=EconomicPolicy{infantry_target:2,ground_combat_target:3,permit_ore_expansion:true};
    assert_eq!(c.economic_step(&policy,DecisionId(1),1000,180,&w).unwrap(),
        EconomicReview::Unavailable(EconomicReason::RestoreRefining));
    assert!(c.production(DecisionId(1)).is_none());
    w.tick+=1;
    assert_eq!(c.economic_step(&policy,DecisionId(2),1000,180,&w).unwrap(),EconomicReview::UnknownEvidence);
}
#[test]
fn roles_preserve_tools_transports_and_known_weapon_alternatives() {
    let mut ty=rule(ObjectKind::Vehicle);
    assert_eq!(army(&ty),Fact::Known(true));
    ty.passengers=Fact::Known(5); assert_eq!(army(&ty),Fact::Known(false));
    ty.open_topped=Fact::Known(true); assert_eq!(army(&ty),Fact::Known(true));
    ty.harvester=Fact::Known(true); assert_eq!(army(&ty),Fact::Known(false));
    assert!(product_offer(&ty,Fact::Known(0),Fact::Known(true)).unwrap().roles.contains(&Role::Miner));
    ty.harvester=Fact::Unknown;assert_eq!(army(&ty),Fact::Unknown);
    let weapon=|rate|WeaponMatch::Direct(DirectFire{volley_milli:rate,output90_milli:rate,range_leptons:512,minimum_range_leptons:0});
    assert_eq!(direct_quality([weapon(300),weapon(500)]),Fact::Known(500));
    assert_eq!(direct_quality([weapon(300),WeaponMatch::Unmodeled(WeaponEffect::Temporal)]),Fact::Known(300));
    assert_eq!(direct_quality([WeaponMatch::Unmodeled(WeaponEffect::Temporal)]),Fact::Unknown);
}
#[test]
fn income_meter_resets_and_cash_reserve_is_not_a_forecast_wallet() {
    let mut meter=IncomeMeter::default();
    meter.sample(0,0);meter.sample(180,200);
    assert_eq!(meter.per_minute(180),Some(1000));
    assert_eq!(cash_reserve(900,meter.per_minute(180)),1000);
    assert_eq!(meter.per_minute(300),None);
    meter.sample(181,0);assert_eq!(meter.per_minute(181),None);
    assert_eq!(cash_reserve(900,Some(0)),0);
    assert!(can_save_for(100,1000,Some(300)));
    let mut budget=Budget{committed:0,free:100};
    assert!(!budget.try_commit(1000));
    assert_eq!(budget.free,100);
}
#[test]
fn ore_patch_aggregation_uses_real_observed_cells() {
    let ore=BTreeMap::from([((0,0),0),((4,4),3),((20,20),8)]);
    let patches=ore::ore_patches(&ore);
    assert_eq!(patches.len(),2);
    assert_eq!(patches[0],ore::Patch{cell:(4,4),stock:5});
    assert_eq!(ore::best_patch((0,0),&patches,40,|p|p==(4,4)),Some((4,4)));
}
