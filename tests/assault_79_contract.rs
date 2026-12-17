use skylyn::{core::*, ra2::*};
use skylyn::ra2::l0::{assault_policy as assault, advance_policy as advance,
    safety_policy as safety, orders_policy as orders, site_risk::Envelope};
use std::collections::{BTreeMap, BTreeSet};

fn id(n: i64) -> ActorId { ActorId { session: 1, native: n, incarnation: 1 } }
fn yes() -> Fact<bool> { Fact::Known(true) }
fn no() -> Fact<bool> { Fact::Known(false) }
fn fire() -> assault::DirectFire {
    assault::DirectFire { output90_milli: 180_000, volley_milli: 20_000, range_cells: 6, splash: false }
}
fn fixture(n: usize) -> (World, assault::AssaultProjection) {
    let mut w = World { tick: 10, ..World::default() };
    w.authority.epoch = 1;
    let mut frame = CombatFrame { observed_at: 10, targets: BTreeMap::from([
        (id(90), TargetPresence::Hostile { xy: (20, 10), health: Fact::Known(100) })
    ]), actors: BTreeMap::new() };
    let mut members = Vec::new();
    for i in 0..n {
        let actor = id(i as i64 + 1);
        w.authority.allowed.insert((actor, Domain::Forces));
        w.actors.insert(actor, UnitFacts { position: Fact::Known(CellKey(i as i64)),
            xy: Some((15, 10 + (i % 3) as i32)), movement: Fact::Known(BTreeSet::from([Mode::Native])) });
        frame.actors.insert(actor, CombatActor {
            contacts: BTreeMap::from([(id(90), FireContact { compatible: yes(), in_range: yes() })]),
            ..Default::default()
        });
        members.push(assault::Member { actor, eligible: yes(), hp: 500, replacement_cost: 800,
            speed_percent: 6, route_reachable: yes(), fire: Fact::Known(fire()),
            control_immune: no(), controller_secondary_safe: yes() });
    }
    w.combat = Some(frame);
    let sources = vec![assault::ThreatSource { actor: id(90), replies: members.iter()
        .map(|m| (m.actor, assault::Reply::Outside)).collect() }];
    let p = assault::AssaultProjection { observed_at: 10, target: id(90), target_eligible: yes(),
        target_cost: 800, threat_projection_complete: yes(), single_controller_rof: Fact::Unknown,
        members, sources };
    (w, p)
}

