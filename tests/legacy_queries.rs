use skylyn::{core::Fact, ra2::l0::{economy::*,investment::*,navigation::*,ore::*}};

#[test]
fn ore_targets_keep_reachable_stock_separate_from_currency() {
    assert_eq!(targets(0,0,0),Targets{harvesters:0,refineries:1});
    assert_eq!(targets(55,10,1),Targets{harvesters:1,refineries:1});
    assert_eq!(targets(550,25,1),Targets{harvesters:3,refineries:5});
    let f=EconomyFacts {reachable_stock:Fact::Stale(550),
        mean_haul_distance:Fact::Known(25),refineries:Fact::Known(1)};
    assert_eq!(ore_demand(&f),Fact::Unknown);
}

#[test]
fn observed_workload_needs_sustained_actual_progress() {
    let mut w=LineWork::default();
    for at in (0..=300).step_by(30) {
        w.observe(Sample{at,active:true,product:Some(9),entity:Some(10),progress:(at/30) as u16});
    }
    assert_eq!(w.workload(),(300,300,10)); assert!(w.saturated());
    assert_eq!(w.representative(),Some(9));
    let f=CapacityFacts{free_credits:Fact::Known(10000),facility_price:Fact::Known(1000),
        unit_price:Fact::Known(900),before_duration:Fact::Known(900),
        after_duration:Fact::Known(600),spending_per_minute:Fact::Known(900),
        income_per_minute:Fact::Known(1800)};
    assert_eq!(additional_capacity(&w,&f),Fact::Known(true));
    w.observe(Sample{at:500,active:true,product:Some(9),entity:Some(10),progress:10});
    assert!(!w.saturated()); assert_eq!(additional_capacity(&w,&f),Fact::Unknown);
}

#[test]
fn bounded_ground_route_never_cuts_blocked_diagonal_corner() {
    let result=ground_route((2,2),(0,0),(1,1),|p|p==(0,0)||p==(1,1));
    assert_eq!(result,Err(RouteError::NoRouteInObservedGrid));
    let route=ground_route((5,4),(0,0),(4,0),|p|p!=(2,0)&&p!=(2,1)).unwrap();
    assert_eq!(route.first(),Some(&(0,0))); assert_eq!(route.last(),Some(&(4,0)));
    assert!(route.iter().any(|p|p.1>=2));
    assert!(next_post(&route).is_some());
    assert_eq!(ground_route((0,2),(0,0),(1,1),|_|panic!("invalid extent must not query")),
        Err(RouteError::InvalidGrid));
}
