use skylyn::{
    core::*,
    ra2::{
        CellKey,
        l0::plan_policy::BuildPlanItem as Item,
        runtime::{
            Asset, AuxiliaryLines, HostSnapshot, Line, Order, Role, Runtime,
            reinforce::{Candidate, Product, Roster},
            service::{District, OreEvidence},
        },
    },
};

fn census(cash: i64) -> HostSnapshot {
    let assets: Vec<_> = [
        Role::Yard,
        Role::Building(Item::Power),
        Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),
        Role::Building(Item::Weapons),
        Role::Truck,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, role)| {
        let n = i as i64 + 1;
        Asset {
            id: ActorId {
                session: 1,
                native: n,
                incarnation: n as u64,
            },
            ty: n,
            role,
            cell: CellKey(n),
            ready: true,
            radar: false,
        }
    })
    .collect();
    let auth = Authority {
        epoch: 1,
        allowed: assets.iter().map(|a| (a.id, Domain::Production)).collect(),
    };
    HostSnapshot {
        stamp: snapshot::SnapshotStamp {
            tick: 1,
            revision: 1,
            host_generation: Fact::Unknown,
        },
        own_handles: assets.iter().map(|a| a.id.native).collect(),
        own_pages: 1,
        own_types: assets.iter().map(|a| (a.id, a.ty)).collect(),
        auxiliary: AuxiliaryLines::default(),
        native_land: None,
        defense: Default::default(),
        aux_production: Default::default(),
        autonomous: true,
        power: Some(100),
        now: 1,
        auth,
        assets,
        offers: vec![],
        cash,
        line: Line::Empty,
        site: None,
        front: None,
        district: Some(District {
            vehicle: Line::Empty,
            truck: None,
            fields: Default::default(),
            working: vec![],
            ore: None,
            bay_waiting: None,
            roster: Some(Roster {
                infantry: Line::Empty,
                mobile: vec![],
                matchup: None,
                held_tiers: None,
                native_products: vec![],
                reserve: Some(500),
                choices: vec![
                    Candidate {
                        kind: Product::Armor,
                        ty: 70,
                        cost: 900,
                        range: 1000,
                    },
                    Candidate {
                        kind: Product::Infantry,
                        ty: 71,
                        cost: 200,
                        range: 700,
                    },
                ],
            }),
        }),
    }
}

#[derive(Default)]
struct Orders(Vec<Order>);
impl CommandSink<Order> for Orders {
    fn submit(&mut self, _: ActorId, action: &Order) -> bool {
        self.0.push(*action);
        true
    }
}

#[test]
fn two_native_categories_can_train_before_either_delivers() {
    let mut f = census(2700);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f,15);
    let d = f.district.as_mut().unwrap();
    d.vehicle = Line::Busy(70);
    runtime.advance(&f, &mut orders);
    assert_eq!(
        orders.0,
        [
            Order::Train(70, Product::Armor),
            Order::Train(71, Product::Infantry)
        ]
    );
    assert_eq!(runtime.committed(), 1100);
}

#[test]
fn the_second_category_respects_existing_financial_commitment() {
    let mut f = census(1500);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f,15);
    f.district.as_mut().unwrap().vehicle = Line::Busy(70);
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor)]);
    assert_eq!(runtime.committed(), 900);
}

#[test]
fn autonomous_empty_plan_does_not_end_session() {
    let mut f = census(0);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    assert_eq!(runtime.advance(&f, &mut orders), skylyn::ra2::runtime::Report::Waiting);
    advance_tick(&mut f,15);
    f.cash = 2700;
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor)]);
}

#[test]
fn yard_commitment_precedes_independent_mobile_purchase() {
    let mut f = census(5000);
    f.offers.push(skylyn::ra2::runtime::Offer {
        item: Item::Radar, product: 80, cost: 2000, power: -50,
    });
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    assert_eq!(runtime.advance(&f, &mut orders), skylyn::ra2::runtime::Report::Submitted);
    assert_eq!(orders.0, [Order::Queue(80), Order::Train(70, Product::Armor)]);
    assert_eq!(runtime.committed(), 2900);
}

#[test]
fn paid_structure_releases_debt_without_claiming_delivery() {
    let mut f = census(5000);
    f.district = None;
    f.offers.push(skylyn::ra2::runtime::Offer {
        item: Item::Radar, product: 80, cost: 2000, power: -50,
    });
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert_eq!(runtime.committed(), 2000);
    advance_tick(&mut f,15);
    f.line = Line::Ready(80);
    f.site = None;
    assert_eq!(runtime.advance(&f, &mut orders), skylyn::ra2::runtime::Report::Waiting);
    assert_eq!(runtime.committed(), 0);
    assert!(runtime.placing().is_some());
    assert_eq!(orders.0, [Order::Queue(80)]);
}

#[derive(Default)]
struct RejectPlacement(Vec<Order>);
impl CommandSink<Order> for RejectPlacement {
    fn submit(&mut self, _: ActorId, action: &Order) -> bool {
        self.0.push(*action);
        !matches!(action, Order::Place(..))
    }
}

#[test]
fn refused_placement_keeps_paid_job() {
    let mut f = census(5000);
    f.district = None;
    f.offers.push(skylyn::ra2::runtime::Offer {
        item: Item::Radar, product: 80, cost: 2000, power: -50,
    });
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = RejectPlacement::default();
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f,15);
    f.line = Line::Ready(80);
    f.site = Some(CellKey(99));
    assert_eq!(runtime.advance(&f, &mut orders), skylyn::ra2::runtime::Report::Waiting);
    assert_eq!(runtime.committed(), 0);
    assert!(runtime.placing().is_some());
    assert_eq!(orders.0, [Order::Queue(80), Order::Place(80, CellKey(99))]);
}