#[test]
fn normal_forecast_matches_legacy_arithmetic_and_never_assigns() {
    let (w, p) = fixture(3);
    let c = Controller::default();
    let f = c.assault_advice(&w, &p, assault::AssaultMode::Normal).unwrap();
    assert_eq!(f.hp, 1500);
    assert_eq!(f.approach, 20);
    // 3 * 2000 * 65% = 3900 milli HP/frame; ceil(100000 / 3900) + 50.
    assert_eq!(f.frames, 76);
    assert_eq!(f.loss_hp, 0);
    assert!(f.allowed);
    assert!(c.l2.open_ids().is_empty());
}
#[test]
fn distinct_local_cohort_and_stale_projection_fail_closed() {
    let (mut w, mut p) = fixture(3);
    w.actors.get_mut(&id(3)).unwrap().xy = Some((100, 100));
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::NotCohesive));
    p.observed_at -= 1;
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::Stale));
}
#[test]
fn duplicate_identity_never_counts_as_reinforcement() {
    let (w, mut p) = fixture(3);
    p.members[2] = p.members[0].clone();
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::InvalidProjection));
}
#[test]
fn unknown_rule_output_and_missing_threat_pair_are_not_zero_damage() {
    let (w, mut p) = fixture(3);
    p.members[0].fire = Fact::Unknown;
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::MissingEvidence));
    p.members[0].fire = Fact::Known(fire());
    p.sources[0].replies.insert(id(1), assault::Reply::Unresolved);
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::MissingEvidence));
    p.sources.clear();
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::MissingEvidence));
}
#[test]
fn native_authority_and_existing_task_ownership_are_rechecked() {
    let (mut w, p) = fixture(3);
    let mut c = Controller::default();
    let task = c.plan(Intent { goal: Goal::Attack { target: id(90), risk: Risk::Cautious },
        candidates: vec![id(1)], deadline: 500, no_progress_limit: 100 }, &w).unwrap();
    assert_eq!(c.assault_advice(&w, &p, assault::AssaultMode::Normal),
        Err(assault::ForecastError::Ineligible));
    assert!(c.l2.task(task).unwrap().state.active());
    w.authority.allowed.remove(&(id(2), Domain::Forces));
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::Ineligible));
}
#[test]
fn local_admission_needs_three_to_start_two_to_continue() {
    let (w, p) = fixture(2);
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::Ineligible));
    assert!(assault::forecast(&w, &p, assault::AssaultMode::Normal, true).unwrap().allowed);
    assert_eq!(assault::cohort_prefixes(13, assault::AssaultMode::Normal), vec![3, 6, 12, 13]);
    assert_eq!(assault::cohort_prefixes(13, assault::AssaultMode::DecisiveBattery), vec![8, 13]);
}
#[test]
fn target_must_remain_current_and_ground_route_must_be_proven() {
    let (mut w, mut p) = fixture(3);
    w.combat.as_mut().unwrap().actors.get_mut(&id(1)).unwrap()
        .contacts.get_mut(&id(90)).unwrap().in_range = no();
    p.members[0].route_reachable = Fact::Unknown;
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::MissingEvidence));
    w.combat.as_mut().unwrap().targets.remove(&id(90));
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::MissingEvidence));
}
#[test]
fn incoming_per_source_worst_pair_and_lethal_opening() {
    let (w, mut p) = fixture(3);
    for reply in p.sources[0].replies.values_mut() {
        *reply = assault::Reply::Direct { fire: fire(), opening_can_hit: true };
    }
    let f = assault::forecast(&w, &p, assault::AssaultMode::Normal, false).unwrap();
    assert_eq!(f.loss_hp, 172); // not 3 copies of the same enemy gun
    p.sources[0].replies.insert(id(1), assault::Reply::Direct {
        fire: assault::DirectFire { volley_milli: 500_000, ..fire() }, opening_can_hit: true });
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::Normal, false),
        Err(assault::ForecastError::LethalOpening));
}
#[test]
fn controller_mode_requires_rof_and_reserves_susceptible_gun() {
    let (w, mut p) = fixture(8);
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::DecisiveController, false),
        Err(assault::ForecastError::MissingEvidence));
    for reply in p.sources[0].replies.values_mut() { *reply = assault::Reply::SelectedController; }
    p.single_controller_rof = Fact::Known(60);
    // 7*2000*65%=9100; 50+11=61, so the next native control cycle is too close.
    assert_eq!(assault::forecast(&w, &p, assault::AssaultMode::DecisiveController, false),
        Err(assault::ForecastError::ControlRisk));
    p.single_controller_rof = Fact::Known(100);
    let f = assault::forecast(&w, &p, assault::AssaultMode::DecisiveController, false).unwrap();
    assert_eq!(f.frames,61);
    assert_eq!(f.loss_hp,750);
    assert!(f.allowed);
}
#[test]
fn retry_reference_does_not_shrink_and_stale_damage_cannot_bypass() {
    let first = advance::ChargeRetry::failed(None, id(90), 100, 3000, 400).unwrap();
    let second = advance::ChargeRetry::failed(Some(first), id(90), 200, 2000, 500).unwrap();
    assert_eq!((second.reference_hp, second.reference_target_hp), (3000,400));
    assert!(!second.permits(id(90), 201, 4000, &Fact::Stale(200)));
    assert!(second.permits(id(90), 201, 4500, &Fact::Unknown));
    assert!(second.permits(id(90), 201, 2000, &Fact::Known(300)));
    assert!(second.permits(id(90), second.until, 2000, &Fact::Unknown));
}
#[test]
fn detached_owned_is_not_removed_and_fog_not_loss() {
    let original = BTreeMap::from([
        (id(1), advance::OriginalMember { start_hp: 100, cost: 800 }),
        (id(2), advance::OriginalMember { start_hp: 100, cost: 800 }),
        (id(3), advance::OriginalMember { start_hp: 100, cost: 800 }),
    ]);
    let f = advance::cohort_feedback(&original, &BTreeMap::from([
        (id(1), advance::MemberObservation::Owned { health: 70 }),
        (id(2), advance::MemberObservation::NoLongerOwned),
    ]));
    assert_eq!((f.owned_hp,f.removed_members,f.unknown_members,f.damage_value,f.removed_value),
        (70,1,1,240,800));
}
#[test]
fn observed_blackout_and_front_progress_have_real_evidence() {
    use advance::BlackoutPhase::*;
    assert_eq!(advance::blackout_transition(Staging,true,&Fact::Unknown,0,100),Staging);
    assert_eq!(advance::blackout_transition(Staging,true,&no(),0,100),Committed);
    assert_eq!(advance::blackout_transition(Committed,true,&Fact::Unknown,1,100),Withdrawal);
    assert_eq!(advance::blackout_transition(Committed,true,&no(),100,100),Withdrawal);
    let mut f = advance::FrontProgress::new(id(90),10,20,100);
    assert!(f.observe(id(90),20,21,&Fact::Known(90)));
    assert!(f.observe(id(90),500,21,&Fact::Known(110)));
    assert!(f.observe(id(90),800,21,&Fact::Known(90)));
    assert!(f.stalled(920));
    assert!(!f.observe(id(90),921,10,&Fact::Stale(20)));
}
#[test]
fn safety_checks_entire_route_and_requires_native_witness() {
    use safety::Review::*;
    let hard = [Envelope { at: (5,5), reach: 1 }];
    assert_eq!(safety::review_capture_route(10,10,(0,0),(10,0),&[(5,5),(10,0)],
        &yes(),&yes(),&no(),&hard,&[]), Threat);
    assert_eq!(safety::review_capture_route(10,10,(0,0),(10,0),&[(10,0)],
        &yes(),&yes(),&no(),&hard,&[]), ClearOfKnownThreats);
    assert_eq!(safety::review_capture_route(10,10,(0,0),(10,0),&[],
        &yes(),&yes(),&no(),&hard,&[]), Unknown);
    assert_eq!(safety::review_capture_route(10,10,(0,0),(0,0),&[],
        &Fact::Unknown,&yes(),&no(),&hard,&[]), Unknown);
}
#[test]
fn safety_memory_needs_whole_footprint_and_sensor() {
    assert!(!safety::footprint_surveyed((10,10),(2,2),true, |_| yes(),
        |p| if p==(11,11) {Fact::Unknown} else {yes()}));
    assert!(safety::footprint_surveyed((10,10),(2,2),false, |_| yes(), |_| Fact::Unknown));
    assert!(safety::retain_fixed_contact(&no(),&no(),false));
    assert!(!safety::retain_fixed_contact(&no(),&no(),true));
    assert!(safety::retain_fixed_contact(&no(),&Fact::Unknown,true));
}
#[test]
fn side_step_cannot_cross_inner_or_new_envelope() {
    let guns = [Envelope {at:(10,10),reach:5}, Envelope {at:(20,10),reach:2}];
    assert!(safety::lateral_leg(&guns,(14,10),(14,12)));
    assert!(!safety::lateral_leg(&guns,(14,10),(6,10)));
    assert!(!safety::lateral_leg(&guns,(14,10),(20,10)));
    assert!(safety::escape_reduces(&guns,(14,10),(16,10)));
    assert!(!safety::escape_reduces(&guns,(14,10),(20,10)));
}
#[test]
fn actual_local_stock_and_prize_demand_only() {
    assert_eq!(orders::defence_mobile_reserve(12,10,2,true),5);
    assert_eq!(orders::regional_seat_demand(2,8,true,true,10,5),5);
    assert!(!orders::joint_prize_matches(Some(id(90)),id(90),&yes(),&yes(),&Fact::Unknown));
    assert!(orders::spy_claim_matches(None,Some(id(90)),Some(id(90)),id(90),&Fact::Unknown));
    assert!(!orders::spy_claim_matches(None,Some(id(90)),None,id(90),&yes()));
    assert_eq!(orders::pose_to_take(&no(),36,&yes()),Some(true));
    assert_eq!(orders::pose_to_take(&yes(),100,&yes()),None);
    assert_eq!(orders::pose_to_take(&yes(),101,&yes()),Some(false));
}
#[test]
fn cross_region_funding_term_is_finite_and_current() {
    use skylyn::ra2::composition::{CrossFunding, CrossFundingFacts, FundingAdvice::*};
    let mut f = CrossFundingFacts { observed_at: 0, target: id(90), target_visible: yes(),
        cross_region_witness: yes(), peaceful_income: yes(), legal_shipyard_quote: yes(),
        building_line_free: yes(), no_naval_factory: yes(), ground_fighters: 18, idle_ground: 12 };
    let mut s = CrossFunding::default();
    for t in [0,120,240] {
        f.observed_at=t; assert_eq!(s.advise(t,&f),Confirming);
    }
    f.observed_at=360; assert_eq!(s.advise(360,&f),YieldNewGround);
    assert_eq!(s.advise(360,&f),YieldNewGround);
    for t in (480..2160).step_by(120) {
        f.observed_at=t; assert_eq!(s.advise(t,&f),YieldNewGround);
    }
    f.observed_at=2160; assert_eq!(s.advise(2160,&f),Rest);
    f.observed_at=2161; f.peaceful_income=Fact::Unknown;
    assert_eq!(s.advise(2161,&f),Normal);
    f.observed_at=2162; f.peaceful_income=yes();
    assert_eq!(s.advise(2162,&f),Rest);
}

