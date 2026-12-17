use skylyn::{core::*,ra2::*};
use skylyn::ra2::{census::{self,CensusFrame,TypeFacts,OwnRecord,Presence,Slot,LineKind,LineRecord},
    expansion_funding::{FundingFrame,MakerOffer,ProspectivePost,FundingReview},
    regional::{RegionalSurvey,RouteFacts,ReinforcementFrame},
    l0::{roles::{RuleUnit,ObjectKind,FactoryKind,product_offer},finance::FinanceFrame,
        economy::EconomyFacts,ordinary_policy as ordinary}};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn yes()->Fact<bool>{Fact::Known(true)}
fn no()->Fact<bool>{Fact::Known(false)}
fn key(x:u16,y:u16)->CellKey{CellKey(i64::from(x)*1000+i64::from(y))}
fn type_f(kind:ObjectKind)->TypeFacts{
    TypeFacts{rules:RuleUnit{kind:Fact::Known(kind),armed:Fact::Known(kind!=ObjectKind::Building),
        engineer:no(),infiltrate:no(),harvester:no(),gatherer:no(),resource_destination:no(),
        passengers:Fact::Known(0),open_topped:no(),spawned:no(),yard_maker:no(),naval:no(),
        factory:Fact::Known(None),power:Fact::Known(0)},
        strength:Fact::Known(300),house_cost:Fact::Known(900),yard:no(),foreign_yard:no(),
        deploys_into:Fact::Known(None),repair_bay:no(),strike_site:no(),airborne:no(),
        irreplaceable:no(),weights:Fact::Known([250,500,0,0,0,0,0]),gunner:no(),counter:Fact::Known(Some(1))}
}
fn record(product:ProductType,x:u16,y:u16)->OwnRecord{
    OwnRecord{product,presence:Presence::Field((x,y)),health:Fact::Known(300),orderable:yes(),
        hand_owned:no(),in_service:no(),busy:no(),active_weights:Fact::Unknown,aa_output:Fact::Known(0)}
}
fn field(w:&mut World,c:&mut CensusFrame,a:ActorId,ty:ProductType,x:u16,y:u16,forces:bool){
    c.own.insert(a,record(ty,x,y));
    w.actors.insert(a,UnitFacts{position:Fact::Known(key(x,y)),xy:Some((i32::from(x),i32::from(y))),
        movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    if forces{w.authority.allowed.insert((a,Domain::Forces));}
}
fn line(kind:LineKind)->LineRecord{LineRecord{kind,product:Fact::Known(None),ready:Fact::Known(None),
    queued:Fact::Known(0),suspended:no()}}
fn setup()->(World,CensusFrame){
    let mut w=World{tick:10,..Default::default()};w.authority.epoch=1;
    let mut c=CensusFrame{observed_at:10,session:1,complete_own:yes(),complete_visible:yes(),complete_lines:yes(),
        own:BTreeMap::new(),types:BTreeMap::new(),visible:BTreeMap::new(),lines:BTreeMap::from([(1,line(LineKind::Building)),(2,line(LineKind::Vehicle))]),enemy_houses:Fact::Known(1)};
    for ty in [10,11,12,13,14,21,22]{c.types.insert(ty,type_f(ObjectKind::Building));}
    for ty in [15,16,19,20,23]{c.types.insert(ty,type_f(ObjectKind::Vehicle));}
    c.types.insert(17,type_f(ObjectKind::Infantry));c.types.insert(18,type_f(ObjectKind::Aircraft));
    c.types.get_mut(&10).unwrap().yard=yes();c.types.get_mut(&22).unwrap().yard=yes();
    c.types.get_mut(&22).unwrap().foreign_yard=yes();c.types.get_mut(&11).unwrap().rules.power=Fact::Known(300);
    c.types.get_mut(&12).unwrap().rules.resource_destination=yes();c.types.get_mut(&13).unwrap().rules.factory=Fact::Known(Some(FactoryKind::Infantry));
    c.types.get_mut(&14).unwrap().rules.factory=Fact::Known(Some(FactoryKind::Vehicle));
    c.types.get_mut(&15).unwrap().rules.harvester=yes();c.types.get_mut(&19).unwrap().rules.naval=yes();
    c.types.get_mut(&20).unwrap().rules.yard_maker=yes();c.types.get_mut(&20).unwrap().deploys_into=Fact::Known(Some(10));
    c.types.get_mut(&23).unwrap().rules.spawned=yes();
    for (a,ty,x,y) in [(10,10,10,10),(11,11,10,11),(12,12,12,10),(13,13,9,10),(14,14,8,10),
                        (15,15,13,10),(16,16,15,10)]{
        field(&mut w,&mut c,id(a),ty,x,y,a>=15);
    }
    for (a,line,buildable) in [(id(10),1,BTreeSet::from([21])),(id(14),2,BTreeSet::from([15,16,20]))]{
        w.authority.allowed.insert((a,Domain::Production));
        w.production.factories.insert(a,FactoryFacts{line,buildable,idle:yes(),ready:yes()});
    }
    w.production.finance=Some(FinanceFrame{observed_at:10,wallet:Fact::Known(4500),native_committed:Fact::Known(0),
        prices:BTreeMap::from([(20,2500),(16,900),(21,500),(15,800)]),accounted:BTreeSet::new()});
    let roles=[Role::Generator,Role::Refinery,Role::Miner,Role::InfantryFactory,Role::VehicleFactory,Role::InfantryCombat,Role::GroundCombat];
    w.economic=Some(EconomicFrame{observed_at:10,live:roles.into_iter().map(|r|(r,0)).collect(),
        planned:roles.into_iter().map(|r|(r,0)).collect(),
        ore:EconomyFacts{reachable_stock:Fact::Known(100),mean_haul_distance:Fact::Known(8),refineries:Fact::Known(1)},
        planned_power:Fact::Known((800,200)),income_per_minute:Fact::Known(1800),
        products:c.types.iter().filter_map(|(&ty,t)|Some((ty,product_offer(&t.rules,Fact::Known(2000),yes())?))).collect()});
    (w,c)
}
fn tick(w:&mut World,c:&mut CensusFrame,t:Tick){
    w.tick=t;c.observed_at=t;
    if let Some(x)=w.production.finance.as_mut(){x.observed_at=t;}
    if let Some(x)=w.economic.as_mut(){x.observed_at=t;}
    if let Some(x)=w.combat.as_mut(){x.observed_at=t;}
    if let Some(x)=w.ordinary.as_mut(){x.observed_at=t;}
}
fn fund()->FundingFrame{
    FundingFrame{observed_at:10,session:1,emergency_spending:no(),under_attack:no(),recovering_income:no(),
        recovering_under_fire:no(),mobilizing:no(),power_blackout:no(),local_air_emergency:no(),director_allows:yes(),
        quality_reserve:Fact::Known(0),required_home_points:Fact::Known(200),pending_native_production:no(),
        ore:BTreeMap::from([((36,10),(8,yes()))]),makers:vec![MakerOffer{product:20,yard:10,class_legal:yes(),
            posts:vec![ProspectivePost{producer:id(14),cell:key(35,10),xy:(35,10),
                selectable:yes(),reachable:yes(),deployable:yes(),sustainable:yes(),safe_leg:yes()}],prerequisites:vec![21]}]}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{fn submit(&mut self,a:ActorId,x:&Action)->bool{self.0.push((a,x.clone()));true}}

#[test]
fn census_counts_owned_stock_separately_from_native_combat_readiness(){
    let (mut w,mut f)=setup();
    field(&mut w,&mut f,id(17),17,15,11,true);
    field(&mut w,&mut f,id(18),18,16,10,true);
    field(&mut w,&mut f,id(19),19,17,10,true);
    let mut handoff=record(16,8,10);handoff.presence=Presence::FactoryHandoff{factory:id(14),cell:(8,10)};
    f.own.insert(id(30),handoff);
    let mut limbo=record(17,0,0);limbo.presence=Presence::Limbo;limbo.orderable=no();f.own.insert(id(31),limbo);
    let c=Controller::default().census(&w,&f).unwrap();
    assert_eq!(c.counts,[5,2,3,1,1]);assert_eq!(c.handoffs,1);assert_eq!(c.limbo,1);
    assert_eq!(c.fighters,4);assert_eq!(c.available_ground,2);
    assert_eq!(c.live[&Role::GroundCombat],1);assert_eq!(c.live[&Role::InfantryCombat],1);
    assert!(!c.units[&id(19)].main_available);assert_eq!(c.units[&id(19)].slot,Slot::Ship);
}
#[test]
fn census_native_service_hand_control_spawn_and_actual_l2_claim_exclude_recruitment(){
    let (mut w,mut f)=setup();
    field(&mut w,&mut f,id(17),17,14,10,true);
    f.own.get_mut(&id(17)).unwrap().hand_owned=yes();
    field(&mut w,&mut f,id(26),16,14,11,true);
    f.own.get_mut(&id(26)).unwrap().in_service=yes();
    field(&mut w,&mut f,id(23),23,14,12,true);
    let mut c=Controller::default();
    c.plan(Intent{goal:Goal::Reach{cell:key(25,10),xy:(25,10)},candidates:vec![id(16)],deadline:100,no_progress_limit:80},&w).unwrap();
    let x=c.census(&w,&f).unwrap();
    assert_eq!(x.available_fighters,0);assert_eq!(x.live[&Role::GroundCombat],2);
    assert_eq!(x.live[&Role::InfantryCombat],1);assert_eq!(x.home_points(20),0);
}
#[test]
fn census_uses_effective_gunner_weights_and_actual_mobile_aa(){
    let (w,mut f)=setup();f.types.get_mut(&16).unwrap().gunner=yes();
    assert!(Controller::default().census(&w,&f).is_none());
    let u=f.own.get_mut(&id(16)).unwrap();u.active_weights=Fact::Known([0,0,250,0,0,0,0]);u.aa_output=Fact::Known(8);
    let c=Controller::default().census(&w,&f).unwrap();
    assert_eq!(c.able,[0,0,1,0,0,0,0]);assert!(c.mobile_aa.contains(&id(16)));
    assert_eq!(census::health_permille(1,300),Some(3));assert_eq!(census::fight_points(300,750,true),225);
    assert_eq!(census::fight_points(300,750,false),0);
    assert_eq!((census::price_tier(500),census::price_tier(501),census::price_tier(1001)),(0,1,2));
}
#[test]
fn census_anchor_prefers_original_yard_and_repair_is_nearest(){
    let (mut w,mut f)=setup();field(&mut w,&mut f,id(1),22,40,40,false);
    f.types.get_mut(&21).unwrap().repair_bay=yes();
    field(&mut w,&mut f,id(21),21,20,20,false);field(&mut w,&mut f,id(25),21,30,30,false);
    let c=Controller::default().census(&w,&f).unwrap();
    assert_eq!(c.anchor,Some((10,10)));assert_eq!(c.nearest_repair((29,29)),Some((id(25),(30,30))));
}
#[test]
fn census_rejects_incomplete_stale_and_fog_enemy_facts(){
    let (mut w,mut f)=setup();f.complete_own=Fact::Unknown;
    assert!(Controller::default().census(&w,&f).is_none());f.complete_own=yes();f.observed_at=9;
    assert!(Controller::default().census(&w,&f).is_none());f.observed_at=10;
    f.visible.insert(id(90),16);assert!(Controller::default().census(&w,&f).is_none());
    w.combat=Some(CombatFrame{observed_at:10,targets:BTreeMap::from([(id(90),TargetPresence::Hostile{xy:(50,10),health:Fact::Known(100)})]),actors:BTreeMap::new()});
    let c=Controller::default().census(&w,&f).unwrap();assert_eq!(c.threat[1],1);
}
#[test]
fn census_economic_step_uses_actual_live_counts_not_preaggregated_zeros(){
    let (w,f)=setup();let mut c=Controller::default();
    let p=EconomicPolicy{infantry_target:0,ground_combat_target:2,permit_ore_expansion:false};
    let r=c.census_economic_step(&p,&f,DecisionId(1),500,200,&w).unwrap();
    assert!(matches!(r,EconomicReview::Proposed{reason:EconomicReason::ReinforceGround,decision} if decision.product==16));
    assert_eq!(c.economic_step(&p,DecisionId(2),500,200,&w).unwrap(),EconomicReview::AlreadyReviewed);
}
#[test]
fn conflicting_refinery_projection_does_not_create_economic_purchase(){
    let (mut w,f)=setup();w.economic.as_mut().unwrap().ore.refineries=Fact::Known(0);
    let p=EconomicPolicy{infantry_target:0,ground_combat_target:2,permit_ore_expansion:false};
    assert_eq!(Controller::default().census_economic_step(&p,&f,DecisionId(1),500,200,&w).unwrap(),EconomicReview::UnknownEvidence);
}
#[test]
fn expansion_allocates_actual_maker_with_first_yard_credit_reserve(){
    let (w,f)=setup();let mut c=Controller::default();let mut sink=Sink::default();
    let r=c.expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap();
    let FundingReview::Proposed{decision,site}=r else{panic!("maker purchase");};
    assert_eq!(decision.product,20);assert_eq!(decision.factory,FactoryChoice::Fixed(id(14)));
    assert_eq!(decision.reserve_credits,800);assert_eq!(site,Some(key(35,10)));
    c.update(&w,&mut sink,10);assert!(sink.0.iter().any(|(a,x)|*a==id(14)&&matches!(x,Action::Produce{product:20,..})));
}
#[test]
fn expansion_saving_is_same_tick_discretionary_hold_not_a_second_wallet(){
    let (mut w,f)=setup();w.production.finance.as_mut().unwrap().wallet=Fact::Known(2000);
    let mut c=Controller::default();let mut x=fund();
    assert_eq!(c.expansion_funding_step(&w,&f,&x,DecisionId(1),600).unwrap(),
        FundingReview::Saving{product:20,required_cash:3300,reserve:3300});
    assert_eq!(c.expansion_funding_step(&w,&f,&x,DecisionId(2),600).unwrap(),FundingReview::AlreadyReviewed);
    let p=EconomicPolicy{infantry_target:0,ground_combat_target:2,permit_ore_expansion:false};
    assert_eq!(c.census_economic_step(&p,&f,DecisionId(3),600,200,&w).unwrap(),EconomicReview::Unavailable(EconomicReason::ReinforceGround));
    // Hold is not carried over without a current expansion review.
    let mut f=f;tick(&mut w,&mut f,25);w.production.finance.as_mut().unwrap().wallet=Fact::Known(3000);
    x.observed_at=25;
    assert!(matches!(c.census_economic_step(&p,&f,DecisionId(4),600,200,&w).unwrap(),EconomicReview::Proposed{..}));
}
#[test]
fn expansion_refuses_unsafe_ore_or_unproven_prospective_exit(){
    let (w,f)=setup();let mut x=fund();x.ore.get_mut(&(36,10)).unwrap().1=Fact::Unknown;
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&x,DecisionId(1),600).unwrap(),FundingReview::Declined);
    let mut x=fund();x.makers[0].posts[0].safe_leg=Fact::Unknown;
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&x,DecisionId(1),600).unwrap(),FundingReview::Declined);
}
#[test]
fn expansion_home_defence_counts_only_actually_available_ground_points(){
    let (w,f)=setup();let mut c=Controller::default();
    c.plan(Intent{goal:Goal::Reach{cell:key(40,10),xy:(40,10)},candidates:vec![id(16)],deadline:600,no_progress_limit:200},&w).unwrap();
    assert_eq!(c.expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Declined);
}
#[test]
fn existing_limbo_maker_and_unknown_queue_tail_block_duplicate_maker(){
    let (w,mut f)=setup();let mut u=record(20,0,0);u.presence=Presence::Limbo;u.orderable=no();f.own.insert(id(30),u);
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Declined);
    f.own.remove(&id(30));f.lines.get_mut(&2).unwrap().queued=Fact::Known(1);
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Declined);
}
#[test]
fn expansion_can_buy_explicit_missing_support_but_not_repeat_owned_prerequisite(){
    let (mut w,mut f)=setup();w.production.factories.get_mut(&id(14)).unwrap().buildable.remove(&20);
    let r=Controller::default().expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap();
    assert!(matches!(r,FundingReview::Proposed{decision,site:None} if decision.product==21&&decision.factory==FactoryChoice::Fixed(id(10))));
    field(&mut w,&mut f,id(21),21,10,12,false);
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Declined);
}