#[test]
fn autonomous_plan_prefers_aircraft_step_before_radar() {
    let mut f = census(5000);
    f.district = None;
    f.offers.extend([
        skylyn::ra2::runtime::Offer { item: Item::Radar, product: 80, cost: 500, power: -50 },
        skylyn::ra2::runtime::Offer { item: Item::Aircraft, product: 81, cost: 1500, power: -50 },
    ]);
    let mut runtime = Runtime::new(1,1,1);
    let mut orders = Orders::default();
    runtime.advance(&f,&mut orders);
    assert_eq!(orders.0,[Order::Queue(81)]);
}

fn add_asset(f: &mut HostSnapshot, n: i64, role: Role) -> ActorId {
    let id = ActorId { session: 1, native: n, incarnation: n as u64 };
    f.assets.push(Asset { id, ty: n, role, cell: CellKey(n), ready: true, radar: false });
    f.own_handles.push(n);
    f.own_types.push((id, n));
    f.auth.allowed.insert((id, Domain::Production));
    id
}
fn remove_asset(f: &mut HostSnapshot, id: ActorId) {
    f.assets.retain(|a| a.id != id);
    f.own_handles.retain(|n| *n != id.native);
    f.own_types.retain(|(actor, _)| *actor != id);
    f.auth.allowed.remove(&(id, Domain::Production));
}
fn advance_tick(f: &mut HostSnapshot, elapsed: u64) {
    f.now += elapsed;
    f.stamp.tick = f.now;
    f.stamp.revision += 1;
}

#[test]
fn native_queue_count_is_not_boolean() {
    assert_eq!(Line::from_native(0, 0, 0), Line::Empty);
    assert_eq!(Line::from_native(50, 1, 0), Line::Busy(50));
    assert_eq!(Line::from_native(50, 1, 1), Line::Ready(50));
    assert_eq!(Line::from_native(50, 2, 1), Line::OpaqueDebt);
    assert_eq!(Line::from_native(0, 1, 1), Line::OpaqueDebt);
    assert_eq!(Product::Naval.native_take_index(), 4);
    assert_eq!(Product::Aircraft.native_take_index(), 5);
    assert_ne!(Product::Naval.scope(), Product::Aircraft.scope());
    assert_ne!(Product::Armor.scope(), Product::Naval.scope());
}

#[test]
fn autonomous_collects_paid_ship_and_plane_on_separate_scopes_without_purchase() {
    let mut f = census(0);
    add_asset(&mut f, 20, Role::Building(Item::Shipyard));
    add_asset(&mut f, 21, Role::Building(Item::Aircraft));
    f.auxiliary.naval = Line::Ready(90);
    f.auxiliary.aircraft = Line::Ready(91);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f, 15);
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f, 15);
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Collect(90, Product::Naval), Order::Collect(91, Product::Aircraft)]);
    assert_eq!(runtime.committed(), 0);
    // Observe native ship delivery outside the ground roster, then a new
    // independently prepared ship. No duplicate Collect while Ready persists.
    advance_tick(&mut f, 15);
    let arrived = ActorId { session: 1, native: 100, incarnation: 100 };
    f.own_types.push((arrived, 90));
    f.own_handles.push(100);
    f.auxiliary.naval = Line::Empty;
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f, 15);
    f.auxiliary.naval = Line::Ready(92);
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0.last(), Some(&Order::Collect(92, Product::Naval)));
}

#[test]
fn copilot_does_not_adopt_extra_paid_products() {
    let mut f = census(0);
    add_asset(&mut f, 20, Role::Building(Item::Shipyard));
    add_asset(&mut f, 21, Role::Building(Item::Aircraft));
    f.auxiliary.naval = Line::Ready(90);
    f.auxiliary.aircraft = Line::Ready(91);
    f.autonomous = false;
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert!(orders.0.is_empty());
}

#[test]
fn paid_building_reanchors_to_an_authorized_surviving_yard() {
    let mut f = census(5000);
    f.district = None;
    f.offers.push(skylyn::ra2::runtime::Offer { item: Item::Radar, product: 80, cost: 2000, power: -50 });
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    let old = f.assets[0].id;
    remove_asset(&mut f, old);
    let replacement = add_asset(&mut f, 22, Role::Yard);
    advance_tick(&mut f, 15);
    f.line = Line::Ready(80);
    f.site = None;
    runtime.advance(&f, &mut orders);
    assert_eq!(runtime.placing(), Some((replacement, 80)));
    assert_eq!(runtime.committed(), 0);
    advance_tick(&mut f, 15);
    f.site = Some(CellKey(99));
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Queue(80), Order::Place(80, CellKey(99))]);
}

#[test]
fn paid_mobile_reanchors_after_factory_loss() {
    let mut f = census(2700);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    let old = f.assets.iter().find(|a| a.role == Role::Building(Item::Weapons)).unwrap().id;
    remove_asset(&mut f, old);
    add_asset(&mut f, 22, Role::Building(Item::Weapons));
    advance_tick(&mut f, 15);
    f.district.as_mut().unwrap().vehicle = Line::Ready(70);
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor), Order::Collect(70, Product::Armor)]);
    assert_eq!(runtime.committed(), 0);
}

#[test]
fn uncertain_empty_queue_never_reissues_or_terminates_other_bot_work() {
    let mut f = census(2700);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    advance_tick(&mut f, 200);
    // No observed native effect; keep the vehicle job and debt, but infantry
    // is independent and may be purchased as funds permit.
    let result = runtime.advance(&f, &mut orders);
    assert!(!matches!(result, skylyn::ra2::runtime::Report::Stopped(_)));
    assert_eq!(orders.0.iter().filter(|o| **o == Order::Train(70, Product::Armor)).count(), 1);
    assert_eq!(runtime.committed(), 1100);
}

