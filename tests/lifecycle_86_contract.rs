use skylyn::{core::*,ra2::{*,lifecycle::Frame}};
use std::collections::BTreeSet;
fn id()->ActorId{ActorId{session:1,native:1,incarnation:1}}
fn world()->World{
    let mut w=World{tick:1,..Default::default()};w.authority.epoch=1;
    w.authority.allowed.insert((id(),Domain::Forces));
    w.actors.insert(id(),UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    w.assist=Some(Frame{observed_at:1,session:1,complete_scope:Fact::Known(true),released:BTreeSet::new(),census:None,strategy:None});w
}
fn tick(w:&mut World,t:Tick){w.tick=t;w.assist.as_mut().unwrap().observed_at=t;}
fn plan(c:&mut Controller,w:&World,to:i64)->Result<TaskId,PlanError>{
    c.plan(Intent{goal:Goal::Reach{cell:CellKey(to),xy:(to as i32,1)},candidates:vec![id()],deadline:200,no_progress_limit:120},w)
}
#[derive(Default)]
struct Sink(Vec<Action>);
impl CommandSink<Action> for Sink{fn submit(&mut self,_:ActorId,x:&Action)->bool{self.0.push(x.clone());true}}
#[test]
fn duplicate_render_still_applies_sticky_manual_release(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let t=plan(&mut c,&w,10).unwrap();c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    w.assist.as_mut().unwrap().released.insert(id());c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(t).unwrap().end,Some(EndReason::AuthorityLost));assert_eq!(s.0.len(),1);
    tick(&mut w,16);w.assist.as_mut().unwrap().released.clear();
    assert!(plan(&mut c,&w,11).is_err());c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
}
#[test]
fn new_explicit_epoch_can_restore_released_actor(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    w.assist.as_mut().unwrap().released.insert(id());c.update(&w,&mut s,8);
    tick(&mut w,16);w.authority.epoch=2;w.assist.as_mut().unwrap().released.clear();
    let t=plan(&mut c,&w,12).unwrap();c.update(&w,&mut s,8);
    assert!(c.l2.task(t).unwrap().state.active());assert_eq!(s.0,vec![Action::Move{to:CellKey(12),mode:Mode::Native}]);
}
#[test]
fn missing_or_stale_scope_never_downgrades_to_unprojected_commands(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    plan(&mut c,&w,10).unwrap();w.tick=2;c.update(&w,&mut s,8);assert!(s.0.is_empty());
    let f=w.assist.take().unwrap();w.tick=3;c.update(&w,&mut s,8);assert!(s.0.is_empty());
    w.assist=Some(f);tick(&mut w,4);c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
}
#[test]
fn incomplete_scope_does_not_emit_and_cannot_be_new_grant(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    plan(&mut c,&w,10).unwrap();w.assist.as_mut().unwrap().complete_scope=Fact::Unknown;
    c.update(&w,&mut s,8);assert!(s.0.is_empty());assert!(plan(&mut c,&w,11).is_err());
}
#[test]
fn new_session_requires_fresh_controller_not_reused_tasks(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    c.update(&w,&mut s,0);
    tick(&mut w,16);w.assist.as_mut().unwrap().session=2;
    w.authority.allowed.clear();w.actors.clear();
    c.update(&w,&mut s,8);assert!(s.0.is_empty());
    assert!(c.assist_report(&w).is_none());
}

#[test]
fn scheduler_reports_actual_gateway_attempts_once_per_tick(){
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();plan(&mut c,&w,10).unwrap();
    c.update(&w,&mut s,1);let a=c.command_audit().unwrap();
    assert_eq!(a.tick,1);assert_eq!(a.host_attempts(),1);assert_eq!(a.submitted,1);
    c.update(&w,&mut s,1);assert_eq!(c.command_audit(),Some(a));
    tick(&mut w,16);c.update(&w,&mut s,1);
    let next=c.command_audit().unwrap();assert_eq!(next.tick,16);assert_eq!(next.duplicate,1);assert_eq!(next.host_attempts(),0);
}
#[test]
fn gateway_dispositions_are_not_native_effect_receipts(){
    let w=world();let mut l2:Coordinator<Goal>=Coordinator::default();let mut s=Sink::default();
    let t=l2.assign(TaskSpec{actor:id(),domain:Domain::Forces,goal:Goal::Reach{cell:CellKey(10),xy:(10,1)},
        claims:vec![],deadline:30,no_progress_limit:20},&w.authority,1).unwrap();
    let p=Proposal{task:t,revision:1,actor:id(),domain:Domain::Forces,action:Action::Move{to:CellKey(10),mode:Mode::Native}};
    let mut g=Gateway::new(15);assert_eq!(g.submit(&l2,&w.authority,1,p.clone(),&mut s),Submit::Submitted);
    assert_eq!(g.submit(&l2,&w.authority,1,p.clone(),&mut s),Submit::Duplicate);
    let mut changed=p.clone();changed.action=Action::Move{to:CellKey(11),mode:Mode::Native};
    assert_eq!(g.submit(&l2,&w.authority,1,changed,&mut s),Submit::Deferred);
    let mut bad=p;bad.revision=2;assert_eq!(g.submit(&l2,&w.authority,1,bad,&mut s),Submit::Denied);
    let a=g.audit().unwrap();assert_eq!((a.submitted,a.duplicate,a.deferred,a.denied,a.host_attempts()),(1,1,1,1,1));
    assert_eq!(l2.task(t).unwrap().state,TaskState::Assigned);
}
