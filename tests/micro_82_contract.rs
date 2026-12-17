use skylyn::{core::*,ra2::*};
use skylyn::ra2::{micro::{self,Category,MicroContact,MicroFrame,MicroProfile,DirectShot},
    l0::{combat::FireEstimate,doctrine_policy::Duty,pilot_policy::Preference},capture,screen,walk};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn yes()->Fact<bool>{Fact::Known(true)}
fn no()->Fact<bool>{Fact::Known(false)}
fn key(x:i32,y:i32)->CellKey{CellKey(i64::from(x)*1000+i64::from(y))}
fn unit(x:i32,y:i32)->UnitFacts{
    UnitFacts{position:Fact::Known(key(x,y)),xy:Some((x,y)),movement:Fact::Known(BTreeSet::from([Mode::Native]))}
}
fn fire(volley:u64,rate:u64)->FireEstimate{FireEstimate{volley_milli:volley,output90_milli:rate,..Default::default()}}
fn contact(category:Category)->MicroContact{
    MicroContact{category:Fact::Known(category),native_admitted:yes(),contributes:yes(),trade_acceptable:yes(),
        approach_safe:yes(),invulnerable:no(),protected_prize:no(),controlled_friend:no(),shooting_me:no(),
        liberator_or_controller:no(),core_threat:no(),economic_raider:no(),allied_ready_fire:Fact::Known(0),
        max_health:Fact::Known(100),attacking_friendly:no(),protected_battery:no(),
        best_multiplier_milli:Fact::Known(1000),fire:Fact::Known(fire(20_000,40_000))}
}
fn profile()->MicroProfile{
    MicroProfile{eligible:yes(),preference:Fact::Known(Preference::Any),duty:Fact::Known(Duty::Line),
        personnel_specialist:no(),native_attack_active:no(),native_move_target:Fact::Known(None),interrupt_safe:yes(),
        upgrade_enabled:yes(),single_live_weapon:yes(),weapon_identity:Fact::Known(7),march_fire:yes()}
}
fn world()->World{
    let mut w=World{tick:1,..World::default()};
    w.authority.epoch=1;w.authority.allowed.insert((id(1),Domain::Forces));w.actors.insert(id(1),unit(10,10));
    let mut c=CombatFrame{observed_at:1,targets:BTreeMap::new(),actors:BTreeMap::new()};
    let mut own=CombatActor{native_target:Fact::Known(None),weapon_identity:Fact::Known(7),
        rearm:Fact::Known(0),ammo:Fact::Known(10),escort_supported:yes(),..Default::default()};
    let mut f=MicroFrame{observed_at:1,origin:key(10,10),profile:profile(),contacts:BTreeMap::new()};
    for (t,xy,category) in [(id(9),(11,10),Category::Building),(id(10),(14,10),Category::Infantry),(id(11),(15,10),Category::Vehicle)]{
        c.targets.insert(t,TargetPresence::Hostile{xy,health:Fact::Known(100)});
        own.contacts.insert(t,FireContact{compatible:yes(),in_range:yes()});
        f.contacts.insert(t,contact(category));
    }
    c.actors.insert(id(1),own);w.combat=Some(c);w.micro.insert(id(1),f);w
}
fn tick(w:&mut World,t:Tick){
    w.tick=t;w.combat.as_mut().unwrap().observed_at=t;
    if let Some(f)=w.micro.get_mut(&id(1)){f.observed_at=t;}
}
fn pair(w:&mut World,t:ActorId)->&mut MicroContact{w.micro.get_mut(&id(1)).unwrap().contacts.get_mut(&t).unwrap()}
fn native(w:&mut World,target:Option<ActorId>,active:bool){
    w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap().native_target=Fact::Known(target);
    w.micro.get_mut(&id(1)).unwrap().profile.native_attack_active=Fact::Known(active);
}
fn range(w:&mut World,t:ActorId,in_range:bool){w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap().contacts.get_mut(&t).unwrap().in_range=Fact::Known(in_range);}
fn hp(w:&mut World,t:ActorId,h:i32){
    if let Some(TargetPresence::Hostile{health,..})=w.combat.as_mut().unwrap().targets.get_mut(&t){*health=Fact::Known(h);}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{fn submit(&mut self,a:ActorId,x:&Action)->bool{self.0.push((a,x.clone()));true}}
fn last(w:&World)->Option<Action>{
    let mut c=Controller::default();let mut s=Sink::default();c.update(w,&mut s,10);s.0.last().map(|(_,x)|x.clone())
}
fn intent(goal:Goal)->Intent{Intent{goal,candidates:vec![id(1)],deadline:1000,no_progress_limit:400}}
fn reach()->Goal{Goal::Reach{cell:key(30,10),xy:(30,10)}}

#[test]
fn native_ready_self_defence_precedes_liberation_income_and_nearer_structure(){
    let mut w=world();pair(&mut w,id(10)).economic_raider=yes();
    pair(&mut w,id(11)).liberator_or_controller=yes();
    assert_eq!(last(&w),Some(Action::Attack{target:id(11)}));
    pair(&mut w,id(9)).shooting_me=yes();
    assert_eq!(last(&w),Some(Action::Attack{target:id(9)}));
    range(&mut w,id(9),false);
    assert_eq!(last(&w),Some(Action::Attack{target:id(11)}));
}
#[test]
fn preference_and_focus_respect_native_category_and_health(){
    let mut w=world();
    assert_eq!(last(&w),Some(Action::Attack{target:id(10)}));
    w.micro.get_mut(&id(1)).unwrap().profile.preference=Fact::Known(Preference::Armour);
    assert_eq!(last(&w),Some(Action::Attack{target:id(11)}));
    w.micro.get_mut(&id(1)).unwrap().profile.personnel_specialist=yes();
    assert_eq!(last(&w),Some(Action::Attack{target:id(10)}));
    pair(&mut w,id(11)).allied_ready_fire=Fact::Known(2);
    assert_eq!(last(&w),Some(Action::Attack{target:id(11)}));
    hp(&mut w,id(11),50);
    pair(&mut w,id(10)).allied_ready_fire=Fact::Known(3);
    // Low-HP vehicle is not durable focus; an infantry is never a focus
    // target just because many friendly guns are already concentrated there.
    assert_eq!(last(&w),Some(Action::Attack{target:id(10)}));
}
#[test]
fn rejects_invulnerable_prize_controlled_friend_and_unknown_safety(){
    let mut w=world();
    pair(&mut w,id(9)).shooting_me=yes();pair(&mut w,id(9)).protected_prize=yes();
    pair(&mut w,id(10)).controlled_friend=yes();
    pair(&mut w,id(11)).trade_acceptable=Fact::Unknown;
    assert!(last(&w).is_none());
    pair(&mut w,id(11)).trade_acceptable=yes();pair(&mut w,id(11)).invulnerable=yes();
    assert!(last(&w).is_none());
    pair(&mut w,id(11)).invulnerable=no();
    assert_eq!(last(&w),Some(Action::Attack{target:id(11)}));
}
#[test]
fn existing_native_attack_is_not_sent_again_and_urgent_switch_is_gated(){
    let mut w=world();native(&mut w,Some(id(9)),true);
    let mut c=Controller::default();let mut s=Sink::default();
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
    assert_eq!(c.actors.get(id(1)).unwrap().last_step,
        Some(LocalIntent::Engage{target:id(9),risk:Risk::Cautious,guard:true}));
    tick(&mut w,16);pair(&mut w,id(11)).shooting_me=yes();
    w.micro.get_mut(&id(1)).unwrap().profile.interrupt_safe=no();
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
    tick(&mut w,31);w.micro.get_mut(&id(1)).unwrap().profile.interrupt_safe=yes();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(11)})]);
    tick(&mut w,46);native(&mut w,Some(id(11)),true);c.update(&w,&mut s,10);
    assert_eq!(s.0.len(),1);
}
#[test]
fn ap015_upgrade_requires_modeled_large_improvement_and_one_live_weapon(){
    let mut w=world();native(&mut w,Some(id(9)),true);
    pair(&mut w,id(9)).fire=Fact::Known(fire(1000,1000));
    let old=DirectShot::read(fire(1000,1000),100).unwrap();
    let new=DirectShot::read(fire(20_000,40_000),100).unwrap();
    assert!(old.slow()&&new.decisively_improves(old));
    assert!(!old.decisively_improves(new));
    assert_eq!(last(&w),Some(Action::Attack{target:id(10)}));
    w.micro.get_mut(&id(1)).unwrap().profile.single_live_weapon=Fact::Unknown;
    assert!(last(&w).is_none());
    w.micro.get_mut(&id(1)).unwrap().profile.single_live_weapon=yes();
    pair(&mut w,id(9)).protected_battery=yes();assert!(last(&w).is_none());
    pair(&mut w,id(9)).protected_battery=no();
    pair(&mut w,id(9)).fire=Fact::Known(FireEstimate{uncertain:true,..fire(1000,1000)});
    assert!(last(&w).is_none());
}
#[test]
fn missing_old_native_target_projection_does_not_trigger_a_new_attack(){
    let mut w=world();native(&mut w,Some(id(9)),true);
    w.micro.get_mut(&id(1)).unwrap().contacts.remove(&id(9));
    assert!(last(&w).is_none());
}
#[test]
fn real_capture_claim_filters_rank_before_the_final_gate(){
    let mut w=world();let engineer=id(2);
    w.actors.insert(engineer,unit(9,10));w.authority.allowed.insert((engineer,Domain::Forces));
    w.capture=Some(capture::CaptureFrame{observed_at:1,
        ownership:BTreeMap::from([(id(9),capture::Ownership::Hostile)]),
        access:BTreeMap::from([((engineer,id(9)),capture::CaptureAccess{supported:yes(),ready:no(),entrances:vec![]})])});
    pair(&mut w,id(9)).shooting_me=yes();let mut c=Controller::default();let mut s=Sink::default();
    c.plan(Intent{goal:Goal::Capture{target:id(9)},candidates:vec![engineer],deadline:500,no_progress_limit:200},&w).unwrap();
    c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(10)})]);
}
#[test]
fn stale_removed_wrong_origin_or_oversized_projection_never_falls_back(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    // A freshly observed higher-priority enemy is not enough if the
    // actor-specific projection is missing after opting in.
    tick(&mut w,16);w.micro.clear();c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    let mut f=world().micro.remove(&id(1)).unwrap();
    tick(&mut w,31);f.observed_at=31;f.origin=key(999,10);w.micro.insert(id(1),f.clone());
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,46);f.observed_at=46;f.origin=key(10,10);
    for n in 100..400{f.contacts.insert(id(n),contact(Category::Infantry));}
    w.micro.insert(id(1),f);c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
}
#[test]
fn fixed_attack_never_retargets_and_retries_only_positive_native_loss(){
    let mut w=world();pair(&mut w,id(11)).shooting_me=yes();
    let mut c=Controller::default();let mut s=Sink::default();let goal=Goal::Attack{target:id(9),risk:Risk::Advance};
    let task=c.plan(intent(goal.clone()),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(9)})]);
    tick(&mut w,16);native(&mut w,Some(id(9)),true);c.update(&w,&mut s,10);
    assert_eq!(s.0.len(),1);
    tick(&mut w,46);w.micro.get_mut(&id(1)).unwrap().profile.native_attack_active=Fact::Unknown;
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,47);native(&mut w,Some(id(9)),false);c.update(&w,&mut s,10);
    assert_eq!(s.0.len(),2);assert_eq!(s.0[1].1,Action::Attack{target:id(9)});
    assert_eq!(c.l2.task(task).unwrap().spec.goal,goal);
}
#[test]
fn escort_and_screen_keep_role_scope_even_when_prize_is_an_urgent_contact(){
    let mut w=world();let protected=id(2);
    w.actors.insert(protected,unit(10,11));pair(&mut w,id(11)).shooting_me=yes();
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan(intent(Goal::Escort{protectee:protected,destination:key(30,10),xy:(30,10),risk:Risk::Cautious}),&w).unwrap();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(11)})]);
    let site=id(11);w.screen=Some(screen::ScreenFrame{observed_at:1,posts:BTreeMap::from([
        ((id(1),site),vec![screen::ScreenPost{cell:key(10,10),xy:(10,10),reachable:yes(),safe:yes(),covered:yes()}])])});
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan(intent(Goal::Screen{target:site}),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(10)})]);
}
#[test]
fn generic_reach_has_no_local_attack_permission_but_combat_march_does(){
    let mut w=world();let goal=reach();
    let mut c=Controller::default();let mut s=Sink::default();
    c.plan(intent(goal.clone()),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Move{to:key(30,10),mode:Mode::Native})]);
    let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_combat_march(intent(goal.clone()),&w).unwrap();
    c.update(&w,&mut s,10);assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(10)})]);
    tick(&mut w,16);native(&mut w,Some(id(10)),true);
    w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap().ammo=Fact::Known(9);
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,1+micro::ENGAGE_WINDOW);c.update(&w,&mut s,10);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(30,10),mode:Mode::Native})));
    assert_eq!(c.l2.task(task).unwrap().last_progress,1);
    assert_eq!(c.l2.task(task).unwrap().spec.goal,goal);
    tick(&mut w,140);native(&mut w,None,false);
    w.micro.get_mut(&id(1)).unwrap().profile.native_move_target=Fact::Known(Some(key(30,10)));
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),2);
}
#[test]
fn native_fire_inherited_during_march_can_restore_lost_move_without_spam(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    for n in [9,10,11]{range(&mut w,id(n),false);}
    c.plan_combat_march(intent(reach()),&w).unwrap();c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Move{to:key(30,10),mode:Mode::Native})]);
    tick(&mut w,16);range(&mut w,id(10),true);native(&mut w,Some(id(10)),true);
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,16+micro::ENGAGE_WINDOW);
    w.micro.get_mut(&id(1)).unwrap().profile.native_move_target=Fact::Unknown;
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),1);
    tick(&mut w,151);w.micro.get_mut(&id(1)).unwrap().profile.native_move_target=Fact::Known(None);
    c.update(&w,&mut s,10);assert_eq!(s.0.len(),2);
    assert_eq!(s.0[0],s.0[1]);
}
#[test]
fn certified_escape_leg_owns_reach_before_combat_march(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_combat_march(intent(reach()),&w).unwrap();
    w.walk_safety.insert(id(1),walk::WalkFrame{observed_at:1,task,revision:c.l2.task(task).unwrap().revision,
        origin:key(10,10),destination:key(30,10),direct_safe:no(),native_stalled:no(),blocker:None,
        posts:vec![walk::EscapePost{cell:key(10,13),xy:(10,13),reachable:yes(),safe_leg:yes()}]});
    c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Move{to:key(10,13),mode:Mode::Native})]);
}
#[test]
fn fixed_attack_admission_does_not_replace_guard_for_ineligible_pair(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.update(&w,&mut s,10);let guard=c.l2.holder(&Resource::Actor(id(1))).unwrap();
    pair(&mut w,id(9)).native_admitted=no();
    assert!(c.plan(intent(Goal::Attack{target:id(9),risk:Risk::Advance}),&w).is_err());
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),Some(guard));
}

