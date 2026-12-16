use skylyn::core::*;
fn actor(n: i64) -> ActorId {
    ActorId {
        session: 1,
        native: n,
        incarnation: 0,
    }
}
fn auth(ids: &[ActorId]) -> Authority {
    Authority {
        epoch: 1,
        allowed: ids.iter().map(|id| (*id, Domain::Forces)).collect(),
    }
}
fn spec(a: ActorId) -> TaskSpec<&'static str> {
    TaskSpec {
        actor: a,
        domain: Domain::Forces,
        goal: "fixture",
        claims: vec![],
        deadline: 100,
        no_progress_limit: 20,
    }
}
#[test]
fn reservation_batch_is_all_or_none() {
    let a = actor(1);
    let b = actor(2);
    let mut c = Coordinator::default();
    let authority = auth(&[a, b]);
    let old = c.assign(spec(a), &authority, 0).unwrap();
    assert!(matches!(
        c.assign_batch(vec![spec(b), spec(a)], &authority, 0),
        Err(AssignError::Conflict(_))
    ));
    assert_eq!(c.active_ids(), vec![old]);
    assert_eq!(c.holder(&Resource::Actor(b)), None);
}
#[test]
fn claims_do_not_steal_another_actor() {
    let a = actor(1);
    let b = actor(2);
    let mut c = Coordinator::default();
    let mut s = spec(a);
    s.claims.push(Resource::Actor(b));
    assert_eq!(
        c.assign(s, &auth(&[a, b]), 0),
        Err(AssignError::InvalidClaim)
    );
}
#[test]
fn old_task_cannot_reclaim_or_release_new_holder() {
    let a = actor(1);
    let authority = auth(&[a]);
    let mut c = Coordinator::default();
    let old = c.assign(spec(a), &authority, 0).unwrap();
    c.cancel(old);
    let current = c.assign(spec(a), &authority, 1).unwrap();
    c.observe(old, Evidence::Satisfied, 2);
    c.cancel(old);
    assert_eq!(c.holder(&Resource::Actor(a)), Some(current));
    assert!(!c.permits(old, a, Domain::Forces, &authority, 2));
}
#[test]
fn unknown_and_oscillation_do_not_extend_a_task_forever() {
    let a = actor(1);
    let mut c = Coordinator::default();
    let id = c.assign(spec(a), &auth(&[a]), 0).unwrap();
    c.observe(id, Evidence::Remaining(10), 1);
    c.observe(id, Evidence::Remaining(12), 10);
    c.observe(id, Evidence::Remaining(10), 19);
    c.observe(id, Evidence::Unknown, 21);
    assert_eq!(c.task(id).unwrap().state, TaskState::Unconfirmed);
    assert_eq!(c.holder(&Resource::Actor(a)), None);
}
#[test]
fn grant_loss_releases_and_unknown_scope_never_expands_authority() {
    let a = actor(1);
    let mut c = Coordinator::default();
    let mut authority = auth(&[a]);
    let id = c.assign(spec(a), &authority, 0).unwrap();
    authority.allowed.clear();
    c.reconcile_authority(&authority, 1);
    assert_eq!(c.task(id).unwrap().state, TaskState::Cancelled);
    let d = Delegation {
        forces: true,
        ..Delegation::default()
    };
    assert!(d.allows_entity(Domain::Forces, Some(false)));
    assert!(!d.allows_entity(Domain::Forces, None));
    assert!(!d.allows_entity(Domain::Forces, Some(true)));
    assert!(!d.allows_entity(Domain::Production, Some(false)));
}
#[derive(Default)]
struct Sink(Vec<i32>);
impl CommandSink<i32> for Sink {
    fn submit(&mut self, _: ActorId, a: &i32) -> bool {
        self.0.push(*a);
        true
    }
}
#[test]
fn gateway_rejects_expired_task_and_deduplicates_attempt() {
    let a = actor(1);
    let authority = auth(&[a]);
    let mut c = Coordinator::default();
    let id = c.assign(spec(a), &authority, 0).unwrap();
    let mut g = Gateway::new(15);
    let mut sink = Sink::default();
    let p = Proposal {
        task: id,
        actor: a,
        domain: Domain::Forces,
        action: 7,
    };
    assert_eq!(
        g.submit(&c, &authority, 1, p.clone(), &mut sink),
        Submit::Submitted
    );
    assert_eq!(
        g.submit(&c, &authority, 1, p.clone(), &mut sink),
        Submit::Duplicate
    );
    assert_eq!(g.submit(&c, &authority, 100, p, &mut sink), Submit::Denied);
    assert_eq!(sink.0, vec![7]);
    assert!(!c.task(id).unwrap().state.terminal());
}