#[test]
fn ore_lower_bound_can_raise_miner_target_and_expires_after_300_ticks() {
    let mut f = census(5000);
    add_asset(&mut f, 25, Role::Truck);
    let bays = f.assets.iter().filter(|a| a.role == Role::Building(Item::Refinery)).map(|a| a.id).collect();
    let ore = OreEvidence { at: f.now, bays, lower_stock: 160, mean_distance: 24, complete: false };
    assert_eq!(ore.targets(1).harvesters, 3);
    let d = f.district.as_mut().unwrap();
    d.truck = Some((95, 1200));
    d.ore = Some(ore);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(95, Product::Miner)]);
    assert!(!runtime.needs_ore_survey(&f.assets, f.now));
    assert!(runtime.needs_ore_survey(&f.assets, f.now + 300));
    add_asset(&mut f, 26, Role::Building(Item::Refinery));
    assert!(runtime.needs_ore_survey(&f.assets, f.now));
}

#[test]
fn radar_airfield_retains_producer_role_and_satisfies_radar_plan() {
    use skylyn::ra2::l0::opening::classify;
    let role = classify("AIR_RADAR", true, -50, |_, key| Some(match key {
        "Factory" => "AircraftType", "Radar" => "yes", _ => "",
    }.into()), |_| None);
    assert_eq!(role, Some(Role::Building(Item::Aircraft)));
    let mut f = census(5000);
    f.district = None;
    add_asset(&mut f, 21, Role::Building(Item::Aircraft));
    f.assets.last_mut().unwrap().radar = true;
    f.offers.push(skylyn::ra2::runtime::Offer { item: Item::Radar, product: 80, cost: 2000, power: -50 });
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert!(orders.0.is_empty());
}

#[test]
fn restored_gateway_waits_for_paid_mobile_before_new_spending() {
    let mut f = census(5000);
    let mut old = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    old.advance(&f, &mut orders);
    let mut revived = Runtime::new(2, 1, 1);
    revived.restore_pending_orders(old.take_pending_orders());
    advance_tick(&mut f, 15);
    f.district.as_mut().unwrap().vehicle = Line::Busy(70);
    f.offers.push(skylyn::ra2::runtime::Offer { item: Item::Radar, product: 80, cost: 500, power: -50 });
    revived.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor)]);
    advance_tick(&mut f, 15);
    f.district.as_mut().unwrap().vehicle = Line::Ready(70);
    revived.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor), Order::Collect(70, Product::Armor)]);
    assert_eq!(revived.committed(), 0);
}

#[test]
fn restored_gateway_reanchors_only_exact_paid_building() {
    let mut f = census(5000);
    f.district = None;
    f.offers.push(skylyn::ra2::runtime::Offer { item: Item::Radar, product: 80, cost: 500, power: -50 });
    let mut old = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    old.advance(&f, &mut orders);
    let mut revived = Runtime::new(2, 1, 1);
    revived.restore_pending_orders(old.take_pending_orders());
    advance_tick(&mut f, 15);
    f.line = Line::Ready(81);
    revived.advance(&f, &mut orders);
    assert!(revived.placing().is_none());
    advance_tick(&mut f, 15);
    f.line = Line::Ready(80);
    revived.advance(&f, &mut orders);
    assert!(revived.placing().is_some());
    advance_tick(&mut f, 15);
    f.site = Some(CellKey(99));
    revived.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Queue(80), Order::Place(80, CellKey(99))]);
}

#[test]
fn untracked_paid_building_is_adopted_only_by_autonomous_seat() {
    let mut f = census(0);
    f.district = None;
    f.line = Line::Ready(80);
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert!(runtime.placing().is_some());
    assert_eq!(runtime.committed(), 0);
    advance_tick(&mut f, 15);
    f.site = Some(CellKey(99));
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Place(80, CellKey(99))]);
    f.autonomous = false;
    let mut copilot = Runtime::new(f.now, 1, 1);
    let mut other = Orders::default();
    copilot.advance(&f, &mut other);
    assert!(other.0.is_empty());
}

fn refinery_expansion_case(complete: bool) -> Vec<Order> {
    use skylyn::ra2::runtime::front::Front;
    let mut f = census(10_000);
    add_asset(&mut f, 25, Role::Truck);
    add_asset(&mut f, 26, Role::Truck);
    f.front = Some(Front { points: vec![], units: vec![], bases: vec![(1, 1)], contacts: vec![], complete: true, scout_seen: vec![] });
    f.offers.push(skylyn::ra2::runtime::Offer { item: Item::Refinery, product: 82, cost: 2000, power: -50 });
    let d = f.district.as_mut().unwrap();
    d.vehicle = Line::Contested;
    let roster = d.roster.as_mut().unwrap();
    roster.infantry = Line::Contested;
    for n in 30..34 {
        let id = ActorId { session: 1, native: n, incarnation: n as u64 };
        roster.mobile.push((id, 70, Product::Armor));
        f.own_types.push((id, 70));
        f.own_handles.push(n);
    }
    let mut runtime = Runtime::new(1, 1, 1);
    let mut orders = Orders::default();
    runtime.advance(&f, &mut orders);
    assert!(orders.0.is_empty());
    advance_tick(&mut f, 300);
    let bays = f.assets.iter().filter(|a| a.role == Role::Building(Item::Refinery)).map(|a| a.id).collect();
    f.district.as_mut().unwrap().ore = Some(OreEvidence {
        at: f.now, bays, lower_stock: 220, mean_distance: 15, complete,
    });
    runtime.advance(&f, &mut orders);
    orders.0
}

#[test]
fn funded_long_haul_evidence_can_reopen_second_refinery_plan() {
    assert_eq!(refinery_expansion_case(true), [Order::Queue(82)]);
    assert!(refinery_expansion_case(false).is_empty());
}

