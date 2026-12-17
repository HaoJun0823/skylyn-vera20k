use skylyn::{core::*,ra2::{*,ability::*,l0::super_area::*}};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Default)]
struct Sink(Vec<Action>);
impl CommandSink<Action> for Sink{
    fn submit(&mut self,_:ActorId,a:&Action)->bool{self.0.push(a.clone());false}
}
#[test]
fn launch_uses_update_budget_and_waits_for_correlated_effect(){
    let source=ActorId{session:1,native:1,incarnation:1};
    let enemy=ActorId{native:2,..source};
    let ability=AbilityId(1);
    let target=CellKey(10);
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(source,Domain::Abilities)])},..World::default()};
    let f=AbilityFrame{observed_at:1,offers:BTreeMap::from([((source,ability),AbilityOffer{
        ready:Fact::Known(true),area:AreaSurvey{observed_at:1,offsets:vec![(0,0)],
        effects:vec![AreaEffect{actor:enemy,cell:(10,10),benefit:Fact::Known(100),risk:Fact::Known(0),forbidden:Fact::Known(false)}],
        admitted:BTreeMap::from([((10,10),target)]),complete:Fact::Known(true)}})]),receipts:vec![]};
    w.abilities=Some(f.clone());
    let mut c=Controller::default();
    let id=c.plan_ability(&w,&f,AbilityDecision{source,ability,target,min_net:1,deadline:100}).unwrap();
    let mut sink=Sink::default();
    c.update(&w,&mut sink,1);
    c.update(&w,&mut sink,1);
    assert_eq!(sink.0.len(),1);
    let LaunchState::Pending(a)=c.ability_job(id).unwrap().state else{panic!("missing pending");};
    w.tick=2;
    w.abilities=None;
    c.update(&w,&mut sink,1);
    assert_eq!(c.ability_job(id).unwrap().state,LaunchState::Pending(a));
    w.tick=3;
    w.abilities=Some(AbilityFrame{observed_at:3,offers:BTreeMap::new(),receipts:vec![
        LaunchReceipt{attempt:a,observed_at:3,effect:LaunchEffect::Applied}]});
    c.update(&w,&mut sink,0);
    assert_eq!(c.ability_job(id).unwrap().state,LaunchState::Settled(LaunchEffect::Applied));
    assert_eq!(c.l2.task(id).unwrap().state,TaskState::Satisfied);
    assert_eq!(sink.0.len(),1);
}
