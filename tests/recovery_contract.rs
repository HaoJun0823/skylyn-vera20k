use skylyn::{core::*,ra2::*};
use skylyn::ra2::recovery::*;
use std::collections::BTreeMap;
#[test]
fn conversion_requires_exact_attempt_and_unique_successor(){
    let yard=ActorId{session:1,native:1,incarnation:1};
    let maker=ActorId{native:2,..yard};
    let other=ActorId{native:3,..yard};
    let a=PackAttempt{yard,task:TaskId(1),revision:1,tick:10};
    let mut w=World{tick:20,..World::default()};
    w.recovery=Some(RecoveryFrame{observed_at:20,packable:BTreeMap::new(),
        owned:BTreeMap::from([(maker,Fact::Known(true)),(other,Fact::Known(true))])});
    w.pack_receipts.push(PackReceipt{attempt:PackAttempt{revision:2,..a},observed_at:20,successor:maker});
    assert_eq!(successor(&w,a),None);
    w.pack_receipts.push(PackReceipt{attempt:a,observed_at:20,successor:maker});
    assert_eq!(successor(&w,a),Some(maker));
    w.pack_receipts.push(PackReceipt{attempt:a,observed_at:20,successor:other});
    assert_eq!(successor(&w,a),None);
}
