use skylyn::{core::*,ra2::*};
use skylyn::ra2::{micro::{Category,MicroFrame,MicroProfile,MicroContact},
    special::{SpecialFrame,ControllerContact,NativePost,CrushContact},
    raid::{self,RaidFrame,RaidUnit,RaidTarget,RaidPair,RaidThreat,RetreatPost,RaidRequest,RaidStage},
    l0::{combat::FireEstimate,doctrine_policy::Duty,pilot_policy::Preference}};
use std::collections::{BTreeMap,BTreeSet};

fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn yes()->Fact<bool>{Fact::Known(true)}
fn no()->Fact<bool>{Fact::Known(false)}
fn key(x:u16,y:u16)->CellKey{CellKey(i64::from(x)*1000+i64::from(y))}
fn unit(x:u16,y:u16)->UnitFacts{UnitFacts{position:Fact::Known(key(x,y)),
    xy:Some((i32::from(x),i32::from(y))),movement:Fact::Known(BTreeSet::from([Mode::Native]))}}
fn own(w:&mut World,a:ActorId,x:u16,y:u16){
    w.authority.allowed.insert((a,Domain::Forces));w.actors.insert(a,unit(x,y));
    w.combat.as_mut().unwrap().actors.insert(a,CombatActor{native_target:Fact::Known(None),
        weapon_identity:Fact::Known(7),rearm:Fact::Known(0),ammo:Fact::Known(10),
        ..Default::default()});
}
fn hostile(w:&mut World,a:ActorId,x:u16,y:u16){
    let c=w.combat.as_mut().unwrap();
    c.targets.insert(a,TargetPresence::Hostile{xy:(i32::from(x),i32::from(y)),health:Fact::Known(100)});
    for u in c.actors.values_mut(){u.contacts.insert(a,FireContact{compatible:yes(),in_range:yes()});}
}
fn base()->World{
    let mut w=World{tick:1,combat:Some(CombatFrame{observed_at:1,targets:BTreeMap::new(),actors:BTreeMap::new()}),
        ..Default::default()};w.authority.epoch=1;w
}
fn tick(w:&mut World,t:Tick){
    w.tick=t;w.combat.as_mut().unwrap().observed_at=t;
    for f in w.special.values_mut(){f.observed_at=t;}
    for f in w.micro.values_mut(){f.observed_at=t;}
    if let Some(f)=w.raid.as_mut(){f.observed_at=t;}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{fn submit(&mut self,a:ActorId,x:&Action)->bool{self.0.push((a,x.clone()));true}}
fn mv(x:u16,y:u16)->Action{Action::Move{to:key(x,y),mode:Mode::Native}}
fn reach(x:u16,y:u16)->Goal{Goal::Reach{cell:key(x,y),xy:(i32::from(x),i32::from(y))}}
fn intent(g:Goal)->Intent{Intent{goal:g,candidates:vec![id(1)],deadline:600,no_progress_limit:500}}
fn post(x:u16,y:u16)->NativePost{NativePost{xy:(x,y),reachable:yes(),safe_leg:yes(),safe_destination:yes()}}
fn special_world()->World{
    let mut w=base();own(&mut w,id(1),20,20);
    w.special.insert(id(1),SpecialFrame{observed_at:1,origin:key(20,20),extent:(64,64),
        complete:yes(),ground_mobile:yes(),deployed:no(),immune:no(),native_orderable:yes(),
        emergency_interrupt:yes(),can_crush:no(),controllers:BTreeMap::new(),
        posts:BTreeMap::from([(key(14,20),post(14,20)),(key(10,20),post(10,20))]),
        stationary_counter:BTreeMap::new(),approaches:BTreeMap::new(),crush:BTreeMap::new(),
        native_move_target:Fact::Known(None)});w
}
fn psychic(w:&mut World,n:i64,x:u16,y:u16,r:u16){
    hostile(w,id(n),x,y);w.special.get_mut(&id(1)).unwrap().controllers.insert(id(n),
        ControllerContact{xy:(x,y),reach:Fact::Known(r),operational:yes(),affects_actor:yes()});
}
fn micro(w:&mut World,t:ActorId,category:Category){
    let origin=*w.actors[&id(1)].position.known().unwrap();
    w.micro.insert(id(1),MicroFrame{observed_at:w.tick,origin,profile:MicroProfile{
        eligible:yes(),preference:Fact::Known(Preference::Any),duty:Fact::Known(Duty::Line),
        personnel_specialist:no(),native_attack_active:no(),native_move_target:Fact::Known(None),
        interrupt_safe:yes(),upgrade_enabled:yes(),single_live_weapon:yes(),
        weapon_identity:Fact::Known(7),march_fire:yes()},
        contacts:BTreeMap::from([(t,MicroContact{category:Fact::Known(category),
            native_admitted:yes(),contributes:yes(),trade_acceptable:yes(),approach_safe:yes(),
            invulnerable:no(),protected_prize:no(),controlled_friend:no(),shooting_me:no(),
            liberator_or_controller:no(),core_threat:no(),economic_raider:no(),
            allied_ready_fire:Fact::Known(0),max_health:Fact::Known(100),attacking_friendly:no(),
            protected_battery:no(),best_multiplier_milli:Fact::Known(1000),
            fire:Fact::Known(FireEstimate{volley_milli:20_000,output90_milli:40_000,
                direct_reach_cells:8,..Default::default()})})])});
}
#[test]
fn control_egress_preserves_reach_and_resumes_original_destination(){
    let mut w=special_world();psychic(&mut w,90,25,20,5);
    let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_special(intent(reach(10,20)),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),mv(14,20))]);
    assert_eq!(c.l2.task(task).unwrap().spec.goal,reach(10,20));
    tick(&mut w,31);w.actors.insert(id(1),unit(14,20));w.special.get_mut(&id(1)).unwrap().origin=key(14,20);
    c.update(&w,&mut s,10);assert_eq!(s.0.last(),Some(&(id(1),mv(10,20))));
    assert_eq!(c.l2.task(task).unwrap().spec.deadline,600);
}
#[test]
fn every_current_controller_is_checked_not_only_the_nearest(){
    let mut w=special_world();psychic(&mut w,90,25,20,5);psychic(&mut w,91,14,20,1);
    w.special.get_mut(&id(1)).unwrap().posts.insert(key(14,14),post(14,14));
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(reach(10,20)),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),mv(14,14))]);
}
#[test]
fn unsafe_crossing_is_blocked_but_positive_immunity_removes_control_only(){
    let mut w=special_world();psychic(&mut w,90,30,20,3);
    w.special.get_mut(&id(1)).unwrap().posts.insert(key(40,20),post(40,20));
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(reach(40,20)),&w).unwrap();c.update(&w,&mut s,10);assert!(s.0.is_empty());
    tick(&mut w,16);w.special.get_mut(&id(1)).unwrap().immune=yes();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),mv(40,20))]);
}
#[test]
fn missing_special_frame_does_not_restore_unchecked_native_movement(){
    let mut w=special_world();let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(reach(10,20)),&w).unwrap();w.special.clear();
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
}
#[test]
fn warning_band_direct_standoff_requires_actual_range_and_ready_witness(){
    let mut w=special_world();psychic(&mut w,90,26,20,5);micro(&mut w,id(90),Category::Vehicle);
    w.special.get_mut(&id(1)).unwrap().stationary_counter.insert(id(90),yes());
    let mut c=Controller::default();let mut s=Sink::default();
    let t=c.plan_special(intent(reach(10,20)),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(90)})]);
    assert_eq!(c.l2.task(t).unwrap().spec.goal,reach(10,20));
    tick(&mut w,16);psychic(&mut w,90,25,20,5);
    c.update(&w,&mut s,10);assert_eq!(s.0.last(),Some(&(id(1),mv(14,20))));
}
#[test]
fn active_native_counter_is_not_reissued(){
    let mut w=special_world();psychic(&mut w,90,26,20,5);micro(&mut w,id(90),Category::Vehicle);
    w.special.get_mut(&id(1)).unwrap().stationary_counter.insert(id(90),yes());
    w.micro.get_mut(&id(1)).unwrap().profile.native_attack_active=yes();
    w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap().native_target=Fact::Known(Some(id(90)));
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(reach(10,20)),&w).unwrap();c.update(&w,&mut s,10);assert!(s.0.is_empty());
}
#[test]
fn fixed_attack_never_counterfires_at_a_different_controller(){
    let mut w=special_world();psychic(&mut w,90,26,20,5);hostile(&mut w,id(91),23,20);
    micro(&mut w,id(90),Category::Vehicle);
    let p=w.micro[&id(1)].contacts[&id(90)].clone();
    w.micro.get_mut(&id(1)).unwrap().contacts.insert(id(91),p);
    w.special.get_mut(&id(1)).unwrap().stationary_counter.insert(id(90),yes());
    let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_special(intent(Goal::Attack{target:id(91),risk:Risk::Advance}),&w).unwrap();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),mv(14,20))]);
    assert!(matches!(&c.l2.task(task).unwrap().spec.goal,Goal::Attack{target,..} if *target==id(91)));
}
#[test]
fn escape_budget_is_finite_and_missing_emergency_interrupt_blocks(){
    let mut w=special_world();psychic(&mut w,90,25,20,5);
    w.special.get_mut(&id(1)).unwrap().emergency_interrupt=Fact::Unknown;
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(reach(10,20)),&w).unwrap();c.update(&w,&mut s,10);assert!(s.0.is_empty());
    tick(&mut w,16);w.special.get_mut(&id(1)).unwrap().emergency_interrupt=yes();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),mv(14,20))]);
    tick(&mut w,120);c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,166);c.update(&w,&mut s,10);assert_eq!(s.0.last(),Some(&(id(1),mv(10,20))));
    tick(&mut w,320);c.update(&w,&mut s,10);assert_eq!(s.0.len(),2);
}
fn crush_world()->World{
    let mut w=special_world();hostile(&mut w,id(90),21,20);micro(&mut w,id(90),Category::Infantry);
    let f=w.special.get_mut(&id(1)).unwrap();f.can_crush=yes();f.crush.insert(id(90),CrushContact{
        cell:key(21,20),xy:(21,20),native_crushes:yes(),visible_cell:yes(),walkable:yes(),reachable:yes(),safe_leg:yes()});
    w
}
#[test]
fn native_crush_is_move_and_only_exact_observed_destruction_completes_attack(){
    let mut w=crush_world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_special(intent(Goal::Attack{target:id(90),risk:Risk::Advance}),&w).unwrap();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),mv(21,20))]);
    assert!(c.l2.task(task).unwrap().state.active());
    tick(&mut w,16);w.combat.as_mut().unwrap().targets.insert(id(90),TargetPresence::Destroyed);
    c.update(&w,&mut s,10);assert_eq!(c.l2.task(task).unwrap().state,TaskState::Satisfied);
}
#[test]
fn unknown_native_crush_compatibility_never_becomes_move(){
    let mut w=crush_world();w.special.get_mut(&id(1)).unwrap().crush.get_mut(&id(90)).unwrap().native_crushes=Fact::Unknown;
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan_special(intent(Goal::Attack{target:id(90),risk:Risk::Advance}),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(90)})]);
}
fn economic()->RaidTarget{RaidTarget{category:Fact::Known(Category::Vehicle),enslaves:no(),harvester:yes(),
    refinery:no(),base_defense:no(),weapon_records:Fact::Known(0),generates_power:no(),factory:no(),
    invulnerable:no(),protected_prize:no(),controlled_friend:no(),enemy_points:Fact::Known(100)}}
