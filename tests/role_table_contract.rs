use skylyn::core::Fact;
use skylyn::ra2::l0::role_table::*;
use std::collections::BTreeMap;
fn profile(b:bool,a:[u64;7])->RawRoleProfile{
    RawRoleProfile{purchasable:Fact::Known(b),aim:a.map(Fact::Known)}
}
#[test]
fn common_combat_scale_preserves_relative_strength(){
    let raw=BTreeMap::from([(1,profile(true,[20,80,0,0,0,5,0])),
        (2,profile(true,[100,10,0,0,0,10,0])),
        (3,profile(false,[9999,9999,0,0,0,999,0]))]);
    let t=normalize(&raw).unwrap();
    assert_eq!(t[&1],[200,800,0,0,0,500,0]);
    assert!(!t.contains_key(&3));
}
#[test]
fn unknown_eligible_output_does_not_become_zero(){
    let mut p=profile(true,[1;7]);p.aim[2]=Fact::Unknown;
    assert!(normalize(&BTreeMap::from([(1,p)])).is_none());
}
#[test]
fn alternative_weapons_do_not_add(){
    assert_eq!(best_alternatives(&[[10,20,0,0,0].map(Fact::Known),
        [20,10,0,0,0].map(Fact::Known)]),Some([20,20,0,0,0]));
}

#[test]
fn artillery_preserves_payload_and_range(){
    assert_eq!(artillery(1000,1536,Fact::Known(true)).known(),Some(&0));
    assert_eq!(artillery(1000,3072,Fact::Known(false)).known(),Some(&2000));
    assert_eq!(artillery(1000,3072,Fact::Known(true)).known(),Some(&3000));
    assert!(artillery(1000,3072,Fact::Unknown).known().is_none());
}
