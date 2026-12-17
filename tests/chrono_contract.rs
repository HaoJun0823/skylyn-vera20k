use skylyn::ra2::l0::chrono::*;
#[test]
fn landing_preserves_relative_formation(){
    assert_eq!(landing_offset((10,10),(30,40),(9,11)),Some((29,41)));
    assert_eq!(landing_offset((10,10),(0,0),(9,11)),None);
}
#[test]
fn rear_bonus_is_relative_to_home(){
    assert!(rear_landing((0,10),(20,10),(30,10)));
    assert!(!rear_landing((40,10),(20,10),(30,10)));
    assert!(!rear_landing((0,10),(20,10),(20,30)));
}
