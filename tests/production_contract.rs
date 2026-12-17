use skylyn::{core::*, ra2::*};
use std::collections::{BTreeMap, BTreeSet};

fn id(native: i64) -> ActorId { ActorId { session: 1, native, incarnation: 1 } }
fn factory(line: LineId) -> FactoryFacts {
    FactoryFacts { line, buildable: BTreeSet::from([77]), idle: Fact::Known(true), ready: Fact::Known(true) }
}
fn unit() -> UnitFacts {
    UnitFacts { position: Fact::Known(CellKey(0)), xy: Some((0,0)),
        movement: Fact::Known(BTreeSet::from([Mode::Native])) }
}
fn world() -> World {
    let mut w = World { tick: 1, authority: Authority { epoch: 1, ..Authority::default() }, ..World::default() };
    for (n,line) in [(1,10),(2,10),(3,20)] {
        w.production.factories.insert(id(n), factory(line));
        w.authority.allowed.insert((id(n), Domain::Production));
    }
    w.production.finance=Some(skylyn::ra2::l0::finance::FinanceFrame {
        observed_at:w.tick,wallet:Fact::Known(100000),native_committed:Fact::Known(0),
        prices:BTreeMap::from([(77,900)]),accounted:BTreeSet::new()
    });
    w
}
fn step(c:&mut Controller,w:&mut World,s:&mut Sink,max:usize) {
    if let Some(f)=w.production.finance.as_mut(){f.observed_at=w.tick;}
    c.update(w,s,max);
}
fn order(n: u64, quantity: u32, factory: FactoryChoice) -> ProductionDecision {
    ProductionDecision { id: DecisionId(n), product: 77, quantity, priority:0, max_unit_cost:None, reserve_credits:0, factory,
        allow_resume: true, deadline: 5000, no_progress_limit: 180 }
}
#[derive(Default)]
struct Sink { calls: Vec<(ActorId, Action)>, reject: bool }
impl CommandSink<Action> for Sink {
    fn submit(&mut self, actor: ActorId, a: &Action) -> bool {
        self.calls.push((actor,a.clone())); !self.reject
    }
}
fn receipt(c: &Controller, w: &mut World, d: DecisionId, effect: ReceiptEffect) {
    let o = c.production(d).unwrap();
    let p = o.pending.as_ref().unwrap();
    w.production.receipts.insert(p.ticket, ProductionReceipt {
        ticket:p.ticket, factory:p.factory, product:o.decision.product,
        tick:w.tick, effect
    });
}
fn reach(n:i64) -> Goal { Goal::Reach { cell:CellKey(n), xy:(n as i32,0) } }

#[test]
fn v01_six_deliveries_then_factory_loss_preserves_partial_and_builds_team() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let d=order(1,10,FactoryChoice::Fixed(id(1)));
    let key=c.accept_production(d.clone(),&w).unwrap();
    assert_eq!(c.accept_production(d,&w),Ok(key));
    step(&mut c,&mut w,&mut s,8);
    for n in 0..6 {
        w.tick+=15;
        let actor=id(100+n);
        receipt(&c,&mut w,key,ReceiptEffect::Delivered(actor));
        w.actors.insert(actor,unit());
        w.authority.allowed.insert((actor,Domain::Forces));
        w.production.handoff_ready.insert(actor);
        if n==5 {
            w.production.factories.remove(&id(1));
            w.authority.allowed.remove(&(id(1),Domain::Production));
        }
        step(&mut c,&mut w,&mut s,8);
    }
    let o=c.production(key).unwrap();
    assert_eq!(o.delivered.len(),6); assert_eq!(o.remaining(),4);
    assert!(matches!(o.state,ProductionState::Paused(_)));
    assert!(o.pending.is_none());
    assert_eq!(s.calls.len(),6);
    assert_eq!(c.resume_production(key,&w),Err(OrderError::CannotResume));
    let members=BTreeSet::from([id(100),id(101)]);
    let team=c.assemble_produced_team(key,members.clone(),&w).unwrap();
    assert!(c.assemble_produced_team(key,members,&w).is_err());
    let goals=BTreeMap::from([(id(100),reach(9)),(id(101),reach(10))]);
    let tasks=c.assign_team(team,goals,1000,100,&w).unwrap();
    assert_eq!(tasks.len(),2);
    assert_eq!(c.plan(Intent {goal:reach(20),candidates:vec![id(100)],deadline:1000,no_progress_limit:100},&w),
        Err(PlanError::NoCandidate));
    w.tick+=1; step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),8);
    w.authority.allowed.remove(&(id(100),Domain::Forces));
    w.actors.remove(&id(100)); w.tick+=1;
    step(&mut c,&mut w,&mut s,8);
    assert!(!c.team(team).unwrap().members.contains(&id(100)));
    assert_eq!(c.production(key).unwrap().delivered.len(),6);
    // A new incarnation of the factory is not the originally fixed entity.
    let replacement=ActorId { incarnation:2,..id(1) };
    w.production.factories.insert(replacement,factory(10));
    w.authority.allowed.insert((replacement,Domain::Production));
    assert_eq!(c.resume_production(key,&w),Err(OrderError::CannotResume));
    // The fixture now restores the original identity (temporary unavailability).
    w.production.factories.insert(id(1),factory(10));
    w.authority.allowed.insert((id(1),Domain::Production));
    c.resume_production(key,&w).unwrap();
    w.tick+=15; step(&mut c,&mut w,&mut s,8);
    assert!(matches!(s.calls.last(),Some((a,Action::Produce{..})) if *a==id(1)));
    assert_eq!(c.production(key).unwrap().remaining(),4);
}

