use skylyn::{core::{ActorId,Fact},ra2::{CellKey,l0::super_area::*}};
use std::collections::BTreeMap;
#[test]
fn empty_center_and_collateral_veto(){
    let actor=|native|ActorId{session:1,native,incarnation:1};
    let effect=|native,cell|AreaEffect{actor:actor(native),cell,benefit:Fact::Known(400),risk:Fact::Known(0),forbidden:Fact::Known(false)};
    let mut s=AreaSurvey{observed_at:10,offsets:rectangular_footprint(3,3).unwrap(),
        effects:vec![effect(1,(9,10)),effect(2,(11,10))],
        admitted:BTreeMap::from([((10,10),CellKey(100))]),complete:Fact::Known(true)};
    assert_eq!(candidates(10,&s,600),vec![(CellKey(100),800)]);
    s.effects.push(AreaEffect{actor:actor(3),cell:(10,11),benefit:Fact::Known(0),risk:Fact::Known(0),forbidden:Fact::Known(true)});
    assert!(candidates(10,&s,600).is_empty());
    assert!(candidates(11,&s,600).is_empty());
}