fn defense_census(cash:i64) -> HostSnapshot {
    use skylyn::ra2::runtime::defense::{Counts,Frame,Grid,Quote};
    let mut f=census(cash);
    f.power=Some(900);
    f.auxiliary.defense=Line::Empty;
    f.defense=Frame {
        grid:Some(Grid{output:1000,drain:100,live_drain:100}),
        counts:Some(Counts::default()),
        ground:Some(Quote{offer:skylyn::ra2::runtime::Offer{
            item:Item::Defense,product:90,cost:600,power:0
        },site:CellKey(40)}),
        air:Some(Quote{offer:skylyn::ra2::runtime::Offer{
            item:Item::Defense,product:91,cost:1000,power:-50
        },site:CellKey(41)}),
        ..Default::default()
    };
    let d=f.district.as_mut().unwrap();
    d.vehicle=Line::Contested;
    d.roster.as_mut().unwrap().infantry=Line::Contested;
    f
}
fn mature_defense(f:&mut HostSnapshot,r:&mut Runtime,o:&mut Orders) {
    let frame=std::mem::take(&mut f.defense);
    r.advance(f,o);
    advance_tick(f,300);
    f.defense=frame;
}
#[test]
fn exact_busy_releases_yard_not_debt_and_both_strips_run() {
    let mut f=defense_census(10_000);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    mature_defense(&mut f,&mut r,&mut o);
    f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:2000,power:-50});
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Queue(80)]);
    advance_tick(&mut f,15);
    // Without positive Busy evidence, do not drop the still pending yard attempt.
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Queue(80)]);
    advance_tick(&mut f,15);
    f.line=Line::Busy(80);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Queue(80),Order::QueueDefense(90)]);
    assert_eq!(r.committed(),2600);
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Busy(90);
    r.advance(&f,&mut o);
    assert_eq!(r.committed(),2600);
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Ready(90);
    f.defense.ready_site=Some(CellKey(40));
    assert_eq!(r.committed_for(&f),2000);
    r.advance(&f,&mut o);
    assert_eq!(r.committed(),2000);
    assert_eq!(o.0,[Order::Queue(80),Order::QueueDefense(90),Order::PlaceDefense(90,CellKey(40))]);
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Empty;
    f.defense.counts=None;
    // Empty alone is insufficient delivery proof.
    r.advance(&f,&mut o);
    assert_eq!(o.0.len(),3);
    advance_tick(&mut f,15);
    let new=add_asset(&mut f,90,Role::Building(Item::Defense));
    f.assets.iter_mut().find(|a|a.id==new).unwrap().cell=CellKey(40);
    assert_eq!(r.advance(&f,&mut o),skylyn::ra2::runtime::Report::Observed);
}
#[test]
fn unobserved_defense_attempt_retains_debt_and_never_requeues() {
    let mut f=defense_census(10_000);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    mature_defense(&mut f,&mut r,&mut o);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90)]);
    advance_tick(&mut f,150);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90)]);
    assert_eq!(r.committed(),600);
}
#[test]
fn lost_unpaid_defense_quote_quarantines_spending_until_ready() {
    let mut f=defense_census(10_000);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    mature_defense(&mut f,&mut r,&mut o);
    r.advance(&f,&mut o);
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Busy(90);
    r.advance(&f,&mut o);
    let mut new=Runtime::new(f.now,1,1);
    new.restore_pending_orders(r.take_pending_orders());
    f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:1000,power:-50});
    advance_tick(&mut f,15);
    new.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90)]);
    f.offers.clear();
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Ready(90);
    f.defense.ready_site=Some(CellKey(40));
    new.advance(&f,&mut o);
    advance_tick(&mut f,15);
    new.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90),Order::PlaceDefense(90,CellKey(40))]);
}
#[test]
fn defense_ready_reanchors_and_places_only_once_after_yard_loss() {
    let mut f=defense_census(10_000);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    mature_defense(&mut f,&mut r,&mut o);
    r.advance(&f,&mut o);
    let old=f.assets[0].id;
    remove_asset(&mut f,old);
    add_asset(&mut f,22,Role::Yard);
    advance_tick(&mut f,15);
    f.auxiliary.defense=Line::Ready(90);
    f.defense.ready_site=Some(CellKey(41));
    r.advance(&f,&mut o);
    advance_tick(&mut f,15);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90),Order::PlaceDefense(90,CellKey(41))]);
    assert_eq!(r.committed(),0);
}
#[test]
fn visible_air_urgency_uses_native_aa_quote_not_ground_quote() {
    let mut f=defense_census(1700);
    f.defense.observed_air=Some(1);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(91)]);
    assert_eq!(r.approaching_air(f.now+180),1);
    assert_eq!(r.approaching_air(f.now+181),0);
}
#[test]
fn defense_consumers_preserve_grid_and_copilot_never_adopts_native_defense() {
    use skylyn::ra2::runtime::defense::Grid;
    assert!(!Grid{output:100,drain:99,live_drain:99}.breaks_reserve(0));
    assert!(Grid{output:200,drain:50,live_drain:50}.breaks_reserve(-50));
    assert!(!Grid{output:1000,drain:200,live_drain:200}.breaks_reserve(-50));
    let mut f=defense_census(10_000);
    f.autonomous=false;
    f.auxiliary.defense=Line::Ready(90);
    f.defense.ready_site=Some(CellKey(40));
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert!(!o.0.iter().any(|o|matches!(o,Order::QueueDefense(..)|Order::PlaceDefense(..))));
}
#[test]
fn combat_buildcat_is_independent_native_strip_not_main_building() {
    use skylyn::ra2::l0::opening::classify;
    assert_eq!(classify("TOWER",true,-50,|_,key|Some(if key=="BuildCat"{"Combat"}else{""}.into()),|_|None),
        Some(Role::Building(Item::Defense)));
}
#[test]
fn defense_normal_plan_fallback_respects_named_count() {
    let mut f=defense_census(4000);
    f.defense.ring=f.defense.ground.take();
    f.defense.air=None;
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    mature_defense(&mut f,&mut r,&mut o);
    f.defense.counts.as_mut().unwrap().plan_count=2;
    r.advance(&f,&mut o);
    assert!(o.0.is_empty());
    advance_tick(&mut f,15);
    f.defense.counts.as_mut().unwrap().plan_count=1;
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::QueueDefense(90)]);
}
#[test]
fn mature_grid_reserve_precedes_optional_radar() {
    use skylyn::ra2::runtime::{Offer,defense::Grid};
    let mut f=defense_census(5000);
    add_asset(&mut f,33,Role::Truck);
    f.power=Some(50);
    f.defense.grid=Some(Grid{output:200,drain:150,live_drain:150});
    f.defense.counts=None;
    f.offers.extend([
        Offer{item:Item::Radar,product:80,cost:500,power:-50},
        Offer{item:Item::Power,product:81,cost:800,power:200}
    ]);
    let mut r=Runtime::new(1,1,1);
    let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Queue(81)]);
}

