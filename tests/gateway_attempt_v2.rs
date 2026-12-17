use skylyn::core::*;

#[test]
fn uncertain_irreversible_command_survives_timeout_and_pruning() {
    let actor = ActorId {
        session: 1,
        native: 20,
        incarnation: 1,
    };
    let auth = Authority {
        epoch: 1,
        allowed: [(actor, Domain::Production)].into(),
    };
    let mut l2 = Coordinator::default();
    let id = l2
        .assign(
            TaskSpec {
                actor,
                domain: Domain::Production,
                goal: 77,
                claims: vec![],
                deadline: 10_000,
                no_progress_limit: 10_000,
            },
            &auth,
            1,
        )
        .unwrap();
    let p = Proposal {
        task: id,
        revision: 1,
        actor,
        domain: Domain::Production,
        action: 77,
    };
    let mut gateway = Gateway::new(1);
    let mut sink = Sink(0);
    let scope = CommandScope::Vehicle;
    assert_eq!(
        gateway.submit_guarded(scope, &l2, &auth, 1, p.clone(), &mut sink),
        Submit::Submitted
    );
    let receipt = NativeReceipt {
        tick: 2,
        subject: 0,
        code: 9,
        other: 0,
        cell: 0,
        type_id: 77,
        result: Err(5),
    };
    let matches = |_: ActorId, action: &i32, r: NativeReceipt| *action == r.type_id && r.code == 9;
    assert!(!gateway.receipt(NativeReceipt { tick: 0, ..receipt }, matches));
    assert!(!gateway.receipt(
        NativeReceipt {
            type_id: 78,
            ..receipt
        },
        matches
    ));
    assert!(gateway.receipt(receipt, matches));
    assert_eq!(
        gateway.last(actor).unwrap().state,
        AttemptState::NativeRefusedHint(5)
    );
    gateway.time_out(scope);
    gateway.prune(5000);
    gateway.retain_unresolved();
    assert_eq!(
        gateway.last(actor).unwrap().state,
        AttemptState::TimedOutUnknown
    );
    assert_eq!(
        gateway.submit_guarded(scope, &l2, &auth, 5001, p, &mut sink),
        Submit::Deferred
    );
    assert_eq!(sink.0, 1);
    assert!(!gateway.effect(scope, id, &78, 5002));
    assert!(gateway.effect(scope, id, &77, 5002));
    assert!(!gateway.pending(scope));
    assert_eq!(
        gateway.last(actor).unwrap().state,
        AttemptState::EffectObserved
    );
}

struct Sink(u8);
impl CommandSink<i32> for Sink {
    fn submit(&mut self, _: ActorId, _: &i32) -> bool {
        self.0 += 1;
        true
    }
}
