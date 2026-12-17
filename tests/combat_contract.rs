use skylyn::{core::*,ra2::*};
use skylyn::ra2::l0::tactical::{Shell,Threat};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId {ActorId{session:1,native:n,incarnation:1}}
fn key(x:i32,y:i32)->CellKey {CellKey(i64::from(x)*100+i64::from(y))}
fn unit(x:i32,y:i32,mobile:bool)->UnitFacts {
    UnitFacts{position:Fact::Known(key(x,y)),xy:Some((x,y)),
        movement:Fact::Known(if mobile {BTreeSet::from([Mode::Native])} else {BTreeSet::new()})}
}
fn world()->World {
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(id(1),Domain::Forces)])},..World::default()};
    w.actors.insert(id(1),unit(5,5,true));
    w.combat=Some(CombatFrame{observed_at:1,
        targets:BTreeMap::from([(id(9),TargetPresence::Hostile{xy:(9,5),health:Fact::Known(100)})]),
        actors:BTreeMap::from([(id(1),CombatActor{
            contacts:BTreeMap::from([(id(9),FireContact{compatible:Fact::Known(true),in_range:Fact::Known(true)})]),
            native_target:Fact::Known(Some(id(9))),weapon_identity:Fact::Known(7),
            rearm:Fact::Known(0),ammo:Fact::Known(10),extent:(32,32),..CombatActor::default()})])});
    w
}
fn tick(w:&mut World,t:Tick){w.tick=t;if let Some(f)=w.combat.as_mut(){f.observed_at=t;}}
fn own(w:&mut World)->&mut CombatActor {w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap()}
fn attack(risk:Risk,limit:Tick)->Intent {Intent{goal:Goal::Attack{target:id(9),risk},candidates:vec![id(1)],deadline:500,no_progress_limit:limit}}
#[derive(Default)] struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink {fn submit(&mut self,actor:ActorId,a:&Action)->bool{self.0.push((actor,a.clone()));true}}

#[test]
fn cautious_attack_dodges_then_restores_same_intent_v03() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let intent=attack(Risk::Cautious,100);let task=c.plan(intent.clone(),&w).unwrap();
    c.update(&w,&mut s,8);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(9)})]);
    tick(&mut w,16);
    let a=own(&mut w);
    a.shells.push(Shell{impact:(5,5),frames:10,damage:50,spread:0});
    a.posts.insert((5,4),CombatPost{cell:key(5,4),travel_ticks:5});
    c.update(&w,&mut s,8);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(5,4),mode:Mode::Native})));
    assert_eq!(c.actors.get(id(1)).unwrap().last_step,Some(LocalIntent::Engage{target:id(9),risk:Risk::Cautious,guard:false}));
    tick(&mut w,21);w.actors.insert(id(1),unit(5,4,true));own(&mut w).shells.clear();
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),2); // native 15-frame command budget
    tick(&mut w,31);c.update(&w,&mut s,8);
    assert_eq!(s.0.len(),3);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Attack{target:id(9)})));
    assert_eq!(c.l2.task(task).unwrap().spec.goal,intent.goal);
    assert!(c.l2.task(task).unwrap().state.active());
}

#[test]
fn reload_kite_uses_old_exposure_ranking_but_advance_does_not_retreat() {
    for risk in [Risk::Cautious,Risk::Advance] {
        let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
        let task=c.plan(attack(risk,150),&w).unwrap();c.update(&w,&mut s,8);
        tick(&mut w,16);
        let a=own(&mut w);
        a.threats.push(Threat{entity_id:9,cell:(9,5),reach:4,points:100});
        a.rearm=Fact::Known(10);
        a.posts.insert((4,5),CombatPost{cell:key(4,5),travel_ticks:4});
        c.update(&w,&mut s,8);
        match risk {
            Risk::Cautious=>assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(4,5),mode:Mode::Native}))),
            Risk::Advance=>assert_eq!(s.0.len(),1),
        }
        assert_eq!(c.l2.task(task).unwrap().spec.goal,Goal::Attack{target:id(9),risk});
    }
}

#[test]
fn advance_can_dodge_only_without_losing_ground_toward_target() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.plan(attack(Risk::Advance,150),&w).unwrap();c.update(&w,&mut s,8);
    tick(&mut w,16);let a=own(&mut w);
    a.shells.push(Shell{impact:(5,5),frames:20,damage:50,spread:0});
    a.posts.insert((4,5),CombatPost{cell:key(4,5),travel_ticks:1});
    a.posts.insert((6,5),CombatPost{cell:key(6,5),travel_ticks:4});
    c.update(&w,&mut s,8);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(6,5),mode:Mode::Native})));
}

#[test]
fn enemy_health_change_is_not_actor_progress_and_disappearance_is_not_a_kill() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(attack(Risk::Advance,35),&w).unwrap();c.update(&w,&mut s,8);
    tick(&mut w,16);
    w.combat.as_mut().unwrap().targets.insert(id(9),TargetPresence::Hostile{xy:(9,5),health:Fact::Known(5)});
    c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().last_progress,1);
    tick(&mut w,20);w.combat.as_mut().unwrap().targets.clear();c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Blocked);
    tick(&mut w,40);c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Paused);
    assert_eq!(c.l2.task(task).unwrap().end,Some(EndReason::NoProgress));
}