fn air_census(cash:i64)->HostSnapshot{
    use skylyn::ra2::runtime::aux_production::{AirFrame,AirCandidate};
    let mut f=census(cash);
    add_asset(&mut f,40,Role::Building(Item::Aircraft));
    f.auxiliary.aircraft=Line::Empty;
    let d=f.district.as_mut().unwrap();d.vehicle=Line::Contested;
    d.roster.as_mut().unwrap().infantry=Line::Contested;
    f.aux_production.air=Some(AirFrame{
        pads:4,candidates:vec![AirCandidate{ty:90,cost:1200,owned:0,airport_bound:true,heavy:false,signature:false}],
        ..Default::default()
    });
    f
}
fn mature_aux(f:&mut HostSnapshot,r:&mut Runtime,o:&mut Orders){
    let aux=std::mem::take(&mut f.aux_production);
    r.advance(f,o);
    advance_tick(f,300);
    f.aux_production=aux;
}
#[test]
fn aircraft_active_queue_and_native_ready_delivery(){
    let mut f=air_census(6000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    mature_aux(&mut f,&mut r,&mut o);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(90,Product::Aircraft)]);
    assert_eq!(r.committed(),1200);
    advance_tick(&mut f,15);f.auxiliary.aircraft=Line::Busy(90);
    r.advance(&f,&mut o);assert_eq!(r.committed(),1200);
    advance_tick(&mut f,15);f.auxiliary.aircraft=Line::Ready(90);
    assert_eq!(r.committed_for(&f),0);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(90,Product::Aircraft),Order::Collect(90,Product::Aircraft)]);
    assert_eq!(r.committed(),0);
}
#[test]
fn aircraft_stock_inhibits_purchase_and_national_signature_is_ranked(){
    use skylyn::ra2::runtime::aux_production::AirCandidate;
    let mut f=air_census(6000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    mature_aux(&mut f,&mut r,&mut o);
    f.aux_production.air.as_mut().unwrap().stock=4;
    r.advance(&f,&mut o);assert!(o.0.is_empty());
    advance_tick(&mut f,15);
    let a=f.aux_production.air.as_mut().unwrap();a.stock=0;
    a.candidates.push(AirCandidate{ty:91,cost:1500,owned:0,airport_bound:true,heavy:false,signature:true});
    r.advance(&f,&mut o);assert_eq!(o.0,[Order::Train(91,Product::Aircraft)]);
}
#[test]
fn loaded_idle_fixed_wing_types_stop_buying_after_native_term(){
    let mut f=air_census(6000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    mature_aux(&mut f,&mut r,&mut o);
    f.auxiliary.aircraft=Line::Contested;
    f.aux_production.air.as_mut().unwrap().idle_by_type.insert(90,(2,2));
    for _ in 0..11 {r.advance(&f,&mut o);advance_tick(&mut f,45);}
    f.auxiliary.aircraft=Line::Empty;
    r.advance(&f,&mut o);
    assert!(o.0.is_empty());
}
#[test]
fn aircraft_cannot_spend_the_new_building_commitment(){
    let mut f=air_census(3000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    mature_aux(&mut f,&mut r,&mut o);
    f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:2000,power:-50});
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Queue(80)]);
    assert_eq!(r.committed(),2000);
}
fn sea_contact(now:Tick)->skylyn::ra2::runtime::aux_production::Contact{
    skylyn::ra2::runtime::aux_production::Contact{id:999,ty:200,cell:CellKey(9),xy:(30,30),hp:600,seen:now,
      water_zone:Some(1),waterbeach_zone:Some(1)}
}
fn sea_census(cash:i64)->HostSnapshot{
    use skylyn::ra2::{l0::naval_purchase as sea,runtime::aux_production::SeaFrame};
    let mut f=census(cash);let yard=add_asset(&mut f,41,Role::Building(Item::Shipyard));
    f.auxiliary.naval=Line::Empty;
    let d=f.district.as_mut().unwrap();d.vehicle=Line::Contested;d.roster.as_mut().unwrap().infantry=Line::Contested;
    f.aux_production.contacts.push(sea_contact(f.now));
    f.aux_production.sea=Some(SeaFrame{
        targets:vec![sea::Target{ty:200,district:(1,1),hp:600,count:1,underwater:false,sensed:None,recent:true}],
        hulls:vec![],
        candidates:vec![sea::Candidate{ty:92,cost:1200,owned:0,producer:yard.native,
             answers:vec![sea::Capacity{connected:true,output90_milli:50_000,detector:false}]}]
    });
    f
}
#[test]
fn positive_sea_deficit_can_start_ship_not_ground_vehicle(){
    let mut f=sea_census(5000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(92,Product::Naval)]);
    assert_eq!(r.committed(),1200);
    advance_tick(&mut f,15);f.auxiliary.naval=Line::Ready(92);
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(92,Product::Naval),Order::Collect(92,Product::Naval)]);
}
#[test]
fn disconnected_or_fully_covered_sea_needs_do_not_buy(){
    use skylyn::ra2::l0::naval_purchase::{Hull,Capacity};
    for covered in [false,true]{
        let mut f=sea_census(5000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
        let s=f.aux_production.sea.as_mut().unwrap();
        if covered{s.hulls.push(Hull{health_permille:1000,committed:None,distance:vec![2],
            answers:vec![Capacity{connected:true,output90_milli:60_000,detector:false}]});}
        else{s.candidates[0].answers[0].connected=false;}
        r.advance(&f,&mut o);assert!(o.0.is_empty());
    }
}
#[test]
fn shipyard_requires_positive_contact_and_native_site_quote(){
    use skylyn::ra2::runtime::{Offer,aux_production::YardQuote};
    for has_contact in [false,true]{
        let mut f=census(10000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
        f.district=None;f.power=Some(900);
        add_asset(&mut f,22,Role::Building(Item::Refinery));add_asset(&mut f,25,Role::Truck);
        r.advance(&f,&mut o);advance_tick(&mut f,300);
        let offer=Offer{item:Item::Shipyard,product:93,cost:1000,power:-50};
        f.offers.push(offer);f.aux_production.shipyard=Some(YardQuote{offer,site:CellKey(99)});
        if has_contact{f.aux_production.contacts.push(sea_contact(f.now));}
        r.advance(&f,&mut o);
        assert_eq!(o.0,if has_contact{vec![Order::Queue(93)]}else{vec![]});
    }
}
#[test]
fn naval_hull_allocated_once_and_unknown_sensor_evidence_not_purchase(){
    use skylyn::ra2::l0::naval_purchase as sea;
    let a=sea::Target{ty:11,district:(0,0),hp:600,count:1,underwater:false,sensed:None,recent:true};
    let b=sea::Target{district:(1,0),..a};
    let cap=sea::Capacity{connected:true,output90_milli:60_000,detector:false};
    let hull=sea::Hull{health_permille:1000,committed:None,answers:vec![cap,cap],distance:vec![1,2]};
    let candidate=sea::Candidate{ty:92,cost:1200,owned:0,producer:41,answers:vec![cap,cap]};
    assert_eq!(sea::choose(&[a,b],&[hull],&[candidate],1500).unwrap().ty,92);
    let submerged=sea::Target{underwater:true,..a};
    let sensor=sea::Candidate{ty:93,cost:800,owned:0,producer:41,
        answers:vec![sea::Capacity{connected:true,output90_milli:0,detector:true}]};
    assert!(sea::choose(&[submerged],&[],&[sensor],1000).is_none());
    assert_eq!(sea::naval_slot(1,true,false,false,false),Some(1));
    assert_eq!(sea::naval_slot(0,true,false,false,false),None);
}
#[test]
fn unknown_unpaid_native_auxiliary_line_quarantines_new_purchases(){
    let mut f=air_census(10000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    f.auxiliary.naval=Line::Busy(95);
    f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:1000,power:-50});
    mature_aux(&mut f,&mut r,&mut o);r.advance(&f,&mut o);assert!(o.0.is_empty());
}

fn add_fighter(f:&mut HostSnapshot,n:i64,ty:i64,kind:Product) {
    let id=ActorId{session:1,native:n,incarnation:n as u64};
    f.own_handles.push(n);f.own_types.push((id,ty));
    f.district.as_mut().unwrap().roster.as_mut().unwrap().mobile.push((id,ty,kind));
}

#[test]
fn autonomous_current_direct_gap_changes_real_train_order_but_stale_or_covered_does_not() {
    use skylyn::ra2::composition::{MatchupFrame,MatchupKind,MatchupRow};
    for (fresh,covered,wanted) in [(true,Some(0),72),(false,Some(0),70),(true,Some(8),70),(true,None,70)] {
        let mut f=census(0);
        for (n,kind,ty) in [(100,Product::Armor,170),(101,Product::Armor,170),
            (102,Product::Infantry,171),(103,Product::Infantry,171)] { add_fighter(&mut f,n,ty,kind); }
        let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
        r.advance(&f,&mut o);advance_tick(&mut f,300);f.cash=6000;
        let at=if fresh{f.now}else{f.now-1};
        let roster=f.district.as_mut().unwrap().roster.as_mut().unwrap();
        roster.choices.push(Candidate{kind:Product::Armor,ty:72,cost:1000,range:1200});
        roster.matchup=Some(MatchupFrame{observed_at:at,rows:vec![MatchupRow{
            kind:MatchupKind::Air,ty:99,near:2,far:0,covered,
            quality:[(70,0),(71,0),(72,500)].into_iter().collect()}]});
        r.advance(&f,&mut o);
        assert_eq!(o.0,[Order::Train(wanted,Product::Armor)]);
    }
}

#[test]
fn autonomous_ground_reinforcement_does_not_stop_at_the_old_thirty_body_cap() {
    let mut f=census(6000);
    for n in 100..134 {let kind=if n%2==0{Product::Armor}else{Product::Infantry};add_fighter(&mut f,n,if n%2==0{70}else{71},kind);}
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(70,Product::Armor)]);
}