fn retreat()->RetreatPost{RetreatPost{home:key(4,10),xy:(4,10),reachable:yes(),safe_leg:yes(),safe_destination:yes(),native_move_target:Fact::Known(None)}}
fn raid_world()->World{
    let mut w=base();own(&mut w,id(1),10,10);own(&mut w,id(2),11,10);hostile(&mut w,id(90),20,10);
    let mut f=RaidFrame{observed_at:1,rebuilding:no(),units:BTreeMap::new(),
        targets:BTreeMap::from([(id(90),economic())]),pairs:BTreeMap::new()};
    for (a,x) in [(id(1),10),(id(2),11)]{
        f.units.insert(a,RaidUnit{origin:key(x,10),eligible:yes(),health_permille:Fact::Known(900),
            points:Fact::Known(100),complete:yes(),standing_safe:yes(),threats:BTreeMap::new(),retreat:Some(retreat())});
        f.pairs.insert((a,id(90)),RaidPair{origin:key(x,10),target_xy:(20,10),attack_post:(19,10),
            native_admitted:yes(),native_reachable:yes(),perimeter:yes(),pursuit_safe:yes()});
    }
    w.raid=Some(f);w
}
fn request()->RaidRequest{RaidRequest{target:id(90),candidates:BTreeSet::from([id(1),id(2)]),
    home:key(4,10),home_xy:(4,10),deadline:500,no_progress_limit:300}}
