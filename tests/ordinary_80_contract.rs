use skylyn::{core::*, ra2::*};
use skylyn::ra2::l0::{ordinary_policy as ordinary, asset_policy as asset,
    asset_recovery_policy as salvage};
use skylyn::ra2::{capture, recovery};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId {ActorId{session:1,native:n,incarnation:1}}
fn yes()->Fact<bool>{Fact::Known(true)}
fn no()->Fact<bool>{Fact::Known(false)}
fn unit(x:i32,y:i32)->UnitFacts{UnitFacts{position:Fact::Known(CellKey(i64::from(x)*1000+i64::from(y))),
    xy:Some((x,y)),movement:Fact::Known(BTreeSet::from([Mode::Native]))}}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{
    fn submit(&mut self,actor:ActorId,action:&Action)->bool{self.0.push((actor,action.clone()));true}
}
fn target()->ordinary::OrdinaryTarget{ordinary::OrdinaryTarget{ordinary:yes(),invulnerable:no(),
    protected_prize:no(),liberation_target:no(),refinery:no(),home_threat:no(),enemy_points:Fact::Known(200)}}
fn pair()->ordinary::OrdinaryPair{ordinary::OrdinaryPair{native_admitted:yes(),approach_safe:yes(),
    stationary_safe:yes(),trade_acceptable:yes()}}
fn ordinary_world()->World{
    let mut w=World{tick:10,..World::default()};w.authority.epoch=1;
    let mut combat=CombatFrame{observed_at:10,targets:BTreeMap::from([
        (id(90),TargetPresence::Hostile{xy:(30,10),health:Fact::Known(500)})]),actors:BTreeMap::new()};
    let mut survey=ordinary::OrdinaryFrame{observed_at:10,offensive_allowed:yes(),core_at_risk:no(),
        actors:BTreeMap::new(),targets:BTreeMap::from([(id(90),target())]),pairs:BTreeMap::new()};
    for i in 1..=4{
        let a=id(i);
        w.authority.allowed.insert((a,Domain::Forces));
        w.actors.insert(a,unit(if i==4 {60}else{10},10+i as i32));
        combat.actors.insert(a,CombatActor{
            contacts:BTreeMap::from([(id(90),FireContact{compatible:yes(),in_range:no()})]),
            native_target:Fact::Known(None),..Default::default()});
        survey.actors.insert(a,ordinary::OrdinaryUnit{eligible:yes(),points:Fact::Known(100)});
        survey.pairs.insert((a,id(90)),pair());
    }
    w.ordinary=Some(survey);w.combat=Some(combat);w
}
fn pop()->BTreeSet<ActorId>{(1..=4).map(id).collect()}
fn request()->OrdinaryRequest{OrdinaryRequest{target:id(90),rally:(10,10),candidates:pop(),
    minimum:3,deadline:500,no_progress_limit:100}}
