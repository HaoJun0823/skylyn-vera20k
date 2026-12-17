use skylyn::ra2::l0::investment::*;
#[test]
fn service_load_requires_sustained_current_pressure(){
    let mut q=ServiceLoad::default();
    for at in (0..=600).step_by(30){q.observe(at,usize::from(at==600));}
    assert!(!q.sustained(600,1));
    for at in (630..=1230).step_by(30){q.observe(at,2);}
    assert!(q.sustained(1230,2));
    assert!(!q.sustained(1300,2));
    q.observe(10,2);assert!(!q.sustained(10,2));
}
#[test]
fn idle_or_stale_line_does_not_justify_investment(){
    let mut q=LineWork::default();
    for at in (0..=600).step_by(30){
        q.observe(Sample{at,active:true,product:Some(1),entity:Some(2),progress:(at/30) as u16});
    }
    assert!(q.saturated_at(600));
    assert!(!q.saturated_at(700));
    assert_eq!(running_cost(540,270,900),Some(1500));
    assert!(!funded_capacity(3000,2000,900,1500,1000,Some(1000)));
}