#[test]
fn weapon_cycle_extends_task_but_only_positive_destroyed_fact_completes_it() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(attack(Risk::Advance,20),&w).unwrap();c.update(&w,&mut s,8);
    tick(&mut w,16);own(&mut w).rearm=Fact::Known(15);own(&mut w).ammo=Fact::Known(9);
    c.update(&w,&mut s,8);assert_eq!(c.l2.task(task).unwrap().last_progress,16);
    tick(&mut w,30);c.update(&w,&mut s,8);assert!(c.l2.task(task).unwrap().state.active());
    tick(&mut w,31);w.combat.as_mut().unwrap().targets.insert(id(9),TargetPresence::Destroyed);
    c.update(&w,&mut s,8);assert_eq!(c.l2.task(task).unwrap().state,TaskState::Satisfied);
}

#[test]
fn stale_combat_snapshot_cannot_authorize_a_new_attack_or_dodge() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(attack(Risk::Cautious,100),&w).unwrap();
    w.tick=2; // no fresh frame
    c.update(&w,&mut s,8);assert!(s.0.is_empty());
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Blocked);
}

#[test]
fn native_attack_retry_needs_positive_lost_intent_and_obeys_budget() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.plan(attack(Risk::Advance,150),&w).unwrap();c.update(&w,&mut s,8);
    tick(&mut w,46);own(&mut w).native_target=Fact::Unknown;
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    tick(&mut w,47);own(&mut w).native_target=Fact::Known(None);
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),2);
    tick(&mut w,48);c.update(&w,&mut s,8);assert_eq!(s.0.len(),2);
}

#[test]
fn default_guard_has_one_active_task_and_can_be_replaced_and_resumed() {
    let mut w=world();w.combat=None;
    w.actors.insert(id(2),unit(1,1,false));w.actors.insert(id(3),unit(2,2,true));
    w.authority.allowed.insert((id(2),Domain::Forces));
    let mut c=Controller::default();let mut s=Sink::default();c.update(&w,&mut s,8);
    let guard=c.l2.holder(&Resource::Actor(id(1))).unwrap();
    assert!(matches!(&c.l2.task(guard).unwrap().spec.goal,Goal::Guard{..}));
    assert!(c.l2.holder(&Resource::Actor(id(2))).is_some());
    assert!(c.l2.holder(&Resource::Actor(id(3))).is_none());
    assert!(s.0.is_empty()); // noncombat standby never fabricates an Attack
    let goal=Goal::Reach{cell:key(12,5),xy:(12,5)};
    let mut intent=Intent{goal:goal.clone(),candidates:vec![id(1)],deadline:1,no_progress_limit:20};
    assert!(c.plan(intent.clone(),&w).is_err());
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),Some(guard));
    intent.deadline=25;let task=c.plan(intent,&w).unwrap();
    assert_eq!(c.l2.task(guard).unwrap().state,TaskState::Cancelled);
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),Some(task));
    tick(&mut w,2);c.update(&w,&mut s,8);
    tick(&mut w,25);c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Paused);
    let fallback=c.l2.holder(&Resource::Actor(id(1))).unwrap();
    assert_ne!(fallback,task);
    assert_eq!(c.resume_task(task,100,&w),Ok(2));
    assert_eq!(c.l2.task(fallback).unwrap().state,TaskState::Cancelled);
    assert_eq!(c.l2.task(task).unwrap().spec.goal,goal);
    tick(&mut w,26);c.update(&w,&mut s,8);
    assert_eq!(c.last_attempt(id(1)).unwrap().revision,2);
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),Some(task));
}

#[test]
fn escort_follows_protectee_without_taking_control_and_finishes_by_observation() {
    let mut w=world();w.actors.insert(id(1),unit(1,5,true));w.actors.insert(id(2),unit(7,5,true));
    own(&mut w).escort_supported=Fact::Known(true);
    let project=|tick,x|GroundProjection{observed_at:tick,native_walk_stalled:false,extent:(32,32),posts:BTreeMap::from([((x,5),key(i32::from(x),5))])};
    w.ground_projections.insert(id(1),project(1,5));
    let mut c=Controller::default();let mut s=Sink::default();
    let goal=Goal::Escort{protectee:id(2),destination:key(14,5),xy:(14,5),risk:Risk::Cautious};
    let task=c.plan(Intent{goal:goal.clone(),candidates:vec![id(1),id(2)],deadline:500,no_progress_limit:100},&w).unwrap();
    c.update(&w,&mut s,8);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(5,5),mode:Mode::Native})));
    assert_eq!(c.l2.holder(&Resource::Actor(id(2))),None);
    tick(&mut w,16);w.actors.insert(id(1),unit(5,5,true));w.actors.insert(id(2),unit(10,5,true));
    w.ground_projections.insert(id(1),project(16,8));c.update(&w,&mut s,8);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(8,5),mode:Mode::Native})));
    assert_eq!(c.l2.task(task).unwrap().spec.goal,goal);
    tick(&mut w,31);w.actors.insert(id(1),unit(12,5,true));w.actors.insert(id(2),unit(14,5,true));
    c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Satisfied);
    assert!(s.0.iter().all(|(a,_)|*a==id(1)));
}

#[test]
fn guard_never_uses_an_out_of_range_or_unknown_compatible_weapon() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    own(&mut w).contacts.get_mut(&id(9)).unwrap().in_range=Fact::Known(false);
    c.update(&w,&mut s,8);assert!(s.0.is_empty());
    tick(&mut w,16);own(&mut w).contacts.get_mut(&id(9)).unwrap().in_range=Fact::Known(true);
    own(&mut w).contacts.get_mut(&id(9)).unwrap().compatible=Fact::Unknown;
    c.update(&w,&mut s,8);assert!(s.0.is_empty());
    tick(&mut w,31);own(&mut w).contacts.get_mut(&id(9)).unwrap().compatible=Fact::Known(true);
    c.update(&w,&mut s,8);assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(9)})]);
    assert_eq!(c.l2.active_ids().len(),1);
}