#[test]
fn same_decision_is_idempotent_but_independent_orders_share_line_exclusively() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let a=order(1,1,FactoryChoice::Fixed(id(1)));
    let b=order(2,1,FactoryChoice::Fixed(id(2)));
    c.accept_production(a.clone(),&w).unwrap();
    c.accept_production(a.clone(),&w).unwrap();
    let mut changed=a; changed.quantity=2;
    assert_eq!(c.accept_production(changed,&w),Err(OrderError::IdentityConflict));
    c.accept_production(b,&w).unwrap();
    step(&mut c,&mut w,&mut s,8); step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1);
    assert_eq!(c.production(DecisionId(2)).unwrap().state,ProductionState::Queued);
    w.tick+=15;
    receipt(&c,&mut w,DecisionId(1),ReceiptEffect::Delivered(id(99)));
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(DecisionId(1)).unwrap().state,ProductionState::Completed);
    assert_eq!(s.calls.len(),2);
}

#[test]
fn cancellation_does_not_clear_ambiguous_inflight_line_or_credit_ai_from_submission() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink {reject:true,..Sink::default()};
    c.accept_production(order(1,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(DecisionId(1)).unwrap().remaining(),1);
    assert!(!c.production(DecisionId(1)).unwrap().pending.as_ref().unwrap().immediate_accepted);
    c.cancel_production(DecisionId(1));
    c.accept_production(order(2,1,FactoryChoice::Fixed(id(2))),&w).unwrap();
    w.tick+=15; step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1); // same native line is quarantined
    w.tick+=15; receipt(&c,&mut w,DecisionId(1),ReceiptEffect::NoEffect);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(DecisionId(1)).unwrap().state,ProductionState::Cancelled);
    assert_eq!(s.calls.len(),2);
}

#[test]
fn delegated_selection_cannot_expand_beyond_the_given_population() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    w.production.factories.remove(&id(1));
    let d=order(1,2,FactoryChoice::Delegated(BTreeSet::from([id(1),id(2)])));
    c.accept_production(d,&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls[0].0,id(2));
    w.authority.epoch+=1; w.tick+=15;
    step(&mut c,&mut w,&mut s,8);
    assert!(matches!(c.production(DecisionId(1)).unwrap().state,ProductionState::Paused(_)));
    assert_eq!(s.calls.len(),1);
    assert_eq!(c.resume_production(DecisionId(1),&w),Err(OrderError::CannotResume));
}

#[test]
fn uncorrelated_receipt_and_duplicate_product_identity_do_not_advance_order() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let key=c.accept_production(order(1,2,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    w.tick+=15;
    receipt(&c,&mut w,key,ReceiptEffect::Delivered(id(100)));
    let ticket=c.production(key).unwrap().pending.as_ref().unwrap().ticket;
    w.production.receipts.get_mut(&ticket).unwrap().factory=id(2);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().remaining(),2);
    w.tick+=15; receipt(&c,&mut w,key,ReceiptEffect::Delivered(id(100)));
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().remaining(),1);
    w.tick+=15; receipt(&c,&mut w,key,ReceiptEffect::Delivered(id(100)));
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().remaining(),1);
    assert!(c.production(key).unwrap().pending.is_some());
}

