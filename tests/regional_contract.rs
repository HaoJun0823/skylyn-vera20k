use skylyn::ra2::regional::*;
#[test]
fn regional_switch_requires_material_saving(){
    assert!(materially_better(Some(90),70));
    assert!(!materially_better(Some(78),70));
    assert!(!materially_better(Some(75),70));
    assert!(materially_better(None,70));
}