fn threat(w:&mut World,reach:u16){
    hostile(w,id(91),15,10);
    for u in w.raid.as_mut().unwrap().units.values_mut(){u.threats.insert(id(91),RaidThreat{
        xy:(15,10),building:false,mobile:true,operational:yes(),dangerous_battery:no(),
        ground_reach:0,control_reach:reach});}
}
#[test]
fn economic_rank_is_trait_based_and_rejects_armed_power(){
    let mut t=economic();assert_eq!(raid::target_rank(&t),Some(2));
    t.enslaves=yes();assert_eq!(raid::target_rank(&t),Some(1));
    t.category=Fact::Known(Category::Building);assert_eq!(raid::target_rank(&t),Some(0));
    t.enslaves=no();t.harvester=no();t.refinery=yes();assert_eq!(raid::target_rank(&t),Some(3));
    t.refinery=no();t.generates_power=yes();assert_eq!(raid::target_rank(&t),Some(4));
    t.weapon_records=Fact::Known(1);assert_eq!(raid::target_rank(&t),None);
    t.weapon_records=Fact::Known(0);t.generates_power=no();t.factory=yes();assert_eq!(raid::target_rank(&t),Some(5));
}
#[test]
fn raid_requires_two_healthy_local_members_and_two_thirds_trade_limit(){
    let mut w=raid_world();let r=request();assert_eq!(raid::review(&w,&r).unwrap().members,vec![id(1),id(2)]);
    w.raid.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().enemy_points=Fact::Known(134);
    assert!(raid::review(&w,&r).is_none());
    w.raid.as_mut().unwrap().targets.get_mut(&id(90)).unwrap().enemy_points=Fact::Known(133);
    assert!(raid::review(&w,&r).is_some());
    w.raid.as_mut().unwrap().units.get_mut(&id(2)).unwrap().health_permille=Fact::Known(699);
    assert!(raid::review(&w,&r).is_none());
}
#[test]
fn raid_crossing_controller_corridor_is_unsafe_even_with_safe_endpoints(){
    let mut w=raid_world();threat(&mut w,1);
    assert_eq!(raid::standing(&w,id(1)),raid::Review::Safe);
    assert_eq!(raid::pursuit(&w,id(1),id(90)),raid::Review::Threat);
    assert!(raid::review(&w,&request()).is_none());
}
#[test]
fn raid_reservation_is_atomic_and_does_not_replace_non_guard_work(){
    let w=raid_world();let mut c=Controller::default();
    let old=c.plan(intent(reach(7,10)),&w).unwrap();
    assert!(c.plan_raid(&w,request()).is_err());
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),Some(old));
    assert!(c.l2.holder(&Resource::Actor(id(2))).is_none());
}
#[test]
fn raid_target_loss_does_not_prevent_observed_threat_withdrawal(){
    let mut w=raid_world();let mut c=Controller::default();let mut s=Sink::default();
    let root=c.plan_raid(&w,request()).unwrap();
    let old=c.raid_operation(root).unwrap().assignments.clone();c.update(&w,&mut s,10);
    assert_eq!(s.0.len(),2);assert!(s.0.iter().all(|(_,a)|a==&(Action::Attack{target:id(90)})));
    tick(&mut w,16);threat(&mut w,4);w.combat.as_mut().unwrap().targets.remove(&id(90));
    c.update(&w,&mut s,10);
    let op=c.raid_operation(root).unwrap();assert_eq!(op.stage,RaidStage::Withdrawing);
    let returning=op.assignments.clone();assert_ne!(old,returning);
    for &t in old.values(){assert_eq!(c.l2.task(t).unwrap().state,TaskState::Cancelled);}
    for &t in returning.values(){assert_eq!(c.l2.task(t).unwrap().spec.goal,reach(4,10));assert_eq!(c.l2.task(t).unwrap().spec.deadline,500);}
    assert_eq!(s.0[2..],[(id(1),mv(4,10)),(id(2),mv(4,10))]);
    tick(&mut w,31);for a in [id(1),id(2)]{w.actors.insert(a,unit(4,10));w.raid.as_mut().unwrap().units.get_mut(&a).unwrap().origin=key(4,10);}
    c.update(&w,&mut s,10);
    for &t in returning.values(){assert_eq!(c.l2.task(t).unwrap().state,TaskState::Satisfied);}
    assert!(c.raid_operation(root).is_none());
}
#[test]
fn missing_retreat_fact_blocks_attack_until_verified_home_leg(){
    let mut w=raid_world();let mut c=Controller::default();let mut s=Sink::default();
    let root=c.plan_raid(&w,request()).unwrap();c.update(&w,&mut s,10);
    tick(&mut w,16);let f=w.raid.as_mut().unwrap();f.units.get_mut(&id(1)).unwrap().standing_safe=no();
    f.units.get_mut(&id(2)).unwrap().retreat=None;
    c.update(&w,&mut s,10);assert_eq!(s.0[2..],[(id(1),mv(4,10))]);
    assert_eq!(c.raid_operation(root).unwrap().stage,RaidStage::Withdrawing);
    tick(&mut w,31);w.raid.as_mut().unwrap().units.get_mut(&id(2)).unwrap().retreat=Some(retreat());
    c.update(&w,&mut s,10);assert_eq!(s.0.last(),Some(&(id(2),mv(4,10))));
}
#[test]
fn stale_raid_frame_neither_attacks_nor_invents_destruction(){
    let mut w=raid_world();let mut c=Controller::default();let mut s=Sink::default();
    let root=c.plan_raid(&w,request()).unwrap();tick(&mut w,2);w.raid.as_mut().unwrap().observed_at=1;
    c.update(&w,&mut s,10);assert!(s.0.is_empty());assert_eq!(c.raid_operation(root).unwrap().stage,RaidStage::Raiding);
}
#[test]
fn newly_nonhostile_prize_withdraws_and_root_can_cancel_after_reassignment(){
    let mut w=raid_world();let mut c=Controller::default();let mut s=Sink::default();
    let root=c.plan_raid(&w,request()).unwrap();c.update(&w,&mut s,10);
    tick(&mut w,16);w.combat.as_mut().unwrap().targets.insert(id(90),TargetPresence::NonHostile);
    c.update(&w,&mut s,10);assert_eq!(c.raid_operation(root).unwrap().stage,RaidStage::Withdrawing);
    let new=c.raid_operation(root).unwrap().assignments.clone();c.cancel_task(root);
    assert!(c.raid_operation(root).is_none());
    for &t in new.values(){assert_eq!(c.l2.task(t).unwrap().state,TaskState::Cancelled);}
}