#[test]
fn untracked_unpaid_native_land_line_blocks_all_new_paid_orders() {
    for kind in [Product::Armor,Product::Infantry] {
        let mut f=census(6000);
        f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:500,power:-50});
        let d=f.district.as_mut().unwrap();
        if kind==Product::Armor{d.vehicle=Line::Busy(70);}else{d.roster.as_mut().unwrap().infantry=Line::Busy(71);}
        let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
        r.advance(&f,&mut o);
        assert!(o.0.is_empty());assert_eq!(r.committed(),0);
    }
}

#[test]
fn mismatched_busy_type_cannot_hide_an_unknown_native_debt() {
    let mut f=census(6000);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    advance_tick(&mut f,15);f.district.as_mut().unwrap().vehicle=Line::Busy(77);
    f.offers.push(skylyn::ra2::runtime::Offer{item:Item::Radar,product:80,cost:500,power:-50});
    r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(70,Product::Armor)]);assert_eq!(r.committed(),900);
}

#[test]
fn positively_classified_paid_ground_product_can_be_adopted_without_new_debt() {
    for (ty,kind) in [(70,Product::Armor),(71,Product::Infantry),(72,Product::Miner)] {
        let mut f=census(0);let d=f.district.as_mut().unwrap();
        if kind==Product::Infantry{d.roster.as_mut().unwrap().infantry=Line::Ready(ty);}else{d.vehicle=Line::Ready(ty);}
        d.roster.as_mut().unwrap().native_products.push((ty,kind));
        let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
        r.advance(&f,&mut o);
        assert_eq!(o.0,[Order::Collect(ty,kind)]);assert_eq!(r.committed(),0);
    }
}

