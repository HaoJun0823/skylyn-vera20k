use skylyn::ra2::breach::within_annulus;
#[test]
fn wall_fire_respects_minimum_and_maximum_range(){
    assert!(within_annulus((20,20),(21,20),0,256));
    assert!(!within_annulus((20,20),(21,20),256,1024));
    assert!(!within_annulus((20,20),(25,20),0,768));
    assert!(within_annulus((20,20),(23,20),256,1024));
}
