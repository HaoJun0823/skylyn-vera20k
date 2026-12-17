use skylyn::{core::*,ra2::*};
use skylyn::ra2::{capture::*,recovery::*};
use std::collections::{BTreeMap,BTreeSet};
#[test]
fn capture_recovery_keeps_root_when_capture_task_finishes(){
    let a=ActorId{session:1,native:1,incarnation:1};
    let yard=ActorId{native:2,..a};
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(a,Domain::Forces),(yard,Domain::Forces)])},..World::default()};
    w.actors.insert(a,UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    w.capture=Some(CaptureFrame{observed_at:1,ownership:BTreeMap::from([(yard,Ownership::Hostile)]),
        access:BTreeMap::from([((a,yard),CaptureAccess{supported:Fact::Known(true),ready:Fact::Known(true),entrances:vec![]})])});
    let mut c=Controller::default();
    let task=c.plan_capture_recovery(yard,vec![a],CellKey(8),(8,8),100,50,&w).unwrap();
    assert_eq!(c.recovery(yard).unwrap().stage,RecoveryStage::Capturing);
    let rev=c.l2.task(task).unwrap().revision;
    c.l2.observe_revision(task,rev,Evidence::Satisfied,2);
    assert_eq!(c.recovery(yard).unwrap().stage,RecoveryStage::Capturing);
    assert!(c.plan_capture_recovery(yard,vec![a],CellKey(8),(8,8),100,50,&w).is_err());
}