fn regional_setup()->(World,CensusFrame,Controller,TaskId,ReinforcementFrame){
    let (mut w,mut f)=setup();
    field(&mut w,&mut f,id(26),16,15,11,true);field(&mut w,&mut f,id(27),16,15,12,true);
    field(&mut w,&mut f,id(24),14,29,10,false);
    w.authority.allowed.insert((id(24),Domain::Production));
    w.production.factories.insert(id(24),FactoryFacts{line:2,buildable:BTreeSet::from([16]),idle:yes(),ready:yes()});
    let mut comb=CombatFrame{observed_at:10,targets:BTreeMap::from([(id(90),TargetPresence::Hostile{xy:(40,10),health:Fact::Known(300)})]),actors:BTreeMap::new()};
    let mut ord=ordinary::OrdinaryFrame{observed_at:10,offensive_allowed:yes(),core_at_risk:no(),
        actors:BTreeMap::new(),targets:BTreeMap::from([(id(90),ordinary::OrdinaryTarget{ordinary:yes(),invulnerable:no(),
            protected_prize:no(),liberation_target:no(),refinery:no(),home_threat:no(),enemy_points:Fact::Known(500)})]),pairs:BTreeMap::new()};
    for a in [id(16),id(26),id(27)]{
        comb.actors.insert(a,CombatActor{native_target:Fact::Known(None),contacts:BTreeMap::from([(id(90),FireContact{compatible:yes(),in_range:no()})]),..Default::default()});
        ord.actors.insert(a,ordinary::OrdinaryUnit{eligible:yes(),points:Fact::Known(300)});
        ord.pairs.insert((a,id(90)),ordinary::OrdinaryPair{native_admitted:yes(),approach_safe:yes(),stationary_safe:yes(),trade_acceptable:yes()});
    }
    f.visible.insert(id(90),16);w.combat=Some(comb);w.ordinary=Some(ord);
    let mut c=Controller::default();
    let front=c.plan_ordinary_front(&w,OrdinaryRequest{target:id(90),rally:(15,10),
        candidates:BTreeSet::from([id(16),id(26),id(27)]),minimum:3,deadline:600,no_progress_limit:300}).unwrap();
    w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().enemy_points=Fact::Known(900);
    let r=ReinforcementFrame{survey:RegionalSurvey{observed_at:10,product:16,target:id(90),current:id(14),
        selectable:BTreeMap::from([(id(14),yes()),(id(24),yes())]),
        routes:BTreeMap::from([(id(14),RouteFacts{reachable:yes(),safe_exit:yes(),distance:Fact::Known(32)}),
            (id(24),RouteFacts{reachable:yes(),safe_exit:yes(),distance:Fact::Known(11)})])},
        target_xy:(40,10),native_pending:no(),primary_pending:no(),peaceful:yes(),direct_compatible:yes(),
        same_group:BTreeMap::from([(id(24),yes())])};
    (w,f,c,front,r)
}
fn reinforce(n:u64)->ProductionDecision{
    ProductionDecision{id:DecisionId(n),product:16,quantity:1,priority:40,max_unit_cost:Some(900),reserve_credits:0,
        factory:FactoryChoice::Delegated(BTreeSet::from([id(14),id(24)])),allow_resume:false,deadline:500,no_progress_limit:200}
}
#[test]
fn regional_reinforcement_selects_actual_idle_same_line_material_saving(){
    let (w,f,mut c,front,r)=regional_setup();
    let p=c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();
    assert!(p.alternative);assert_eq!(p.decision.factory,FactoryChoice::Fixed(id(24)));
    let route=c.regional_delivery(DecisionId(1)).unwrap();assert!(route.actor.is_none());
    assert_eq!(route.front,front);
}
#[test]
fn regional_close_tie_and_unknown_same_group_preserve_current_factory(){
    let (w,f,mut c,front,mut r)=regional_setup();r.survey.routes.get_mut(&id(24)).unwrap().distance=Fact::Known(24);
    let p=c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();
    assert!(!p.alternative);assert_eq!(p.decision.factory,FactoryChoice::Fixed(id(14)));
    let (w,f,mut c,front,mut r)=regional_setup();r.same_group.insert(id(24),Fact::Unknown);
    let p=c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();
    assert_eq!(p.decision.factory,FactoryChoice::Fixed(id(14)));
}
#[test]
fn regional_no_need_or_pending_command_never_purchases(){
    let (mut w,f,mut c,front,mut r)=regional_setup();r.native_pending=yes();
    assert!(c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().is_none());
    r.native_pending=no();
    w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().enemy_points=Fact::Known(500);
    assert!(c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().is_none());
}
#[test]
fn regional_alternative_cooldown_survives_cancelled_unsubmitted_decision(){
    let (mut w,mut f,mut c,front,mut r)=regional_setup();
    assert!(c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap().alternative);
    c.cancel_production(DecisionId(1));
    tick(&mut w,&mut f,25);r.survey.observed_at=25;
    let p=c.plan_regional_reinforcement(&w,&f,front,reinforce(2),&r).unwrap().unwrap();
    assert!(!p.alternative);assert_eq!(p.decision.factory,FactoryChoice::Fixed(id(14)));
}
fn newborn(w:&mut World,f:&mut CensusFrame,a:ActorId){
    field(w,f,a,16,29,11,true);
    w.combat.as_mut().unwrap().actors.insert(a,CombatActor{native_target:Fact::Known(None),
        contacts:BTreeMap::from([(id(90),FireContact{compatible:yes(),in_range:no()})]),..Default::default()});
    let o=w.ordinary.as_mut().unwrap();o.actors.insert(a,ordinary::OrdinaryUnit{eligible:yes(),points:Fact::Known(300)});
    o.pairs.insert((a,id(90)),ordinary::OrdinaryPair{native_admitted:yes(),approach_safe:yes(),stationary_safe:yes(),trade_acceptable:yes()});
}
#[test]
fn regional_delivery_binds_exact_receipt_then_waits_for_native_handoff(){
    let (mut w,mut f,mut c,front,r)=regional_setup();let mut sink=Sink::default();
    c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();c.update(&w,&mut sink,8);
    let p=c.production(DecisionId(1)).unwrap().pending.clone().unwrap();
    tick(&mut w,&mut f,25);newborn(&mut w,&mut f,id(31));newborn(&mut w,&mut f,id(32));
    w.production.handoff_ready.insert(id(32)); // same type, not actual receipt
    assert!(c.plan_regional_delivery(&w,&f,DecisionId(1),400,200).is_err());
    w.production.receipts.insert(p.ticket,ProductionReceipt{ticket:p.ticket,factory:p.factory,product:16,tick:25,effect:ReceiptEffect::Delivered(id(31))});
    c.update(&w,&mut sink,8);
    assert_eq!(c.regional_delivery(DecisionId(1)).unwrap().actor,Some(id(31)));
    assert!(c.plan_regional_delivery(&w,&f,DecisionId(1),400,200).is_err());
    tick(&mut w,&mut f,40);w.production.handoff_ready.insert(id(31));
    let task=c.plan_regional_delivery(&w,&f,DecisionId(1),400,200).unwrap();
    assert_eq!(c.ordinary_front(front).unwrap().assignments[&id(31)],task);
    assert!(!c.ordinary_front(front).unwrap().assignments.contains_key(&id(32)));
    assert!(c.regional_delivery(DecisionId(1)).is_none());
    assert_eq!(c.l2.task(task).unwrap().spec.goal,Goal::Attack{target:id(90),risk:Risk::Cautious});
}
#[test]
fn regional_front_cancellation_drops_hint_not_paid_production(){
    let (w,f,mut c,front,r)=regional_setup();let mut sink=Sink::default();
    c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();c.update(&w,&mut sink,8);
    let p=c.production(DecisionId(1)).unwrap().pending.clone().unwrap();
    c.cancel_ordinary_front(front);
    assert!(c.regional_delivery(DecisionId(1)).is_none());
    assert_eq!(c.production(DecisionId(1)).unwrap().pending.as_ref(),Some(&p));
}
#[test]
fn explicit_expansion_saving_does_not_starve_urgent_power_recovery(){
    let (mut w,f)=setup();w.production.finance.as_mut().unwrap().wallet=Fact::Known(2000);
    let mut c=Controller::default();
    assert!(matches!(c.expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Saving{..}));
    // A newer positive emergency assessment must ignore the discretionary hold.
    w.economic.as_mut().unwrap().planned_power=Fact::Known((100,300));
    w.production.finance.as_mut().unwrap().prices.insert(11,500);
    w.production.factories.get_mut(&id(10)).unwrap().buildable.insert(11);
    let p=EconomicPolicy{infantry_target:0,ground_combat_target:2,permit_ore_expansion:false};
    assert!(matches!(c.census_economic_step(&p,&f,DecisionId(2),600,200,&w).unwrap(),
        EconomicReview::Proposed{reason:EconomicReason::RestorePower,decision} if decision.product==11&&decision.reserve_credits==0));
}
#[test]
fn expansion_needs_positive_producer_selection_and_no_conflicting_service_lease(){
    let (w,f)=setup();let mut x=fund();x.makers[0].posts[0].selectable=Fact::Unknown;
    assert_eq!(Controller::default().expansion_funding_step(&w,&f,&x,DecisionId(1),600).unwrap(),FundingReview::Declined);
    let (mut w,f)=setup();w.authority.allowed.insert((id(14),Domain::Forces));
    let mut c=Controller::default();c.plan(Intent{goal:Goal::Reach{cell:key(30,10),xy:(30,10)},candidates:vec![id(14)],
        deadline:600,no_progress_limit:200},&w).unwrap();
    assert_eq!(c.expansion_funding_step(&w,&f,&fund(),DecisionId(1),600).unwrap(),FundingReview::Declined);
}
#[test]
fn regional_wrong_factory_receipt_does_not_bind_a_route(){
    let (mut w,mut f,mut c,front,r)=regional_setup();let mut sink=Sink::default();
    c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();c.update(&w,&mut sink,8);
    let p=c.production(DecisionId(1)).unwrap().pending.clone().unwrap();
    tick(&mut w,&mut f,25);newborn(&mut w,&mut f,id(31));w.production.handoff_ready.insert(id(31));
    w.production.receipts.insert(p.ticket,ProductionReceipt{ticket:p.ticket,factory:id(14),product:16,
        tick:25,effect:ReceiptEffect::Delivered(id(31))});
    c.update(&w,&mut sink,8);
    assert!(c.regional_delivery(DecisionId(1)).unwrap().actor.is_none());
    assert!(c.plan_regional_delivery(&w,&f,DecisionId(1),400,200).is_err());
}
#[test]
fn expired_regional_hint_does_not_cancel_an_unsettled_purchase(){
    let (mut w,mut f,mut c,front,r)=regional_setup();let mut sink=Sink::default();
    c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().unwrap();c.update(&w,&mut sink,8);
    let p=c.production(DecisionId(1)).unwrap().pending.clone().unwrap();
    tick(&mut w,&mut f,461);c.update(&w,&mut sink,8);
    assert!(c.regional_delivery(DecisionId(1)).is_none());
    assert_eq!(c.production(DecisionId(1)).unwrap().pending.as_ref(),Some(&p));
}
#[test]
fn unknown_live_member_does_not_become_a_regional_shortfall(){
    let (mut w,f,mut c,front,r)=regional_setup();
    w.ordinary.as_mut().unwrap().actors.get_mut(&id(16)).unwrap().points=Fact::Unknown;
    assert!(c.plan_regional_reinforcement(&w,&f,front,reinforce(1),&r).unwrap().is_none());
}