#[test]
fn produced_actor_requires_positive_native_handoff_before_team_or_movement() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let key=c.accept_production(order(1,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8); w.tick+=15;
    receipt(&c,&mut w,key,ReceiptEffect::Delivered(id(99)));
    w.actors.insert(id(99),unit()); w.authority.allowed.insert((id(99),Domain::Forces));
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().state,ProductionState::Completed);
    assert!(matches!(c.assemble_produced_team(key,BTreeSet::from([id(99)]),&w),Err(TeamError::Unavailable(_))));
    let intent=Intent{goal:reach(9),candidates:vec![id(99)],deadline:500,no_progress_limit:100};
    assert_eq!(c.plan(intent.clone(),&w),Err(PlanError::NoCandidate));
    w.production.handoff_ready.insert(id(99));
    assert!(c.plan(intent,&w).is_ok());
}

#[test]
fn timeout_never_repeats_unknown_non_idempotent_production() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let key=c.accept_production(order(1,3,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    w.tick=200; step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1);
    assert!(matches!(c.production(key).unwrap().state,ProductionState::Paused(_)));
    assert_eq!(c.resume_production(key,&w),Err(OrderError::CannotResume));
}

#[test]
fn l1_priority_orders_new_reservations_without_stealing_running_work() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let low=order(1,1,FactoryChoice::Fixed(id(1)));
    let mut high=order(2,1,FactoryChoice::Fixed(id(2))); high.priority=10;
    c.accept_production(low,&w).unwrap(); c.accept_production(high,&w).unwrap();
    step(&mut c,&mut w,&mut s,1);
    assert_eq!(s.calls[0].0,id(2));
    let mut highest=order(3,1,FactoryChoice::Fixed(id(1))); highest.priority=20;
    c.accept_production(highest,&w).unwrap(); w.tick+=15;
    step(&mut c,&mut w,&mut s,1);
    assert_eq!(s.calls.len(),1);
    assert!(c.production(DecisionId(2)).unwrap().pending.is_some());
}

#[test]
fn independent_lines_cannot_commit_the_same_wallet_twice() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    w.production.finance.as_mut().unwrap().wallet=Fact::Known(1500);
    let first=c.accept_production(order(1,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    let second=c.accept_production(order(2,1,FactoryChoice::Fixed(id(3))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1);
    assert_eq!(c.production(second).unwrap().waiting,Some(ProductionWait::InsufficientFunds));
    assert_eq!(c.production_budget(&w).unwrap().free,600);
    c.cancel_production(first);
    w.tick+=15; step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1); // cancellation does not refund an uncertain attempt
    w.tick+=15; receipt(&c,&mut w,first,ReceiptEffect::NoEffect);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),2);
    assert_eq!(s.calls[1].0,id(3));
}

#[test]
fn accounted_native_commitment_is_not_reserved_twice() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let first=c.accept_production(order(1,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    let ticket=c.production(first).unwrap().pending.as_ref().unwrap().ticket;
    let f=w.production.finance.as_mut().unwrap();
    f.wallet=Fact::Known(1800); f.native_committed=Fact::Known(900);
    f.accounted.insert(ticket);
    w.tick+=15;
    c.accept_production(order(2,1,FactoryChoice::Fixed(id(3))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),2);
    assert_eq!(c.production_budget(&w).unwrap().free,0);
}

#[test]
fn stale_quote_price_ceiling_and_l1_reserve_are_enforced_at_dispatch() {
    let mut w=world(); let mut c=Controller::default(); let mut s=Sink::default();
    let mut d=order(1,1,FactoryChoice::Fixed(id(1)));
    d.max_unit_cost=Some(900); d.reserve_credits=600;
    let key=c.accept_production(d,&w).unwrap();
    w.tick+=1; c.update(&w,&mut s,8); // finance still observed at tick 1
    assert_eq!(c.production(key).unwrap().waiting,Some(ProductionWait::FinanceUnknown));
    w.tick+=15;
    w.production.finance.as_mut().unwrap().prices.insert(77,901);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().waiting,Some(ProductionWait::PriceExceeded));
    w.tick+=15;
    let f=w.production.finance.as_mut().unwrap();
    f.prices.insert(77,900); f.wallet=Fact::Known(1499);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().waiting,Some(ProductionWait::InsufficientFunds));
    assert!(s.calls.is_empty());
    w.tick+=15; w.production.finance.as_mut().unwrap().wallet=Fact::Known(1500);
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(s.calls.len(),1);
}

