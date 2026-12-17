use skylyn::{core::*,ra2::{*,native_orders::*}};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn k<T>(v:T)->Fact<T>{Fact::Known(v)}
fn world()->World{
    let a=id(1);let t=id(9);
    let mut w=World{tick:1,..Default::default()};w.authority.epoch=1;w.authority.allowed.insert((a,Domain::Forces));
    w.actors.insert(a,UnitFacts{position:k(CellKey(1)),xy:Some((1,1)),movement:k(BTreeSet::from([Mode::Native]))});
    let mut c=CombatActor::default();c.native_target=k(None);c.contacts.insert(t,FireContact{compatible:k(true),in_range:k(true)});
    w.combat=Some(CombatFrame{observed_at:1,targets:BTreeMap::from([(t,TargetPresence::Hostile{xy:(5,5),health:k(100)})]),
        actors:BTreeMap::from([(a,c)])});
    w.native_orders.insert(a,OrderFrame{observed_at:1,origin:CellKey(1),extent:(64,64),orderable:k(true),manual:k(false),
        spawned:k(true),factory_handoff:k(true),warping:k(false),yard_maker:k(false),disposable:k(false),
        bomb_planter:k(false),aircraft:k(false),ammo_ready:k(false),service:k(None),native_target:k(None),native_move_target:k(None),
        hold_supported:k(true),pack_supported:k(true),deploy_supported:k(true),
        cells:BTreeMap::from([(CellKey(2),NativeCell{xy:(2,2),admitted:k(true),reachable:k(true)})]),
        attacks:BTreeMap::from([(t,AttackProof{admitted:k(true),hurts:k(true),doctrine_ok:k(true),air_safe:k(true),
            visible:k(true),invulnerable:k(false),protected:k(false)})]),objects:BTreeMap::new()});
    w
}
fn frame(w:&mut World)->&mut OrderFrame{w.native_orders.get_mut(&id(1)).unwrap()}
fn mv()->Action{Action::Move{to:CellKey(2),mode:Mode::Native}}
fn attack()->Action{Action::Attack{target:id(9)}}
fn tick(w:&mut World,n:Tick){w.tick=n;frame(w).observed_at=n;w.combat.as_mut().unwrap().observed_at=n;}
#[derive(Default)]
struct Sink(Vec<Action>);
impl CommandSink<Action> for Sink{fn submit(&mut self,_:ActorId,v:&Action)->bool{self.0.push(v.clone());true}}
fn reach(c:&mut Controller,w:&World)->TaskId{
    c.plan(Intent{goal:Goal::Reach{cell:CellKey(2),xy:(2,2)},candidates:vec![id(1)],
        deadline:300,no_progress_limit:200},w).unwrap()
}
#[test]
fn stale_and_missing_projection_never_downgrade_opted_in_task(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();reach(&mut c,&w);
    w.tick=2;c.update(&w,&mut s,1);assert!(s.0.is_empty());
    w.tick=3;w.native_orders.clear();c.update(&w,&mut s,1);assert!(s.0.is_empty());
}
#[test]
fn exact_native_move_rearm_requires_observed_loss(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();reach(&mut c,&w);
    c.update(&w,&mut s,1);assert_eq!(s.0,vec![mv()]);
    tick(&mut w,46);frame(&mut w).native_move_target=k(Some(CellKey(2)));c.update(&w,&mut s,1);assert_eq!(s.0.len(),1);
    tick(&mut w,61);frame(&mut w).native_move_target=Fact::Unknown;c.update(&w,&mut s,1);assert_eq!(s.0.len(),1);
    tick(&mut w,76);frame(&mut w).native_move_target=k(None);c.update(&w,&mut s,1);assert_eq!(s.0,vec![mv(),mv()]);
}
#[test]
fn off_map_and_unreachable_native_cells_block(){
    let mut w=world();let c=CellKey(2);
    frame(&mut w).cells.get_mut(&c).unwrap().xy=(64,2);assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
    let p=frame(&mut w).cells.get_mut(&c).unwrap();p.xy=(2,2);p.reachable=k(false);
    assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
}
#[test]
fn service_owner_blocks_unrelated_command(){
    let mut w=world();frame(&mut w).service=k(Some(Service::Capture(id(9))));
    assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
    assert_eq!(check(&w,id(1),&Action::Capture{target:id(9)},true),Gate::Wait);
}
#[test]
fn native_attack_aircraft_rearm_and_ground_roles(){
    let mut w=world();assert_eq!(check(&w,id(1),&attack(),true),Gate::Allow);
    frame(&mut w).aircraft=k(true);assert_eq!(check(&w,id(1),&attack(),true),Gate::Blocked);
    frame(&mut w).ammo_ready=k(true);assert_eq!(check(&w,id(1),&attack(),true),Gate::Allow);
    frame(&mut w).yard_maker=k(true);assert_eq!(check(&w,id(1),&attack(),true),Gate::Blocked);
}
#[test]
fn actual_matching_attack_is_held_and_inconsistent_target_is_blocked(){
    let mut w=world();frame(&mut w).native_target=k(Some(id(9)));
    assert_eq!(check(&w,id(1),&attack(),true),Gate::Blocked);
    w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap().native_target=k(Some(id(9)));
    assert_eq!(check(&w,id(1),&attack(),true),Gate::Wait);
}
#[test]
fn native_manual_handoff_and_warp_are_not_permitted(){
    let mut w=world();frame(&mut w).manual=k(true);
    assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
    let f=frame(&mut w);f.manual=k(false);f.factory_handoff=k(false);
    assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
    let f=frame(&mut w);f.factory_handoff=k(true);f.warping=Fact::Unknown;
    assert_eq!(check(&w,id(1),&mv(),true),Gate::Blocked);
}
#[test]
fn protected_hidden_or_invulnerable_target_never_reaches_gateway(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.plan(Intent{goal:Goal::Attack{target:id(9),risk:Risk::Advance},candidates:vec![id(1)],
        deadline:300,no_progress_limit:200},&w).unwrap();
    frame(&mut w).attacks.get_mut(&id(9)).unwrap().protected=k(true);
    c.update(&w,&mut s,1);assert!(s.0.is_empty());
    tick(&mut w,16);let p=frame(&mut w).attacks.get_mut(&id(9)).unwrap();p.protected=k(false);p.invulnerable=k(true);
    c.update(&w,&mut s,1);assert!(s.0.is_empty());
    tick(&mut w,31);let p=frame(&mut w).attacks.get_mut(&id(9)).unwrap();p.invulnerable=k(false);p.visible=k(false);
    c.update(&w,&mut s,1);assert!(s.0.is_empty());
}
