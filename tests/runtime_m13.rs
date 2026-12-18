//! M13 runtime fixtures (not executed in the authoring environment).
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

// M13: the same terminal proof is required without a suspend/rearm.
fn m13_live_place(defense:bool) {
    use skylyn::ra2::runtime::Report;
    let mut f=census(0);f.district=None;
    let role=Role::Building(if defense{Item::Defense}else{Item::Radar});
    let old=add_asset(&mut f,90,role);
    if defense{f.auxiliary.defense=Line::Ready(90);f.defense.ready_site=Some(CellKey(99));}
    else{f.line=Line::Ready(90);f.site=Some(CellKey(99));}
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);advance_tick(&mut f,15);r.advance(&f,&mut s);
    assert_eq!(s.0,[if defense{Order::PlaceDefense(90,CellKey(99))}else{Order::Place(90,CellKey(99))}]);
    if defense{f.auxiliary.defense=Line::Empty;}else{f.line=Line::Empty;}
    // Same raw id, new incarnation, at the quoted cell: not a new delivery.
    remove_asset(&mut f,old);let reuse=add_asset(&mut f,90,role);
    let reincarnated=ActorId{incarnation:reuse.incarnation+1000,..reuse};
    f.assets.iter_mut().find(|a|a.id==reuse).unwrap().id=reincarnated;
    f.assets.iter_mut().find(|a|a.id==reincarnated).unwrap().cell=CellKey(99);
    f.own_types.iter_mut().find(|(a,_)|*a==reuse).unwrap().0=reincarnated;
    advance_tick(&mut f,15);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    let wrong=add_asset(&mut f,91,role);
    f.assets.iter_mut().find(|a|a.id==wrong).unwrap().ty=90;
    f.own_types.iter_mut().find(|(a,_)|*a==wrong).unwrap().1=90;
    advance_tick(&mut f,15);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    // Positive exact ready site is still not enough with a partial census.
    let a=f.assets.iter_mut().find(|a|a.id==wrong).unwrap();a.cell=CellKey(99);
    f.own_pages=0;advance_tick(&mut f,15);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    f.own_pages=1;advance_tick(&mut f,15);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);
    assert_eq!(s.0.len(),1);
}
#[test]fn m13_live_building_exact_site(){m13_live_place(false);}
#[test]fn m13_live_defense_exact_site(){m13_live_place(true);}

#[test]
fn m13_mobile_delivery_rejects_raw_reuse_and_two_new_matches(){
    use skylyn::ra2::runtime::Report;
    let mut f=census(0);let pre=ActorId{session:1,native:88,incarnation:88};
    f.own_handles.push(88);f.own_types.push((pre,70));
    let d=f.district.as_mut().unwrap();d.vehicle=Line::Ready(70);
    d.roster.as_mut().unwrap().native_products.push((70,Product::Armor));
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);assert_eq!(s.0,[Order::Collect(70,Product::Armor)]);
    f.district.as_mut().unwrap().vehicle=Line::Empty;
    f.own_types.iter_mut().find(|(a,_)|*a==pre).unwrap().0.incarnation+=100;
    advance_tick(&mut f,15);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    for raw in [89,90]{
        f.own_handles.push(raw);f.own_types.push((ActorId{session:1,native:raw,incarnation:raw as u64},70));
    }
    advance_tick(&mut f,15);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    f.own_handles.retain(|n|*n!=90);f.own_types.retain(|(id,_)|id.native!=90);
    advance_tick(&mut f,15);assert_eq!(r.advance(&f,&mut s),Report::Observed);
    assert_eq!(s.0.len(),1);
}

#[test]
fn m13_native_ready_releases_only_matching_paid_line_without_district(){
    let mut f=census(2700);
    f.native_land=Some((Line::Empty,Line::Empty));
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);assert_eq!(s.0,[Order::Train(70,Product::Armor)]);
    f.district=None;f.native_land=Some((Line::Ready(70),Line::Empty));
    assert_eq!(r.committed_for(&f),900); // submission frame cannot release
    advance_tick(&mut f,15);assert_eq!(r.committed_for(&f),0);
    r.advance(&f,&mut s);assert_eq!(r.committed(),0);
    assert_eq!(s.0.len(),1);
}

#[test]
fn m13_wallet_uses_net_drawdown_and_resets_on_gap(){
    use skylyn::ra2::runtime::economy_ops::WalletTrend;
    let mut w=WalletTrend::default();
    for t in (1..=451).step_by(30){w.sample(t,10000-(t as i64-1)*10);}
    assert_eq!(w.net_delta(451),Some(-4500));assert_eq!(w.cushion(451),1375);
    w.sample(520,12000);assert_eq!(w.net_delta(520),None);assert_eq!(w.cushion(520),0);
    for t in (550..=970).step_by(30){w.sample(t,12000+(t as i64-520));}
    assert_eq!(w.net_delta(970),Some(450));assert_eq!(w.cushion(970),0);
}

