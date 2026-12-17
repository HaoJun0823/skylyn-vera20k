use skylyn::{core::*,ra2::*};
use skylyn::ra2::screen::*;
use std::collections::{BTreeMap,BTreeSet};
#[test]
fn screen_readiness_requires_current_position_and_coverage(){
    let a=ActorId{session:1,native:1,incarnation:1};
    let site=ActorId{native:2,..a};
    let mut w=World{tick:10,authority:Authority{epoch:1,allowed:BTreeSet::from([(a,Domain::Forces)])},..World::default()};
    w.actors.insert(a,UnitFacts{position:Fact::Known(CellKey(3)),xy:Some((3,3)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    w.screen=Some(ScreenFrame{observed_at:10,posts:BTreeMap::from([((a,site),vec![ScreenPost{
        cell:CellKey(3),xy:(3,3),reachable:Fact::Known(true),safe:Fact::Known(true),covered:Fact::Known(true)}])])});
    assert!(ready(&w,a,site));
    w.tick=11;assert!(!ready(&w,a,site));
}