fn tick(w:&mut World,t:Tick){
    w.tick=t;
    if let Some(f)=w.combat.as_mut(){f.observed_at=t;}
    if let Some(f)=w.ordinary.as_mut(){f.observed_at=t;}
    if let Some(f)=w.capture.as_mut(){f.observed_at=t;}
    if let Some(f)=w.asset_ops.as_mut(){f.observed_at=t;}
    if let Some(f)=w.yard_recovery.as_mut(){f.observed_at=t;}
    if let Some(f)=w.recovery.as_mut(){f.observed_at=t;}
}
#[test]
fn local_cohort_uses_legacy_superiority_and_margin(){
    let w=ordinary_world();
    let f=ordinary::assembled_front(&w,id(90),(10,10),&pop(),3).unwrap();
    assert_eq!(f.required_points,240);assert_eq!(f.local_points,300);
    assert_eq!(f.members,vec![id(1),id(2),id(3)]);
    assert_eq!(ordinary::required_points(1),2);
    assert_eq!(ordinary::assembled_front(&w,id(90),(10,10),&pop(),4),Err(ordinary::ReviewError::Understrength));
}
#[test]
fn ranked_target_never_falls_back_to_incompatible_or_fog(){
    let mut w=ordinary_world();
    assert_eq!(ordinary::ranked_targets(&w,Some((0,0)),(10,10),&pop()).unwrap(),vec![id(90)]);
    for p in w.ordinary.as_mut().unwrap().pairs.values_mut(){p.approach_safe=Fact::Unknown;}
    assert!(ordinary::ranked_targets(&w,None,(10,10),&pop()).unwrap().is_empty());
    for p in w.ordinary.as_mut().unwrap().pairs.values_mut(){p.approach_safe=yes();}
    w.combat.as_mut().unwrap().targets.clear();
    assert!(ordinary::ranked_targets(&w,None,(10,10),&pop()).unwrap().is_empty());
}
#[test]
fn protected_prize_and_specialist_battery_do_not_become_ordinary_targets(){
    let mut w=ordinary_world();
    w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().protected_prize=yes();
    assert_eq!(ordinary::assembled_front(&w,id(90),(10,10),&pop(),3),Err(ordinary::ReviewError::Ineligible));
    let t=w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap();
    t.protected_prize=no();t.ordinary=no();
    assert_eq!(ordinary::assembled_front(&w,id(90),(10,10),&pop(),3),Err(ordinary::ReviewError::Ineligible));
}
#[test]
fn current_core_risk_blocks_new_remote_commitment(){
    let mut w=ordinary_world();w.ordinary.as_mut().unwrap().core_at_risk=yes();
    assert_eq!(ordinary::assembled_front(&w,id(90),(10,10),&pop(),3),Err(ordinary::ReviewError::Understrength));
    w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().home_threat=yes();
    w.ordinary.as_mut().unwrap().offensive_allowed=no();
    assert!(ordinary::assembled_front(&w,id(90),(10,10),&pop(),3).is_ok());
}
#[test]
fn explicit_front_allocates_all_tasks_and_uses_existing_gateway_budget(){
    let w=ordinary_world();let mut c=Controller::default();let mut sink=Sink::default();
    let front=c.plan_ordinary_front(&w,request()).unwrap();
    let f=c.ordinary_front(front).unwrap();assert_eq!(f.assignments.len(),3);
    for (&a,&t) in &f.assignments {
        assert_eq!(c.l2.holder(&Resource::Actor(a)),Some(t));
        assert_eq!(c.l2.task(t).unwrap().spec.goal,Goal::Attack{target:id(90),risk:Risk::Cautious});
    }
    c.update(&w,&mut sink,1);
    assert_eq!(sink.0.len(),1);assert_eq!(sink.0[0].1,Action::Attack{target:id(90)});
    c.update(&w,&mut sink,8);assert_eq!(sink.0.len(),1);
}
#[test]
fn insufficient_or_conflicting_cohort_never_replaces_existing_task(){
    let w=ordinary_world();let mut c=Controller::default();
    let existing=c.plan(Intent{goal:Goal::Attack{target:id(90),risk:Risk::Advance},
        candidates:vec![id(3)],deadline:500,no_progress_limit:100},&w).unwrap();
    assert_eq!(c.plan_ordinary_front(&w,request()),Err(OrdinaryPlanError::Review(ordinary::ReviewError::Understrength)));
    assert_eq!(c.l2.holder(&Resource::Actor(id(3))),Some(existing));
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),None);
}
#[test]
fn no_new_commands_when_fresh_projection_drops_or_member_revoked(){
    let mut w=ordinary_world();let mut c=Controller::default();let mut sink=Sink::default();
    let front=c.plan_ordinary_front(&w,request()).unwrap();
    c.update(&w,&mut sink,1);assert_eq!(sink.0.len(),1);
    w.tick=11; // both surveys now stale
    c.update(&w,&mut sink,8);assert_eq!(sink.0.len(),1);
    tick(&mut w,12);
    w.authority.allowed.remove(&(id(3),Domain::Forces));
    c.update(&w,&mut sink,8);assert_eq!(sink.0.len(),1);
    assert_eq!(c.l2.task(c.ordinary_front(front).unwrap().assignments[&id(3)]).unwrap().state,TaskState::Cancelled);
}
#[test]
fn phase_completion_is_positive_observed_destruction_not_disappearance(){
    let mut w=ordinary_world();let mut c=Controller::default();let mut sink=Sink::default();
    let front=c.plan_ordinary_front(&w,request()).unwrap();
    let ids:Vec<_>=c.ordinary_front(front).unwrap().assignments.values().copied().collect();
    w.combat.as_mut().unwrap().targets.clear();
    c.update(&w,&mut sink,8);
    assert!(ids.iter().all(|i|c.l2.task(*i).unwrap().state==TaskState::Blocked));
    tick(&mut w,11);w.combat.as_mut().unwrap().targets.insert(id(90),TargetPresence::Destroyed);
    c.update(&w,&mut sink,8);
    assert!(ids.iter().all(|i|c.l2.task(*i).unwrap().state==TaskState::Satisfied));
}
#[test]
fn task_pause_in_same_review_means_remaining_members_cannot_launch(){
    let mut w=ordinary_world();let mut c=Controller::default();let mut sink=Sink::default();
    let f=c.plan_ordinary_front(&w,request()).unwrap();
    let task=c.ordinary_front(f).unwrap().assignments[&id(3)];
    // The other two have positive observed progress, but the third times out.
    let one=c.ordinary_front(f).unwrap().assignments[&id(1)];
    let two=c.ordinary_front(f).unwrap().assignments[&id(2)];
    c.l2.observe(one,Evidence::Progress,90);
    c.l2.observe(two,Evidence::Progress,90);
    tick(&mut w,110);
    c.update(&w,&mut sink,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Paused);
    assert!(sink.0.is_empty());
    assert!(c.resume_task(task,400,&w).is_err());
}
#[test]
fn cancel_front_releases_only_matching_old_tasks(){
    let w=ordinary_world();let mut c=Controller::default();
    let f=c.plan_ordinary_front(&w,request()).unwrap();
    c.cancel_ordinary_front(f);assert!(c.ordinary_front(f).is_none());
    assert!((1..=3).all(|i|c.l2.holder(&Resource::Actor(id(i))).is_none()));
}
#[test]
fn retargeting_and_moving_enemy_do_not_reset_watchdog(){
    let mut u=ordinary::Unstarted::new(id(1),id(90),(0,0),(20,0),10);
    assert!(!u.sample(id(1),id(91),(0,0),(10,0),100));
    assert!(!u.sample(id(1),id(90),(1,0),(20,0),200));
    assert!(!u.sample(id(1),id(91),(0,0),(0,5),300));
    assert!(u.stalled(910));
    assert!(u.sample(id(1),id(90),(4,0),(20,0),920));
    assert!(!u.stalled(921));
}
fn site()->asset::Site{asset::Site{
    cell:(20,10),value:Some(asset::Value::Yard),visible:yes(),capturable:yes(),
    hostile:yes(),public:no(),foreign_yard:yes(),easy_capture:yes(),income:no(),
    cash_amount:Fact::Known(0),cash_delay:Fact::Known(1),repair_or_hospital:no(),
    health:Fact::Known(50),max_health:Fact::Known(100),cost:Fact::Known(2000),
    site_safe:yes(),walled:no()}}
