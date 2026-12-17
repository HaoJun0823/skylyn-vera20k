use skylyn::{core::*,ra2::*};
use skylyn::ra2::transport::*;
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
#[test]
fn transport_reserves_both_actors_and_requires_current_pair_evidence(){
    let (p,c,d)=(id(1),id(2),CellKey(30));
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(p,Domain::Forces),(c,Domain::Forces)])},..World::default()};
    w.transport=Some(TransportFrame{observed_at:1,pairs:BTreeMap::from([((p,c,d),Passage{
        compatible:Fact::Known(true),seat_available:Fact::Known(true),aboard:Fact::Known(false),
        boarding_ready:Fact::Known(false),pickup:Fact::Known(CellKey(5)),dropoff:Fact::Known(CellKey(29)),
        unload_ready:Fact::Known(false),delivered:Fact::Known(false)
    })])});
    let mut brain=Controller::default();
    let (a,b)=brain.plan_transport(p,c,d,100,30,&w).unwrap();
    assert_eq!(brain.l2.holder(&Resource::Actor(p)),Some(a));
    assert_eq!(brain.l2.holder(&Resource::Actor(c)),Some(b));
    assert!(brain.plan_transport(p,c,d,100,30,&w).is_err());
    w.tick=2;
    assert!(!skylyn::ra2::transport::eligible(&w,p,c,d));
}
