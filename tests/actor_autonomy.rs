use skylyn::{core::*, ra2::*};
use std::collections::{BTreeMap, BTreeSet};
fn id(native: i64) -> ActorId {
    ActorId {
        session: 1,
        native,
        incarnation: 0,
    }
}
fn unit(cell: i64, modes: &[Mode]) -> UnitFacts {
    UnitFacts {
        position: Fact::Known(CellKey(cell)),
        xy: Some((cell as i32, 0)),
        movement: Fact::Known(modes.iter().copied().collect()),
    }
}
fn goal(cell: i64) -> Goal {
    Goal::Reach {
        cell: CellKey(cell),
        xy: (cell as i32, 0),
    }
}
fn world(units: Vec<(ActorId, UnitFacts)>) -> World {
    let allowed = units.iter().map(|(id, _)| (*id, Domain::Forces)).collect();
    World {
        tick: 1,
        assist: None,
        chrono: None,
        abilities: None,
        super_area: None,
        native_orders: BTreeMap::new(),
        shield_ops: BTreeMap::new(),
        maritime: None,
        authority: Authority { epoch: 1, allowed },
        actors: units.into_iter().collect::<BTreeMap<_, _>>(),
        graph: None,
        production: ProductionFacts::default(),
        combat: None,
        micro: BTreeMap::new(),
        special: BTreeMap::new(),
        raid: None,
        ordinary: None,
        asset_ops: None,
        yard_recovery: None,
        role_survey: None,
        composition: None,
        economic: None,
        mining: None,
        transport: None,
        screen: None,
        breach: None,
        recovery: None,
        deploy:None, deploy_receipts:vec![], pack_receipts: vec![],
        capture: None,
        capture_receipts: vec![],
        transit_receipts: vec![],
        ground_projections: BTreeMap::new(),
        walk_safety: BTreeMap::new(),
    }
}
fn intent(target: i64, ids: Vec<ActorId>) -> Intent {
    Intent {
        goal: goal(target),
        candidates: ids,
        deadline: 90,
        no_progress_limit: 35,
    }
}
#[derive(Default)]
struct Sink {
    orders: Vec<(ActorId, Action)>,
    reject: bool,
}
impl CommandSink<Action> for Sink {
    fn submit(&mut self, a: ActorId, x: &Action) -> bool {
        self.orders.push((a, x.clone()));
        !self.reject
    }
}
#[test]
fn submission_is_not_completion_and_repeated_render_is_inert() {
    let a = id(1);
    let mut w = world(vec![(a, unit(0, &[Mode::Native]))]);
    let mut c = Controller::default();
    let mut s = Sink::default();
    let task = c.plan(intent(10, vec![a]), &w).unwrap();
    c.update(&w, &mut s, 8);
    c.update(&w, &mut s, 8);
    assert_eq!(s.orders.len(), 1);
    assert!(!c.l2.task(task).unwrap().state.terminal());
    w.tick = 16;
    c.update(&w, &mut s, 8);
    assert_eq!(s.orders.len(), 1);
    w.tick = 17;
    w.actors.insert(a, unit(10, &[Mode::Native]));
    c.update(&w, &mut s, 8);
    assert_eq!(c.l2.task(task).unwrap().state, TaskState::Satisfied);
    assert!(matches!(&c.l2.task(c.l2.holder(&Resource::Actor(a)).unwrap()).unwrap().spec.goal,Goal::Guard{..}));
}
#[test]
fn rejected_order_does_not_complete_or_repeat() {
    let a = id(1);
    let mut w = world(vec![(a, unit(0, &[Mode::Native]))]);
    let mut c = Controller::default();
    let mut s = Sink {
        reject: true,
        ..Sink::default()
    };
    let task = c.plan(intent(10, vec![a]), &w).unwrap();
    c.update(&w, &mut s, 8);
    w.tick = 16;
    c.update(&w, &mut s, 8);
    assert_eq!(s.orders.len(), 1);
    assert!(!c.last_attempt(a).unwrap().submitted);
    assert_ne!(c.l2.task(task).unwrap().state, TaskState::Satisfied);
    w.tick = 40;
    c.update(&w, &mut s, 8);
    assert_eq!(c.l2.task(task).unwrap().state, TaskState::Paused);
}
fn edge(a: i64, b: i64, m: Mode, c: u64) -> Edge {
    Edge {
        from: CellKey(a),
        to: CellKey(b),
        mode: m,
        cost: c,
    }
}
#[test]
fn aircraft_and_tank_have_individual_routes_and_l3_replans() {
    let tank = id(1);
    let flyer = id(2);
    let mut w = world(vec![
        (tank, unit(0, &[Mode::Ground])),
        (flyer, unit(0, &[Mode::Flight])),
    ]);
    w.graph = Some(LocalGraph {
        edges: vec![
            edge(0, 9, Mode::Flight, 1),
            edge(0, 3, Mode::Ground, 2),
            edge(3, 9, Mode::Ground, 3),
            edge(0, 5, Mode::Ground, 5),
            edge(5, 9, Mode::Ground, 5),
        ],
    });
    let mut c = Controller::default();
    let mut s = Sink::default();
    let t1 = c.plan(intent(9, vec![tank]), &w).unwrap();
    let _t2 = c.plan(intent(9, vec![flyer]), &w).unwrap();
    c.update(&w, &mut s, 8);
    assert_eq!(
        s.orders,
        vec![
            (
                tank,
                Action::Move {
                    to: CellKey(3),
                    mode: Mode::Ground
                }
            ),
            (
                flyer,
                Action::Move {
                    to: CellKey(9),
                    mode: Mode::Flight
                }
            )
        ]
    );
    // Remove the bridge route while the tank is still at its start.
    // L2 has not assigned another task or dictated the next waypoint.
    w.tick = 16;
    w.graph
        .as_mut()
        .unwrap()
        .edges
        .retain(|e| e.to != CellKey(3) && e.from != CellKey(3));
    c.update(&w, &mut s, 8);
    assert_eq!(
        s.orders.last(),
        Some(&(
            tank,
            Action::Move {
                to: CellKey(5),
                mode: Mode::Ground
            }
        ))
    );
    assert_eq!(c.actors.get(tank).unwrap().task, Some(t1));
}
#[test]
fn l3_reports_need_rather_than_inventing_flight() {
    let a = id(1);
    let mut w = world(vec![(a, unit(0, &[Mode::Ground]))]);
    w.graph = Some(LocalGraph {
        edges: vec![edge(0, 9, Mode::Flight, 1)],
    });
    let mut c = Controller::default();
    let mut s = Sink::default();
    let task = c.plan(intent(9, vec![a]), &w).unwrap();
    c.update(&w, &mut s, 8);
    assert!(s.orders.is_empty());
    assert_eq!(c.actors.get(a).unwrap().need, Some(Need::RouteSupport));
    assert_eq!(c.l2.task(task).unwrap().state, TaskState::Blocked);
    // Idle actors do not generate strategic tasks.
    let idle = id(3);
    w.actors.insert(idle, unit(0, &[Mode::Flight]));
    w.authority.allowed.insert((idle, Domain::Forces));
    w.tick = 16;
    c.update(&w, &mut s, 8);
    assert!(matches!(&c.l2.task(c.l2.holder(&Resource::Actor(idle)).unwrap()).unwrap().spec.goal,Goal::Guard{..}));
}
#[test]
fn same_frame_revocation_precedes_dispatch() {
    let a = id(1);
    let mut w = world(vec![(a, unit(0, &[Mode::Native]))]);
    let mut c = Controller::default();
    let mut s = Sink::default();
    let task = c.plan(intent(9, vec![a]), &w).unwrap();
    c.update(&w, &mut s, 8);
    w.authority.allowed = BTreeSet::new();
    c.update(&w, &mut s, 8);
    assert_eq!(c.l2.task(task).unwrap().state, TaskState::Cancelled);
    assert_eq!(s.orders.len(), 1);
}

