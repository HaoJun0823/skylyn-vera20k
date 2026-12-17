use skylyn::{
    core::*,
    ra2::{
        CellKey,
        l0::plan_policy::BuildPlanItem as Item,
        runtime::{
            Asset, HostSnapshot, Line, Order, Role, Runtime,
            reinforce::{Candidate, Product, Roster},
            service::District,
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
            roster: Some(Roster {
                infantry: Line::Empty,
                mobile: vec![],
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
    f.now += 15;
    f.stamp.tick = f.now;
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
    f.now += 15;
    f.stamp.tick = f.now;
    f.district.as_mut().unwrap().vehicle = Line::Busy(70);
    runtime.advance(&f, &mut orders);
    assert_eq!(orders.0, [Order::Train(70, Product::Armor)]);
    assert_eq!(runtime.committed(), 900);
}