#[test]
fn m13_stalled_miner_requires_continuous_empty_harvest_and_cooldown(){
    use skylyn::ra2::runtime::{economy_ops::{Frame,MinerSample},service::Field};
    let mut f=census(0);let a=f.assets.iter_mut().find(|a|a.role==Role::Truck).unwrap();
    a.ready=false;let miner=MinerSample{id:a.id,ty:a.ty,at:a.cell,stalled:true};
    f.auth.allowed.insert((miner.id,Domain::Forces));
    f.district.as_mut().unwrap().fields.insert(miner.id,((1,1),vec![Field{cell:CellKey(66),xy:(3,3),haul:3,workers:0}]));
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    for n in 0..=20{
        if n>0{advance_tick(&mut f,15);}
        f.aux_production.economy=Some(Frame{at:f.now,alternate_income:false,miners:vec![miner]});
        r.advance(&f,&mut s);
        if n<20{assert!(s.0.is_empty());}
    }
    assert_eq!(s.0,[Order::RecoverHarvest{ty:miner.ty,at:miner.at,cell:CellKey(66)}]);
    for _ in 0..15{
        advance_tick(&mut f,15);f.aux_production.economy.as_mut().unwrap().at=f.now;
        r.advance(&f,&mut s);
    }
    assert_eq!(s.0.len(),1);
    advance_tick(&mut f,90);f.aux_production.economy.as_mut().unwrap().at=f.now;
    r.advance(&f,&mut s);assert!(r.stalled_miners(f.now).is_empty());
}

#[test]
fn m13_repair_quote_reserve_and_departure(){
    use skylyn::ra2::runtime::{maintenance::{self as m,Quote,Observation},theater,front::rotation::Post,specialist::Identity,Report};
    assert_eq!(m::repair_reserve(400,1000,10,2500),Some(320));
    assert_eq!(m::repair_reserve(400,1000,0,2500),None);
    let mut f=census(10000);f.district.as_mut().unwrap().roster.as_mut().unwrap().choices.clear();
    add_asset(&mut f,36,Role::Truck);
    let depot=add_asset(&mut f,40,Role::Building(Item::Repair));
    let patient=ActorId{session:1,native:50,incarnation:50};
    f.own_handles.push(50);f.own_types.push((patient,50));f.auth.allowed.insert((patient,Domain::Forces));
    let from=Post{cell:CellKey(50),xy:(10,10)};let location=Post{cell:CellKey(40),xy:(12,10)};
    let q=Quote{tick:f.now,patient:Identity{id:patient,ty:50},from,hp:200,strength:400,
        depot:Identity{id:depot,ty:40},location,reserve:320,backup:None};
    f.aux_production.theater=Some(theater::Frame{at:f.now,contacts_complete:true,fighters_complete:true,..Default::default()});
    f.aux_production.maintenance=Some(m::Frame{at:f.now,quote:Some(q),observation:None});
    assert!(q.valid(&f));
    f.auth.allowed.remove(&(depot,Domain::Production));assert!(!q.valid(&f));f.auth.allowed.insert((depot,Domain::Production));
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(s.0,[Order::RepairVehicle{q}]);
    assert_eq!(r.committed(),320);
    for (hp,at,entering,departed) in [(250,location,true,false),(400,location,true,false),(400,from,false,true)]{
        advance_tick(&mut f,15);f.aux_production.theater.as_mut().unwrap().at=f.now;
        f.aux_production.maintenance=Some(m::Frame{at:f.now,quote:None,observation:Some(Observation{
            tick:f.now,patient:q.patient,depot:q.depot,at,hp,strength:400,entering,directed:entering})});
        let report=r.advance(&f,&mut s);
        if departed{assert_eq!(report,Report::Observed);assert_eq!(r.committed(),0);}
        else{assert_ne!(report,Report::Observed);assert_eq!(r.committed(),320);}
    }
    assert_eq!(s.0.len(),1);
}

#[test]
fn m13_facilities_classify_by_positive_rule_capability(){
    use skylyn::ra2::l0::opening::classify;
    let read=|section:&str,key:&str|Some(match (section,key){
        ("IND","FactoryPlant")=>"yes",
        ("ROBOT","PowersUnit")=>"BOT",
        ("BOT","PoweredUnit")=>"yes",
        ("FALSE","PowersUnit")=>"OTHER",
        _=>"",
    }.to_string());
    assert_eq!(classify("IND",true,-30,read,|_|None),Some(Role::Building(Item::IndustrialPlant)));
    assert_eq!(classify("ROBOT",true,-30,read,|_|None),Some(Role::Building(Item::RobotControl)));
    assert_ne!(classify("FALSE",true,-30,read,|_|None),Some(Role::Building(Item::RobotControl)));
}