#[test]
fn legacy_ground_recovery_is_local_and_does_not_replace_the_task() {
    let a = id(1);
    let mut w = world(vec![(a, unit(0, &[Mode::Native]))]);
    let mut c = Controller::default();
    let mut s = Sink::default();
    let target = Goal::Reach { cell: CellKey(10), xy: (10,0) };
    let task = c.plan(Intent { goal: target.clone(), candidates: vec![a],
        deadline: 500, no_progress_limit: 200 }, &w).unwrap();
    c.update(&w,&mut s,8);
    assert_eq!(s.orders.len(),1);
    assert_eq!(s.orders[0].1,Action::Move {to:CellKey(10),mode:Mode::Native});
    w.tick=46;
    let mut posts=BTreeMap::new();
    for x in 0u16..=10 { for y in 0u16..=3 {
        if !(x==4 && y<2) { posts.insert((x,y),CellKey(i64::from(x)+100*i64::from(y))); }
    }}
    w.ground_projections.insert(a,GroundProjection{observed_at:w.tick,native_walk_stalled:true,extent:(11,4),posts});
    c.update(&w,&mut s,8);
    assert_eq!(s.orders.len(),2);
    assert!(matches!(&s.orders[1].1,Action::Move {to,mode:Mode::Native} if *to!=CellKey(10)));
    assert_eq!(c.l2.task(task).unwrap().spec.goal,target);
    assert_eq!(c.actors.get(a).unwrap().task,Some(task));
    // Once the per-actor projection is stale it cannot authorize another
    // recovery post. The native original remains the task destination.
    w.tick=61;
    c.update(&w,&mut s,8);
    assert_eq!(s.orders.last(),Some(&(a,Action::Move{to:CellKey(10),mode:Mode::Native})));
}
