use skylyn::{core::{ActorId,Fact},ra2::l0::shield::*};
use std::collections::BTreeMap;
#[test]
fn removed_member_cannot_donate_fire(){
    let a=ActorId{session:1,native:1,incarnation:1};
    let b=ActorId{native:2,..a};
    // Combined finish is 70 frames; alone it is 139. Removing b
    // therefore invalidates a's remaining 100-frame combat budget.
    assert!(sustainable_shield_group(100,BTreeMap::from([
        (a,(100_000,100,0)),(b,(100_000,50,0))
    ])).is_empty());
}
#[test]
fn protection_requires_exit_budget(){
    assert!(protected_budget(400,100,110));
    assert!(!protected_budget(399,100,110));
    assert!(withdrawal_due(Fact::Known(190),Fact::Known(100)));
    assert!(!withdrawal_due(Fact::Known(191),Fact::Known(100)));
    assert!(withdrawal_due(Fact::Unknown,Fact::Known(100)));
}
