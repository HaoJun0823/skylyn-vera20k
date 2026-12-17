use skylyn::{core::*,ra2::*};
use skylyn::ra2::{breach, capture, joint, screen, walk, l0::asset_policy as asset};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn yes()->Fact<bool>{Fact::Known(true)}
fn no()->Fact<bool>{Fact::Known(false)}
fn unit(c:i64,x:i32,y:i32)->UnitFacts{
    UnitFacts{position:Fact::Known(CellKey(c)),xy:Some((x,y)),movement:Fact::Known(BTreeSet::from([Mode::Native]))}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{
    fn submit(&mut self,a:ActorId,action:&Action)->bool{self.0.push((a,action.clone()));true}
}
fn site(walled:bool)->asset::Site{
    asset::Site{cell:(20,10),value:Some(asset::Value::Factory),visible:yes(),capturable:yes(),
        hostile:yes(),public:no(),foreign_yard:no(),easy_capture:yes(),income:no(),
        cash_amount:Fact::Known(0),cash_delay:Fact::Known(1),repair_or_hospital:no(),
        health:Fact::Known(50),max_health:Fact::Known(100),cost:Fact::Known(2000),
        site_safe:yes(),walled:Fact::Known(walled)}
}
fn world(walled:bool,screen_ready:bool)->World{
    let mut w=World{tick:10,..World::default()};
    w.authority.epoch=1;
    for (a,c,x,y) in [(id(1),100,19,10),(id(2),200,17,10),(id(3),300,16,10)]{
        w.actors.insert(a,unit(c,x,y));w.authority.allowed.insert((a,Domain::Forces));
    }
    w.capture=Some(capture::CaptureFrame{observed_at:10,ownership:BTreeMap::from([(id(90),capture::Ownership::Hostile)]),
        access:BTreeMap::from([((id(1),id(90)),capture::CaptureAccess{supported:yes(),ready:Fact::Known(!walled),entrances:vec![]})])});
    w.asset_ops=Some(asset::AssetFrame{observed_at:10,sites:BTreeMap::from([(id(90),site(walled))]),
        approaches:BTreeMap::from([((id(1),id(90)),Fact::Known(!walled))]),retired:BTreeSet::new()});
    w.screen=Some(screen::ScreenFrame{observed_at:10,posts:BTreeMap::from([((id(2),id(90)),vec![screen::ScreenPost{
        cell:CellKey(if screen_ready{200}else{201}),xy:if screen_ready{(17,10)}else{(17,11)},
        reachable:yes(),safe:yes(),covered:yes()}])])});
    w.breach=Some(breach::BreachFrame{observed_at:10,entrance_open:BTreeMap::from([(id(90),Fact::Known(!walled))]),
        access:BTreeMap::from([((id(3),id(90),CellKey(400)),breach::WallAccess{wall_xy:(19,10),
            hostile_wall:yes(),compatible_weapon:yes(),posts:vec![breach::FiringPost{
                cell:CellKey(300),xy:(16,10),reachable:yes(),safe:yes(),minimum_range:0,range:1024}]} )])});
    w
}
fn req(walled:bool)->JointRequest{
    JointRequest{target:id(90),engineer:id(1),screens:vec![id(2)],breaker:walled.then_some(id(3)),
        deadline:1000,no_progress_limit:400}
}
fn tick(w:&mut World,now:Tick){
    w.tick=now;w.capture.as_mut().unwrap().observed_at=now;
    w.breach.as_mut().unwrap().observed_at=now;
    w.screen.as_mut().unwrap().observed_at=now;
    w.asset_ops.as_mut().unwrap().observed_at=now;
}
fn open(w:&mut World){
    w.breach.as_mut().unwrap().entrance_open.insert(id(90),yes());
    let site=w.asset_ops.as_mut().unwrap();
    site.sites.get_mut(&id(90)).unwrap().walled=no();
    site.approaches.insert((id(1),id(90)),yes());
    w.capture.as_mut().unwrap().access.get_mut(&(id(1),id(90))).unwrap().ready=yes();
}
#[test]
fn joint_assign_is_atomic_on_duplicate_and_occupied_role(){
    let w=world(true,true);let mut c=Controller::default();
    let existing=c.plan(Intent{goal:Goal::Reach{cell:CellKey(123),xy:(30,30)},candidates:vec![id(3)],
        deadline:400,no_progress_limit:300},&w).unwrap();
    let mut duplicate=req(true);duplicate.screens.push(id(1));
    assert!(c.plan_joint_capture(&w,duplicate).is_err());
    assert!(c.plan_joint_capture(&w,req(true)).is_err());
    assert_eq!(c.l2.active_ids(),vec![existing]);
    assert!(c.l2.holder(&Resource::Actor(id(1))).is_none());
    c.cancel_task(existing);
    let root=c.plan_joint_capture(&w,req(true)).unwrap();
    assert_eq!(c.joint_capture(root).unwrap().tasks().count(),3);
    assert!(c.plan_joint_capture(&w,req(true)).is_err());
}
#[test]
fn screen_then_breach_then_observed_open_then_capture(){
    let mut w=world(true,false);let mut c=Controller::default();let mut sink=Sink::default();
    let root=c.plan_joint_capture(&w,req(true)).unwrap();
    c.update(&w,&mut sink,10);
    assert!(sink.0.contains(&(id(2),Action::Move{to:CellKey(201),mode:Mode::Native})));
    assert!(sink.0.iter().all(|(_,a)|!matches!(a,Action::Breach{..}|Action::Capture{..})));
    tick(&mut w,30);w.actors.insert(id(2),unit(201,17,11));c.update(&w,&mut sink,10);
    assert_eq!(c.joint_capture(root).unwrap().stage,joint::Stage::Clearance);
    assert!(sink.0.contains(&(id(3),Action::Breach{wall:CellKey(400)})));
    assert!(sink.0.iter().all(|(_,a)|!matches!(a,Action::Capture{..})));
    // Accepted force-fire does not mean an entrance has opened.
    tick(&mut w,50);c.update(&w,&mut sink,10);
    assert!(sink.0.iter().all(|(_,a)|!matches!(a,Action::Capture{..})));
    tick(&mut w,70);open(&mut w);c.update(&w,&mut sink,10);
    assert!(sink.0.contains(&(id(1),Action::Capture{target:id(90)})));
    assert!(c.l2.task(root).unwrap().state.active());
    tick(&mut w,90);w.capture.as_mut().unwrap().ownership.insert(id(90),capture::Ownership::Own);
    c.update(&w,&mut sink,10);
    assert_eq!(c.l2.task(root).unwrap().state,TaskState::Satisfied);
    assert!(c.joint_capture(root).is_none());
    assert_eq!(sink.0.iter().filter(|(_,a)|matches!(a,Action::Capture{..})).count(),1);
}
#[test]
fn conflicting_perimeter_or_fog_cannot_authorize_breach(){
    let mut w=world(true,true);
    w.capture.as_mut().unwrap().access.get_mut(&(id(1),id(90))).unwrap().ready=yes();
    assert_eq!(joint::access(&w,id(1),id(90)),joint::Access::Unresolved);
    assert!(Controller::default().plan_joint_capture(&w,req(true)).is_err());
    w.capture.as_mut().unwrap().access.get_mut(&(id(1),id(90))).unwrap().ready=no();
    let mut c=Controller::default();let root=c.plan_joint_capture(&w,req(true)).unwrap();
    let mut sink=Sink::default();w.tick+=1;c.update(&w,&mut sink,10);
    assert!(sink.0.iter().all(|(_,a)|!matches!(a,Action::Breach{..}|Action::Capture{..})));
    assert!(c.l2.task(root).unwrap().state.active());
}
#[test]
fn unsafe_uncovered_post_is_not_screen_admission(){
    let mut w=world(false,false);
    w.screen.as_mut().unwrap().posts.get_mut(&(id(2),id(90))).unwrap()[0].covered=no();
    assert!(matches!(screen::choose(&w,id(2),id(90)),ActorOutput::Need(_)));
    assert!(Controller::default().plan_joint_capture(&w,req(false)).is_err());
}
#[test]
fn support_revocation_on_duplicate_tick_cancels_cohort_without_reissue(){
    let mut w=world(false,false);let mut c=Controller::default();let mut sink=Sink::default();
    let root=c.plan_joint_capture(&w,req(false)).unwrap();
    let screen=c.joint_capture(root).unwrap().screens[0];
    c.update(&w,&mut sink,10);let count=sink.0.len();
    w.authority.allowed.remove(&(id(2),Domain::Forces));
    c.update(&w,&mut sink,10);
    assert_eq!(sink.0.len(),count);
    assert!(c.joint_capture(root).is_none());
    assert_eq!(c.l2.task(root).unwrap().state,TaskState::Cancelled);
    assert_eq!(c.l2.task(screen).unwrap().state,TaskState::Cancelled);
    assert!(c.resume_task(root,1000,&w).is_err());
}
fn walking()->(World,Controller,TaskId){
    let mut w=World{tick:10,..World::default()};w.authority.epoch=1;
    w.authority.allowed.insert((id(1),Domain::Forces));w.actors.insert(id(1),unit(100,10,10));
    let mut c=Controller::default();
    let t=c.plan(Intent{goal:Goal::Reach{cell:CellKey(999),xy:(30,10)},candidates:vec![id(1)],
        deadline:1500,no_progress_limit:1200},&w).unwrap();
    (w,c,t)
}
fn walk_frame(w:&World,c:&Controller,t:TaskId)->walk::WalkFrame{
    walk::WalkFrame{observed_at:w.tick,task:t,revision:c.l2.task(t).unwrap().revision,
        origin:*w.actors[&id(1)].position.known().unwrap(),destination:CellKey(999),
        direct_safe:no(),native_stalled:no(),blocker:None,posts:vec![
            walk::EscapePost{cell:CellKey(101),xy:(10,11),reachable:yes(),safe_leg:Fact::Unknown},
            walk::EscapePost{cell:CellKey(102),xy:(10,13),reachable:yes(),safe_leg:yes()},
            walk::EscapePost{cell:CellKey(103),xy:(10,7),reachable:yes(),safe_leg:yes()}]}
}
#[test]
fn walk_safety_uses_certified_leg_preserves_goal_and_blocks_stale_projection(){
    let (mut w,mut c,t)=walking();let mut sink=Sink::default();
    let f=walk_frame(&w,&c,t);w.walk_safety.insert(id(1),f);
    c.update(&w,&mut sink,10);
    assert_eq!(sink.0,vec![(id(1),Action::Move{to:CellKey(102),mode:Mode::Native})]);
    w.tick=30;w.walk_safety.clear();c.update(&w,&mut sink,10);
    assert_eq!(sink.0.len(),1);
    let f=walk_frame(&w,&c,t);w.walk_safety.insert(id(1),f);
    w.tick=50;w.actors.insert(id(1),unit(102,10,13));
    let mut f=walk_frame(&w,&c,t);f.direct_safe=yes();w.walk_safety.insert(id(1),f);
    c.update(&w,&mut sink,10);
    assert_eq!(sink.0.last(),Some(&(id(1),Action::Move{to:CellKey(999),mode:Mode::Native})));
    assert_eq!(c.l2.task(t).unwrap().spec.goal,Goal::Reach{cell:CellKey(999),xy:(30,10)});
}
#[test]
fn walk_recovery_budget_does_not_restart_on_fresh_facts(){
    let (mut w,mut c,t)=walking();let mut sink=Sink::default();
    for tick in [10,120,310,420,610,900]{
        w.tick=tick;let f=walk_frame(&w,&c,t);w.walk_safety.insert(id(1),f);
        c.update(&w,&mut sink,10);
    }
    assert_eq!(sink.0,vec![(id(1),Action::Move{to:CellKey(102),mode:Mode::Native}),
        (id(1),Action::Move{to:CellKey(103),mode:Mode::Native})]);
}
#[test]
fn walk_wrong_revision_or_origin_never_falls_back_to_move(){
    let (mut w,mut c,t)=walking();let mut sink=Sink::default();
    let mut f=walk_frame(&w,&c,t);f.revision+=1;w.walk_safety.insert(id(1),f);
    c.update(&w,&mut sink,10);assert!(sink.0.is_empty());
    w.tick=30;let mut f=walk_frame(&w,&c,t);f.origin=CellKey(777);w.walk_safety.insert(id(1),f);
    c.update(&w,&mut sink,10);assert!(sink.0.is_empty());
}

#[test]
fn threat_corner_geometry_has_two_legs_and_rejects_offmap(){
    let band=walk::ThreatBand{cell:(20,10),reach:3,extent:(40,40)};
    assert_eq!(walk::corner_leg((10,10),(30,10),band,1),Some((10,14)));
    assert_eq!(walk::corner_leg((10,14),(30,10),band,1),Some((24,14)));
    let edge=walk::ThreatBand{cell:(20,1),..band};
    assert_eq!(walk::corner_leg((10,1),(30,1),edge,-1),None);
}

#[test]
fn cancelled_joint_keeps_unresolved_native_capture_quarantined(){
    let mut w=world(false,true);let mut c=Controller::default();let mut sink=Sink::default();
    let root=c.plan_joint_capture(&w,req(false)).unwrap();
    c.update(&w,&mut sink,10);
    let attempt=c.pending_captures()[0];
    let support=c.joint_capture(root).unwrap().screens[0];
    c.cancel_task(support);
    assert_eq!(c.pending_captures(),&[attempt]);
    assert!(c.plan_joint_capture(&w,req(false)).is_err());
    tick(&mut w,30);
    w.capture_receipts.push(capture::CaptureReceipt{attempt,observed_at:30,effect:capture::CaptureEffect::NoEffect});
    c.update(&w,&mut sink,10);
    assert!(c.pending_captures().is_empty());
    assert!(c.plan_joint_capture(&w,req(false)).is_ok());
}
#[test]
fn actual_bounce_triggers_escape_even_with_direct_safe_native_fact(){
    let (mut w,mut c,t)=walking();let mut sink=Sink::default();
    for i in 0..8{
        w.tick=10+i*20;
        let y=if i%2==0{10}else{11};
        w.actors.insert(id(1),unit(if i%2==0{100}else{104},10,y));
        let mut f=walk_frame(&w,&c,t);f.direct_safe=yes();w.walk_safety.insert(id(1),f);
        c.update(&w,&mut sink,10);
    }
    assert!(sink.0.contains(&(id(1),Action::Move{to:CellKey(999),mode:Mode::Native})));
    assert_eq!(sink.0.last(),Some(&(id(1),Action::Move{to:CellKey(102),mode:Mode::Native})));
}