#[test]
fn admission_projection_is_required_even_if_removed_before_first_update(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(intent(Goal::Attack{target:id(9),risk:Risk::Advance}),&w).unwrap();
    let mut f=w.micro.remove(&id(1)).unwrap();tick(&mut w,2);c.update(&w,&mut s,10);
    assert!(s.0.is_empty());assert_eq!(c.l2.task(task).unwrap().state,TaskState::Blocked);
    tick(&mut w,16);f.observed_at=16;w.micro.insert(id(1),f);c.update(&w,&mut s,10);
    assert_eq!(s.0,vec![(id(1),Action::Attack{target:id(9)})]);
}
#[test]
fn guard_scope_never_tracks_a_new_anchor_after_displacement(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    for n in [9,10,11]{range(&mut w,id(n),false);}
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
    tick(&mut w,16);w.actors.insert(id(1),unit(30,10));
    w.micro.get_mut(&id(1)).unwrap().origin=key(30,10);
    w.combat.as_mut().unwrap().targets.insert(id(9),TargetPresence::Hostile{xy:(31,10),health:Fact::Known(100)});
    range(&mut w,id(9),true);pair(&mut w,id(9)).shooting_me=yes();
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
}
#[test]
fn expired_march_window_waits_for_protected_native_cycle_without_extending_task(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan_combat_march(intent(reach()),&w).unwrap();c.update(&w,&mut s,10);
    tick(&mut w,16);native(&mut w,Some(id(10)),true);
    w.micro.get_mut(&id(1)).unwrap().profile.interrupt_safe=no();
    c.update(&w,&mut s,10);
    tick(&mut w,121);c.update(&w,&mut s,10);
    assert_eq!(s.0.len(),1);
    assert_eq!(c.l2.task(task).unwrap().last_progress,1);
    tick(&mut w,136);w.micro.get_mut(&id(1)).unwrap().profile.interrupt_safe=yes();
    c.update(&w,&mut s,10);
    assert_eq!(s.0.last(),Some(&(id(1),Action::Move{to:key(30,10),mode:Mode::Native})));
}

#[test]
fn inactive_native_attack_cannot_credit_weapon_cycle_as_task_progress(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    native(&mut w,Some(id(9)),true);
    let task=c.plan(intent(Goal::Attack{target:id(9),risk:Risk::Advance}),&w).unwrap();
    c.update(&w,&mut s,10);assert!(s.0.is_empty());
    tick(&mut w,16);native(&mut w,Some(id(9)),false);
    let a=w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap();
    a.ammo=Fact::Known(9);a.rearm=Fact::Known(12);
    c.update(&w,&mut s,10);
    assert_eq!(c.l2.task(task).unwrap().last_progress,1);
}