fn asset_world()->World{
    let mut w=World{tick:10,..World::default()};w.authority.epoch=1;
    for a in [id(1),id(2)]{w.actors.insert(a,unit(10,10));w.authority.allowed.insert((a,Domain::Forces));}
    let access=capture::CaptureAccess{supported:yes(),ready:yes(),entrances:vec![]};
    w.capture=Some(capture::CaptureFrame{observed_at:10,ownership:BTreeMap::from([(id(90),capture::Ownership::Hostile)]),
        access:BTreeMap::from([((id(1),id(90)),access.clone()),((id(2),id(90)),access)])});
    w.asset_ops=Some(asset::AssetFrame{observed_at:10,sites:BTreeMap::from([(id(90),site())]),
        approaches:BTreeMap::from([((id(1),id(90)),yes()),((id(2),id(90)),yes())]),retired:BTreeSet::new()});
    w
}
#[test]
fn asset_priority_preserves_remaining_capital_and_distance_penalty(){
    let w=asset_world();
    // 10000 + 1000 remaining capital + 1800 easy + 3500 foreign - 1100 distance.
    assert_eq!(asset::capture_priority(&w,id(90),(10,10),false),Some(15200));
    assert_eq!(asset::travel_penalty(Some(asset::Value::Yard),50),4850);
    assert_eq!(asset::muster_capacity(4),1);assert_eq!(asset::retry_delay(10),1440);
    assert_eq!(asset::security_priority(asset::Value::Public,false,50*50,2,true),None);
    assert_eq!(asset::security_priority(asset::Value::Public,false,50*50,3,true),Some(25));
}
#[test]
fn asset_fog_is_scouting_only_not_purchase_or_capture(){
    let mut w=asset_world();let mut m=asset::AssetMemory::default();
    m.observe(&w,1);assert!(m.recon_cells(10).is_empty());
    tick(&mut w,41);w.asset_ops.as_mut().unwrap().sites.clear();w.capture.as_mut().unwrap().ownership.clear();
    m.observe(&w,1);
    assert_eq!(m.recon_cells(41),vec![(20,10)]);
    assert_eq!(asset::status(&w,id(90)),asset::Status::Unseen);
    assert!(!asset::admitted(&w,id(1),id(90)));
    tick(&mut w,42);w.asset_ops.as_mut().unwrap().retired.insert(id(90));m.observe(&w,1);
    assert!(m.recon_cells(42).is_empty());
}
#[test]
fn asset_capture_reuses_exclusive_claim_and_rechecks_route_before_native_submit(){
    let mut w=asset_world();let mut c=Controller::default();let mut sink=Sink::default();
    let t=c.plan_asset_capture(&w,id(90),vec![id(1)],400,100).unwrap();
    assert!(c.plan_asset_capture(&w,id(90),vec![id(2)],400,100).is_err());
    w.asset_ops.as_mut().unwrap().approaches.insert((id(1),id(90)),Fact::Unknown);
    c.update(&w,&mut sink,8);assert!(sink.0.is_empty());
    tick(&mut w,11);w.asset_ops.as_mut().unwrap().approaches.insert((id(1),id(90)),yes());
    c.update(&w,&mut sink,8);assert_eq!(sink.0,vec![(id(1),Action::Capture{target:id(90)})]);
    assert_ne!(c.l2.task(t).unwrap().state,TaskState::Satisfied);
    assert_eq!(c.pending_captures().len(),1);
}
fn yard(captured:bool)->salvage::Yard{salvage::Yard{yard:yes(),orderable:yes(),captured:Fact::Known(captured),
    foreign:no(),health_permille:Fact::Known(1000),visible_attackers:Fact::Known(0),other_home_near:no()}}
