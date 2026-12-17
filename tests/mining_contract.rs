use skylyn::{core::*,ra2::*};
use std::collections::{BTreeMap,BTreeSet};
fn id(native:i64)->ActorId {ActorId{session:1,native,incarnation:1}}
fn post(cell:i64,x:u16,haul:u32)->OrePost{
    OrePost{cell:CellKey(cell),xy:(x,0),ore:Fact::Known(0),safe_reachable:Fact::Known(true),haul,workers:0}
}
fn world()->World {
    let actor=id(1);let refinery=id(2);
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(actor,Domain::Forces)])},..World::default()};
    w.actors.insert(actor,UnitFacts{position:Fact::Known(CellKey(0)),xy:Some((0,0)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    w.mining=Some(MiningFrame{observed_at:1,miners:BTreeMap::from([(actor,MinerFacts{
        harvest_supported:Fact::Known(true),return_supported:Fact::Known(true),cargo:Fact::Known(0),capacity:Fact::Known(4),
        phase:Fact::Known(MiningPhase::Idle),routes:BTreeMap::from([(refinery,RefineryRoute{
            usable:Fact::Known(true),refinery_xy:(1,0),
            fields:BTreeMap::from([(CellKey(10),post(10,10,9)),(CellKey(60),post(60,60,59))]),deliveries:Fact::Known(0)
        })])})])});
    w
}
fn facts(w:&mut World)->&mut MinerFacts{w.mining.as_mut().unwrap().miners.get_mut(&id(1)).unwrap()}
fn advance(w:&mut World,t:Tick){
    w.tick=t;w.mining.as_mut().unwrap().observed_at=t;
}
fn intent(limit:Tick)->Intent {Intent{goal:Goal::Harvest{refinery:id(2),max_haul:100},
    candidates:vec![id(1)],deadline:1000,no_progress_limit:limit}}
#[derive(Default)]
struct Sink(Vec<Action>);
impl CommandSink<Action> for Sink {
    fn submit(&mut self,_:ActorId,x:&Action)->bool{self.0.push(x.clone());true}
}

#[test]
fn miner_selects_field_and_completes_native_return_without_finishing_ongoing_duty() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let t=c.plan(intent(100),&w).unwrap();
    c.update(&w,&mut s,8);
    assert_eq!(s.0,vec![Action::Harvest{refinery:id(2),cell:CellKey(10)}]);
    advance(&mut w,16);
    facts(&mut w).phase=Fact::Known(MiningPhase::Harvesting(CellKey(10)));
    facts(&mut w).cargo=Fact::Known(2);
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    assert_eq!(c.l2.task(t).unwrap().last_progress,16);
    advance(&mut w,31);facts(&mut w).cargo=Fact::Known(4);
    c.update(&w,&mut s,8);
    assert_eq!(s.0.last(),Some(&Action::ReturnOre{refinery:id(2)}));
    advance(&mut w,46);facts(&mut w).phase=Fact::Known(MiningPhase::Unloading(id(2)));
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),2);
    advance(&mut w,61);facts(&mut w).cargo=Fact::Known(0);
    facts(&mut w).phase=Fact::Known(MiningPhase::Idle);
    facts(&mut w).routes.get_mut(&id(2)).unwrap().deliveries=Fact::Known(1);
    c.update(&w,&mut s,8);
    assert_eq!(s.0.len(),3);assert_eq!(c.l2.task(t).unwrap().last_progress,61);
    assert!(c.l2.task(t).unwrap().state.active());
}
#[test]
fn stale_ore_and_native_service_are_not_guessed_or_interrupted() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let m=facts(&mut w);
    m.routes.get_mut(&id(2)).unwrap().fields.get_mut(&CellKey(10)).unwrap().ore=Fact::Stale(3);
    let task=c.plan(intent(100),&w).unwrap();
    c.update(&w,&mut s,8);
    assert_eq!(s.0,vec![Action::Harvest{refinery:id(2),cell:CellKey(60)}]);
    advance(&mut w,16);facts(&mut w).phase=Fact::Known(MiningPhase::Unloading(id(2)));
    c.cancel_task(task);
    let result=c.plan(Intent{goal:Goal::Reach{cell:CellKey(50),xy:(50,0)},candidates:vec![id(1)],deadline:500,no_progress_limit:100},&w);
    assert_eq!(result,Err(PlanError::NoCandidate));
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    assert_eq!(c.l2.holder(&Resource::Actor(id(1))),None);
}
#[test]
fn changing_native_destination_without_cargo_or_approach_is_not_progress() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(intent(40),&w).unwrap();
    c.update(&w,&mut s,8);
    advance(&mut w,16);facts(&mut w).phase=Fact::Known(MiningPhase::Harvesting(CellKey(10)));
    c.update(&w,&mut s,8);
    advance(&mut w,31);facts(&mut w).phase=Fact::Known(MiningPhase::Harvesting(CellKey(60)));
    c.update(&w,&mut s,8);
    advance(&mut w,46);c.update(&w,&mut s,8);
    assert_eq!(c.l2.task(task).unwrap().state,TaskState::Paused);
    assert_eq!(c.l2.task(task).unwrap().end,Some(EndReason::NoProgress));
}
#[test]
fn revoked_authority_and_stale_mining_snapshot_do_not_submit_new_orders() {
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let task=c.plan(intent(100),&w).unwrap();c.update(&w,&mut s,8);
    w.tick=16; // stale frame
    facts(&mut w).cargo=Fact::Known(4);c.update(&w,&mut s,8);
    assert_eq!(s.0.len(),1);
    advance(&mut w,31);w.authority.allowed.clear();c.update(&w,&mut s,8);
    assert_eq!(s.0.len(),1);assert_eq!(c.l2.task(task).unwrap().state,TaskState::Cancelled);
}