// C86: the original assist/mod observation/directive boundary uses actual
// current physical stock, not L2 available stock or an invented loss.
fn assist_frame(w:&World,f:&CensusFrame)->lifecycle::Frame{
    lifecycle::Frame{observed_at:w.tick,session:f.session,complete_scope:yes(),released:BTreeSet::new(),
        census:Some(f.clone()),strategy:Some(lifecycle::StrategicFacts{campaign:no(),field_without_builder:no(),
            alternate_income:no(),core_at_risk:no(),core_threats:BTreeSet::new(),raiders:BTreeSet::new(),
            complete_threats:yes(),known_ore:BTreeMap::new(),complete_ore:yes(),
            native_power_balance:Fact::Known(600),blackout:no()})}
}
#[test]
fn assist_director_physical_points_do_not_disappear_when_actor_is_leased(){
    let (mut w,f)=setup();w.assist=Some(assist_frame(&w,&f));
    let mut c=Controller::default();let mut sink=Sink::default();
    c.plan(Intent{goal:Goal::Reach{cell:key(25,10),xy:(25,10)},candidates:vec![id(16)],
        deadline:500,no_progress_limit:200},&w).unwrap();
    assert_eq!(c.census(&w,&f).unwrap().available_points,0);
    c.update(&w,&mut sink,0);
    let r=c.assist_report(&w).unwrap();assert_eq!(r.fighting_points,300);
    assert_eq!(r.attack_members,0);assert_eq!(r.objective,l0::strategy_policy::Objective::RecoverIncome);
}
#[test]
fn assist_risk_is_current_visible_and_releases_discretionary_expansion(){
    let (mut w,mut f)=setup();let mut c=Controller::default();let mut sink=Sink::default();
    w.assist=Some(assist_frame(&w,&f));c.update(&w,&mut sink,0);
    tick(&mut w,&mut f,150);
    f.visible.insert(id(90),16);
    w.combat=Some(CombatFrame{observed_at:150,targets:BTreeMap::from([(id(90),TargetPresence::Hostile{
        xy:(13,10),health:Fact::Known(300)})]),actors:BTreeMap::new()});
    let mut a=assist_frame(&w,&f);let s=a.strategy.as_mut().unwrap();s.core_at_risk=yes();s.core_threats.insert(id(90));
    w.assist=Some(a);c.update(&w,&mut sink,0);
    let r=c.assist_report(&w).unwrap();assert!(r.core_at_risk&&r.interrupt_savings&&!r.may_expand);
    let mut x=fund();x.observed_at=w.tick;
    assert_eq!(c.expansion_funding_step(&w,&f,&x,DecisionId(99),600).unwrap(),FundingReview::Declined);
}
#[test]
fn assist_hidden_alarm_cannot_be_promoted_to_current_directive(){
    let (mut w,f)=setup();let mut a=assist_frame(&w,&f);
    let s=a.strategy.as_mut().unwrap();s.core_at_risk=yes();s.core_threats.insert(id(90));
    w.assist=Some(a);
    let mut c=Controller::default();let mut sink=Sink::default();c.update(&w,&mut sink,0);
    assert!(c.assist_report(&w).is_none());
}
#[test]
fn assist_new_core_alarm_does_not_cancel_inflight_production(){
    let (mut w,mut f)=setup();let mut c=Controller::default();let mut sink=Sink::default();
    let p=EconomicPolicy{infantry_target:0,ground_combat_target:2,permit_ore_expansion:false};
    assert!(matches!(c.census_economic_step(&p,&f,DecisionId(1),600,200,&w).unwrap(),EconomicReview::Proposed{..}));
    c.update(&w,&mut sink,5);
    let before=c.production(DecisionId(1)).unwrap().pending.as_ref().unwrap().ticket;
    tick(&mut w,&mut f,25);f.visible.insert(id(90),16);
    w.combat=Some(CombatFrame{observed_at:25,targets:BTreeMap::from([(id(90),TargetPresence::Hostile{
        xy:(13,10),health:Fact::Known(300)})]),actors:BTreeMap::new()});
    let mut a=assist_frame(&w,&f);let s=a.strategy.as_mut().unwrap();s.core_at_risk=yes();s.core_threats.insert(id(90));w.assist=Some(a);
    c.update(&w,&mut sink,0);
    assert!(c.assist_report(&w).unwrap().emergency);
    assert_eq!(c.production(DecisionId(1)).unwrap().pending.as_ref().unwrap().ticket,before);
}