fn yard_world()->World{
    let mut w=World{tick:10,..World::default()};w.authority.epoch=1;
    w.actors.insert(id(1),unit(40,10));w.actors.insert(id(2),unit(10,10));
    for a in [id(1),id(2)] {w.authority.allowed.insert((a,Domain::Forces));}
    w.recovery=Some(recovery::RecoveryFrame{observed_at:10,packable:BTreeMap::from([(id(1),yes())]),
        owned:BTreeMap::from([(id(1),yes()),(id(2),yes())])});
    let exit=salvage::Exit{key:CellKey(13010),cell:(13,10),maker_supported:yes(),origin_safe:yes(),
        perimeter_safe_reachable:yes(),ground_playable:yes(),origin:(40,10)};
    w.yard_recovery=Some(salvage::YardRecoveryFrame{observed_at:10,complete_yards:yes(),
        yards:BTreeMap::from([(id(1),yard(true)),(id(2),yard(false))]),
        exits:BTreeMap::from([((id(1),id(2)),vec![exit])]),return_routes:BTreeMap::new()});w
}
#[test]
fn remote_recovery_requires_surviving_anchor_and_captured_or_real_emergency(){
    let mut w=yard_world();let anchors=BTreeSet::from([id(2)]);
    let a=salvage::advise(&w,id(1),None,&anchors).unwrap();assert_eq!(a.anchor,id(2));assert_eq!(a.xy,(13,10));
    assert!(salvage::advise(&w,id(1),None,&BTreeSet::new()).is_none());
    w.yard_recovery.as_mut().unwrap().yards.get_mut(&id(1)).unwrap().captured=no();
    assert!(salvage::advise(&w,id(1),None,&anchors).is_none());
    let y=w.yard_recovery.as_mut().unwrap().yards.get_mut(&id(1)).unwrap();
    y.health_permille=Fact::Known(750);y.visible_attackers=Fact::Known(2);
    assert!(salvage::advise(&w,id(1),None,&anchors).unwrap().emergency);
}
#[test]
fn remote_pack_admission_is_rechecked_and_never_packs_last_yard(){
    let mut w=yard_world();let mut c=Controller::default();let mut sink=Sink::default();
    c.plan_remote_yard_recovery(&w,id(1),None,400,100).unwrap();
    w.recovery.as_mut().unwrap().owned.insert(id(2),no());
    c.update(&w,&mut sink,8);assert!(sink.0.is_empty());
    tick(&mut w,11);w.recovery.as_mut().unwrap().owned.insert(id(2),yes());
    c.update(&w,&mut sink,8);assert_eq!(sink.0,vec![(id(1),Action::Pack)]);
}
#[test]
fn remote_return_requires_exact_successor_route_and_anchor(){
    let mut w=yard_world();
    let anchor=BTreeSet::from([id(2)]);
    let a=salvage::advise(&w,id(1),None,&anchor).unwrap();
    w.recovery.as_mut().unwrap().owned.insert(id(3),yes());
    w.actors.insert(id(3),unit(40,10));
    assert!(!salvage::return_review(&w,&a,id(3),&anchor));
    w.yard_recovery.as_mut().unwrap().return_routes.insert((id(3),id(2),a.post),yes());
    assert!(salvage::return_review(&w,&a,id(3),&anchor));
    w.recovery.as_mut().unwrap().owned.insert(id(2),Fact::Unknown);
    assert!(!salvage::return_review(&w,&a,id(3),&anchor));
}