#[test]
fn never_accepts_incomplete_or_unmodeled_threat_projection() {
    let (mut w, mut p) = fixture(3);
    p.threat_projection_complete = no();
    assert_eq!(assault::forecast(&w,&p,assault::AssaultMode::Normal,false),
        Err(assault::ForecastError::MissingEvidence));
    p.threat_projection_complete = yes();
    w.combat.as_mut().unwrap().targets.insert(id(91),TargetPresence::Hostile {
        xy:(19,12),health:Fact::Known(100) });
    assert_eq!(assault::forecast(&w,&p,assault::AssaultMode::Normal,false),
        Err(assault::ForecastError::MissingEvidence));
}
#[test]
fn mobile_circle_is_not_a_square_and_direct_conversion_requires_splash_fact() {
    use safety::Review::*;
    use skylyn::ra2::l0::combat as model;
    let mobile = [Envelope{at:(10,10),reach:3}];
    assert_eq!(safety::review_capture_route(10,10,(13,13),(14,14),&[(14,14)],
        &yes(),&yes(),&no(),&[],&mobile),ClearOfKnownThreats);
    assert_eq!(safety::review_capture_route(10,10,(13,13),(14,14),&[(14,14)],
        &yes(),&yes(),&no(),&mobile,&[]),Threat);
    let d = model::WeaponMatch::Direct(model::DirectFire{
        volley_milli:20000,output90_milli:180000,range_leptons:1536,minimum_range_leptons:0 });
    assert_eq!(assault::DirectFire::from_match(d,&no()),Some(fire()));
    assert!(assault::DirectFire::from_match(d,&Fact::Unknown).is_none());
    assert!(assault::DirectFire::from_match(model::WeaponMatch::Unmodeled(
        model::WeaponEffect::MindControl),&yes()).is_none());
}