#[test]
fn paid_structure_is_not_delivery_until_placement_receipt(){
    use skylyn::ra2::{placement_job::*,l0::placement::SiteCandidate};
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let key=c.accept_production(order(91,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    w.tick+=30;
    receipt(&c,&mut w,key,ReceiptEffect::ReadyStructure(id(90)));
    let ticket=c.production(key).unwrap().pending.as_ref().unwrap().ticket;
    let paid=PaidProduct{ticket,factory:id(1),entity:id(90),product:77};
    w.production.placement=Some(PlacementFrame{observed_at:w.tick,
        ready:BTreeMap::from([(ticket,paid)]),
        sites:BTreeMap::from([(ticket,vec![SiteCandidate{cell:CellKey(5),xy:(5,5),ring:1,
            openness:10,native_legal:Fact::Known(true),exit_preserved:Fact::Known(true),
            too_close:false,covers_reserved:false,ore_coverage:0,separation:0}])]),
        receipts:BTreeMap::new(),removals:BTreeMap::new(),blocked:BTreeMap::new()});
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().remaining(),1);
    let Some((_,Action::Place{attempt}))=s.calls.last() else{panic!("expected placement");};
    let attempt=*attempt;
    w.tick+=30;
    let frame=w.production.placement.as_mut().unwrap();frame.observed_at=w.tick;
    frame.receipts.insert(ticket,PlacementReceipt{attempt,observed_at:w.tick,effect:PlacementEffect::Placed(id(90))});
    step(&mut c,&mut w,&mut s,8);
    assert_eq!(c.production(key).unwrap().state,ProductionState::Completed);
}

#[test]
fn paused_paid_structure_resumes_original_line_without_repurchase(){
    use skylyn::ra2::placement_job::*;
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let key=c.accept_production(order(92,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    w.tick+=30;
    receipt(&c,&mut w,key,ReceiptEffect::ReadyStructure(id(92)));
    let ticket=c.production(key).unwrap().pending.as_ref().unwrap().ticket;
    let paid=PaidProduct{ticket,factory:id(1),entity:id(92),product:77};
    w.authority.epoch+=1;
    step(&mut c,&mut w,&mut s,8);
    assert!(matches!(c.production(key).unwrap().state,ProductionState::Paused(_)));
    assert_eq!(c.resume_production(key,&w),Err(OrderError::CannotResume));
    w.production.placement=Some(PlacementFrame{observed_at:w.tick,
        ready:BTreeMap::from([(ticket,paid)]),..Default::default()});
    assert_eq!(c.resume_production(key,&w),Ok(()));
    step(&mut c,&mut w,&mut s,8);
    let o=c.production(key).unwrap();
    assert_eq!(o.factory,Some(id(1)));
    assert_eq!(o.pending.as_ref().unwrap().ticket,ticket);
    assert_eq!(s.calls.len(),1);
}

#[test]
fn paid_product_releases_only_on_terminal_removal(){
    use skylyn::ra2::placement_job::*;
    let mut w=world();let mut c=Controller::default();let mut s=Sink::default();
    let key=c.accept_production(order(93,1,FactoryChoice::Fixed(id(1))),&w).unwrap();
    step(&mut c,&mut w,&mut s,8);
    w.tick+=30;
    receipt(&c,&mut w,key,ReceiptEffect::ReadyStructure(id(93)));
    let ticket=c.production(key).unwrap().pending.as_ref().unwrap().ticket;
    let paid=PaidProduct{ticket,factory:id(1),entity:id(93),product:77};
    step(&mut c,&mut w,&mut s,8);
    w.tick+=30;
    w.production.placement=Some(PlacementFrame{observed_at:w.tick,
        removals:BTreeMap::from([(ticket,RemovalReceipt{paid,observed_at:w.tick,settled_attempt:None})]),
        ..Default::default()});
    step(&mut c,&mut w,&mut s,8);
    let o=c.production(key).unwrap();
    assert!(o.pending.is_none()&&o.site.is_none());
    assert_eq!(o.remaining(),1);
    assert!(matches!(o.state,ProductionState::Paused(_)));
    assert_eq!(s.calls.len(),1);
}