#[test]
fn unsafe_member_is_not_counted_when_the_remaining_force_is_sufficient() {
    let mut w=ordinary_world();
    w.ordinary.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().enemy_points=Fact::Known(150);
    w.ordinary.as_mut().unwrap().pairs.get_mut(&(id(3),id(90))).unwrap().approach_safe=no();
    let members=BTreeSet::from([id(1),id(2),id(3)]);
    assert_eq!(ordinary::review_front(&w,id(90),2,&members).unwrap(),BTreeSet::from([id(1),id(2)]));
    assert_eq!(ordinary::review_front(&w,id(90),3,&members),Err(ordinary::ReviewError::Understrength));
}
#[test]
fn a_second_ordinary_front_cannot_split_the_same_local_region() {
    let mut w=ordinary_world();let mut c=Controller::default();
    c.plan_ordinary_front(&w,request()).unwrap();
    let t=id(91);
    w.combat.as_mut().unwrap().targets.insert(t,TargetPresence::Hostile{xy:(32,10),health:Fact::Known(400)});
    w.ordinary.as_mut().unwrap().targets.insert(t,target());
    let others=BTreeSet::from([id(5),id(6),id(7)]);
    for a in &others {
        w.actors.insert(*a,unit(30,10));
        w.authority.allowed.insert((*a,Domain::Forces));
        w.combat.as_mut().unwrap().actors.insert(*a,CombatActor{
            contacts:BTreeMap::from([(t,FireContact{compatible:yes(),in_range:no()})]),
            ..Default::default()});
        w.ordinary.as_mut().unwrap().actors.insert(*a,ordinary::OrdinaryUnit{eligible:yes(),points:Fact::Known(100)});
        w.ordinary.as_mut().unwrap().pairs.insert((*a,t),pair());
    }
    assert_eq!(c.plan_ordinary_front(&w,OrdinaryRequest{target:t,rally:(30,10),candidates:others,..request()}),
        Err(OrdinaryPlanError::ExistingFront));
}
#[test]
fn pack_receipt_does_not_grant_unobserved_return_route_or_false_home_arrival() {
    let mut w=yard_world();let mut c=Controller::default();let mut sink=Sink::default();
    c.plan_remote_yard_recovery(&w,id(1),None,400,100).unwrap();
    c.update(&w,&mut sink,8);
    let attempt=c.recovery(id(1)).unwrap().attempt.unwrap();
    assert_eq!(sink.0,vec![(id(1),Action::Pack)]);
    tick(&mut w,11);
    w.actors.remove(&id(1));w.recovery.as_mut().unwrap().owned.insert(id(1),no());
    w.actors.insert(id(3),unit(40,10));w.authority.allowed.insert((id(3),Domain::Forces));
    w.recovery.as_mut().unwrap().owned.insert(id(3),yes());
    w.pack_receipts.push(recovery::PackReceipt{attempt,observed_at:11,successor:id(3)});
    c.update(&w,&mut sink,8);
    assert_eq!(c.recovery(id(1)).unwrap().stage,recovery::RecoveryStage::Returning);
    assert_eq!(sink.0.len(),1);
    tick(&mut w,12);
    w.yard_recovery.as_mut().unwrap().return_routes.insert((id(3),id(2),CellKey(13010)),yes());
    c.update(&w,&mut sink,8);
    assert_eq!(sink.0.last(),Some(&(id(3),Action::Move{to:CellKey(13010),mode:Mode::Native})));
    tick(&mut w,13);w.actors.insert(id(3),unit(13,10));
    w.recovery.as_mut().unwrap().owned.insert(id(2),no());
    c.update(&w,&mut sink,8);
    let task=c.recovery(id(1)).unwrap().task;
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Blocked);
    tick(&mut w,14);w.recovery.as_mut().unwrap().owned.insert(id(2),yes());
    c.update(&w,&mut sink,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Satisfied);
}