#[derive(Default)]
struct RejectArmor(Vec<Order>);
impl CommandSink<Order> for RejectArmor {
    fn submit(&mut self,_:ActorId,cmd:&Order)->bool {
        self.0.push(*cmd);!matches!(cmd,Order::Train(_,Product::Armor))
    }
}

#[test]
fn a_refused_vehicle_quote_only_pauses_its_native_lane() {
    let mut f=census(2700);let mut r=Runtime::new(1,1,1);let mut o=RejectArmor::default();
    r.advance(&f,&mut o);assert_eq!(r.committed(),0);
    advance_tick(&mut f,15);r.advance(&f,&mut o);
    assert_eq!(o.0,[Order::Train(70,Product::Armor),Order::Train(71,Product::Infantry)]);
    assert_eq!(r.committed(),200);
}

#[test]
fn essential_power_quote_banks_without_measured_income_then_expires() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(2700);
    let power = f.assets.iter().find(|a| a.role == Role::Building(Item::Power)).unwrap().id;
    remove_asset(&mut f, power);
    f.offers.push(Offer { item: Item::Power, product: 81, cost: 3000, power: 200 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    assert!(o.0.is_empty());
    assert_eq!(r.committed(), 0); // reversible saving, not accepted debt
    f.offers.clear();
    advance_tick(&mut f, 15);
    r.advance(&f, &mut o);
    assert!(o.0.is_empty()); // a missing bounded survey does not cancel the appointment
    advance_tick(&mut f, 285);
    r.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Train(70, Product::Armor)]);
}

#[test]
fn essential_saving_reprices_and_submits_when_funded() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(2700);
    let power = f.assets.iter().find(|a| a.role == Role::Building(Item::Power)).unwrap().id;
    remove_asset(&mut f, power);
    f.offers.push(Offer { item: Item::Power, product: 81, cost: 3000, power: 200 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    advance_tick(&mut f, 15);
    f.offers[0].cost = 2800;
    f.cash = 2800;
    r.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Queue(81)]);
    assert_eq!(r.committed(), 2800);
}

#[test]
fn positive_wallet_delta_never_authorizes_surplus_investment() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(100);
    f.district = None;
    f.offers.push(Offer { item: Item::Purifier, product: 83, cost: 500, power: -50 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    advance_tick(&mut f, 150);
    f.cash = 6000; // a grant/refund/net gain cannot prove earned income
    r.advance(&f, &mut o);
    assert!(o.0.is_empty());
    advance_tick(&mut f, 15);
    f.cash = 12_000;
    r.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Queue(83)]);
}

#[test]
fn affordable_last_miner_precedes_a_competing_power_purchase() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(2000);
    let truck = f.assets.iter().find(|a| a.role == Role::Truck).unwrap().id;
    remove_asset(&mut f, truck);
    f.power = Some(-100);
    f.offers.push(Offer { item: Item::Power, product: 81, cost: 1200, power: 200 });
    f.district.as_mut().unwrap().truck = Some((72, 1400));
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Train(72, Product::Miner)]);
    assert_eq!(r.committed(), 1400);
}

#[test]
fn all_native_strips_are_checked_even_without_optional_district() {
    use skylyn::ra2::runtime::Offer;
    for problem in [Line::Busy(70), Line::OpaqueDebt, Line::Contested] {
        let mut f = census(6000);
        f.district = None;
        f.native_land = Some((problem, Line::Empty));
        f.auxiliary.defense = Line::Empty;
        f.auxiliary.naval = Line::Empty;
        f.auxiliary.aircraft = Line::Empty;
        f.offers.push(Offer { item: Item::Radar, product: 80, cost: 500, power: -50 });
        let mut r = Runtime::new(1, 1, 1);
        let mut o = Orders::default();
        r.advance(&f, &mut o);
        assert!(o.0.is_empty(), "problem: {problem:?}");
    }
}

#[test]
fn opaque_native_debt_does_not_block_an_independent_paid_delivery() {
    let mut f = census(6000);
    f.auxiliary.defense = Line::from_native(90, 2, 0);
    let d = f.district.as_mut().unwrap();
    d.vehicle = Line::Ready(70);
    d.roster.as_mut().unwrap().native_products.push((70, Product::Armor));
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Collect(70, Product::Armor)]);
    assert_eq!(r.committed(), 0);
}

