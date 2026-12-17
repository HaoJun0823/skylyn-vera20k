use skylyn::ra2::expansion::*;
use std::collections::BTreeMap;
#[test]
fn ore_aim_excludes_existing_base_and_isolated_tile(){
    let ore=BTreeMap::from([((1,1),20),((20,20),0),((35,35),7),((36,35),7)]);
    assert_eq!(expansion_aim(&ore,(0,0),&[(0,0)]),Some((35,35)));
}
#[test]
fn journey_progress_requires_actual_approach(){
    assert_eq!(expansion_progress((20,20),(10,10),5,(9,9),100),((10,10),5));
    assert_eq!(expansion_progress((20,20),(10,10),5,(11,11),100),((11,11),100));
    assert!(maker_trip_stalled(365,5));
    assert!(!retry_blocked_site(245,5));
}

#[test]
fn deployment_rejects_conflicting_conversion_receipts(){
    use skylyn::{core::*,ra2::CellKey};
    let maker=ActorId{session:1,native:1,incarnation:1};
    let yard=ActorId{native:2,..maker};
    let mut d=Deployment::new(maker,CellKey(8),77,100);
    let a=DeployAttempt{maker,site:CellKey(8),yard_type:77,task:TaskId(1),revision:1,tick:10};
    assert!(d.record(a));
    let f=DeployFrame{observed_at:20,makers:BTreeMap::new(),admitted:BTreeMap::new(),
        yards:BTreeMap::from([(yard,Fact::Known(77))]),retired:BTreeMap::from([(maker,Fact::Known(true))])};
    let r=DeployReceipt{attempt:a,observed_at:20,effect:DeployEffect::Converted(yard)};
    assert!(!d.settle(20,&f,&[r,DeployReceipt{effect:DeployEffect::NoEffect,..r}]));
    assert!(d.settle(20,&f,&[r]));
    assert_eq!(d.phase,DeploymentPhase::Completed(yard));
}
#[test]
fn yard_stance_protection_follows_successor(){
    use skylyn::core::ActorId;
    let yard=ActorId{session:1,native:2,incarnation:1};
    let mut c=YardCommitments::default();c.protect(yard,100);
    assert!(c.committed(yard,999));assert!(!c.committed(yard,1000));
    c.expire(1000);
}
