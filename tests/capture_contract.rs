use skylyn::{core::*,ra2::*};
use skylyn::ra2::capture::*;
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
#[test]
fn capture_target_has_exclusive_task_claim(){
    let (a,b,t)=(id(1),id(2),id(3));
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(a,Domain::Forces),(b,Domain::Forces)])},..World::default()};
    for actor in [a,b]{
        w.actors.insert(actor,UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    }
    let access=CaptureAccess{supported:Fact::Known(true),ready:Fact::Known(true),entrances:vec![]};
    w.capture=Some(CaptureFrame{observed_at:1,ownership:BTreeMap::from([(t,Ownership::Hostile)]),access:BTreeMap::from([((a,t),access.clone()),((b,t),access)])});
    let mut c=Controller::default();
    let intent=|actor|Intent{goal:Goal::Capture{target:t},candidates:vec![actor],deadline:100,no_progress_limit:50};
    assert!(c.plan(intent(a),&w).is_ok());
    assert!(c.plan(intent(b),&w).is_err());
    w.tick=2;assert!(!skylyn::ra2::capture::eligible(&w,a,t));
}
#[test]
fn footprint_distance_respects_building_extent(){
    assert_eq!(footprint_distance((10,10),(3,2),(12,11)),0);
    assert_eq!(footprint_distance((10,10),(3,2),(14,11)),2);
}