#[test]
fn suspended_busy_building_retains_quote_until_exact_ready() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(5000);
    f.district = None;
    f.offers.push(Offer { item: Item::Radar, product: 80, cost: 1500, power: -50 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    advance_tick(&mut f, 15);
    f.line = Line::Busy(80);
    r.advance(&f, &mut o); // exact Busy releases yard Gateway, not financial debt
    assert_eq!(r.committed(), 1500);
    let mut revived = Runtime::new(f.now, 1, 1);
    revived.restore_production(r.suspend_production());
    assert_eq!(revived.committed(), 1500);
    advance_tick(&mut f, 15);
    f.line = Line::Ready(81);
    revived.advance(&f, &mut o);
    assert!(revived.placing().is_none());
    assert_eq!(revived.committed(), 1500);
    advance_tick(&mut f, 15);
    f.line = Line::Ready(80);
    assert_eq!(revived.committed_for(&f), 0);
    revived.advance(&f, &mut o);
    assert_eq!(revived.committed(), 0);
    assert!(revived.placing().is_some());
    assert_eq!(o.0, [Order::Queue(80)]);
}

#[test]
fn suspended_mobile_busy_quote_allows_only_remaining_wallet() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(5000);
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    let mut revived = Runtime::new(2, 1, 1);
    revived.restore_production(r.suspend_production());
    assert_eq!(revived.committed(), 900);
    advance_tick(&mut f, 15);
    f.cash = 1300;
    f.district.as_mut().unwrap().vehicle = Line::Busy(70);
    f.offers.push(Offer { item: Item::Radar, product: 80, cost: 500, power: -50 });
    revived.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Train(70, Product::Armor)]);
    advance_tick(&mut f, 15);
    f.cash = 1400;
    revived.advance(&f, &mut o);
    assert_eq!(o.0, [Order::Train(70, Product::Armor), Order::Queue(80)]);
    assert_eq!(revived.committed(), 1400);
}

#[test]
fn terminal_stop_and_repeated_suspension_keep_unconfirmed_quote() {
    use skylyn::ra2::runtime::Offer;
    let mut f = census(5000);
    f.district = None;
    f.offers.push(Offer { item: Item::Radar, product: 80, cost: 1500, power: -50 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    r.advance(&f, &mut o);
    advance_tick(&mut f, 15);
    f.auth.epoch = 2;
    assert!(matches!(r.advance(&f, &mut o), skylyn::ra2::runtime::Report::Stopped(_)));
    let mut revived = Runtime::new(f.now, 1, 2);
    revived.restore_production(r.suspend_production());
    let mut twice = Runtime::new(f.now, 1, 2);
    twice.restore_production(revived.suspend_production());
    assert_eq!(twice.committed(), 1500);
    advance_tick(&mut f, 900);
    twice.advance(&f, &mut o); // Empty and elapsed time do not prove cancellation
    assert_eq!(twice.committed(), 1500);
    assert_eq!(o.0, [Order::Queue(80)]);
}

fn bay_congestion_case(interrupt: bool, current: Option<usize>, cash: i64) -> Vec<Order> {
    use skylyn::ra2::runtime::{Offer, front::Front};
    let mut f = census(cash);
    add_asset(&mut f, 25, Role::Truck);
    f.front = Some(Front { points: vec![], units: vec![], bases: vec![(1, 1)],
        contacts: vec![], complete: true, scout_seen: vec![] });
    let d = f.district.as_mut().unwrap();
    d.vehicle = Line::Contested;
    d.roster.as_mut().unwrap().infantry = Line::Contested;
    for n in 30..34 {
        let id = ActorId { session: 1, native: n, incarnation: n as u64 };
        d.roster.as_mut().unwrap().mobile.push((id, 70, Product::Armor));
        f.own_types.push((id, 70));
        f.own_handles.push(n);
    }
    let bays = f.assets.iter().filter(|a| a.role == Role::Building(Item::Refinery))
        .map(|a| a.id).collect::<Vec<_>>();
    f.offers.push(Offer { item: Item::Refinery, product: 82, cost: 2000, power: -50 });
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    for i in 0..=10 {
        let d = f.district.as_mut().unwrap();
        d.bay_waiting = if i == 10 { current } else if interrupt && i == 5 { None } else { Some(1) };
        d.ore = Some(OreEvidence { at: f.now, bays: bays.clone(), lower_stock: 220,
            mean_distance: 6, complete: true });
        r.advance(&f, &mut o);
        if i != 10 { advance_tick(&mut f, 30); }
    }
    o.0
}

#[test]
fn sustained_current_unloading_congestion_can_unlock_a_funded_refinery() {
    assert_eq!(bay_congestion_case(false, Some(1), 10_000), [Order::Queue(82)]);
    assert!(bay_congestion_case(true, Some(1), 10_000).is_empty());
    assert!(bay_congestion_case(false, Some(0), 10_000).is_empty());
    assert!(bay_congestion_case(false, Some(1), 3700).is_empty());
}

#[test]
fn suspended_busy_defense_is_funded_without_old_yard_lease() {
    use skylyn::ra2::runtime::Offer;
    let mut f = defense_census(10_000);
    let mut r = Runtime::new(1, 1, 1);
    let mut o = Orders::default();
    mature_defense(&mut f, &mut r, &mut o);
    r.advance(&f, &mut o);
    advance_tick(&mut f, 15);
    f.auxiliary.defense = Line::Busy(90);
    r.advance(&f, &mut o);
    assert_eq!(r.committed(), 600);
    let mut revived = Runtime::new(f.now, 1, 1);
    revived.restore_production(r.suspend_production());
    advance_tick(&mut f, 15);
    f.offers.push(Offer { item: Item::Radar, product: 80, cost: 1000, power: -50 });
    revived.advance(&f, &mut o);
    assert_eq!(o.0, [Order::QueueDefense(90), Order::Queue(80)]);
    assert_eq!(revived.committed(), 1600);
}
