//! M19 offline witnesses. Mock commands do not establish native movement,
//! earnings, map-wide ore, destruction, capture, or victory.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,runtime::{
    Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
    long_game::{self as lg,Coverage,Frame,OreLedger,OrePanel,OreProbe,OreRow,OreStatus,Posture,Regroup},
    campaign::{self,Kind,Sight,Mode},theater::{self as t,Core,Fighter},
    mobility::{Contact,TargetDomain},front::rotation::Post,service::District,reinforce::{Product,Roster},
}}};
use std::collections::BTreeMap;
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn asset(n:i64,role:Role,at:Post)->Asset{Asset{id:id(n),ty:n+100,role,cell:at.cell,ready:true,radar:false}}
fn bay(n:i64,x:u16)->Asset{asset(n,Role::Building(Item::Refinery),p(x,10))}
fn seed(probe:&OreProbe,now:Tick,center:Post,amount:i64)->OrePanel{
    OrePanel{at:now,bay:probe.bay,center,miner_ty:106,zone:5,complete:true,
        rows:(1..=8).map(|d|OreRow{at:p(center.xy.0+d,center.xy.1),amount}).collect()}
}
fn review(probe:&OreProbe,now:Tick,center:Post,amount:i64)->OrePanel{
    OrePanel{at:now,bay:probe.bay,center,miner_ty:106,zone:5,complete:true,
        rows:probe.points.iter().copied().map(|at|OreRow{at,amount}).collect()}
}
fn seeded()->(OreLedger,Asset){
    let a=bay(4,10);let mut l=OreLedger::default();l.sync(&[a]);
    let q=l.probe(1).unwrap();assert!(l.observe(1,&q,Some(&seed(&q,1,p(10,10),100))));(l,a)
}
fn low(l:&mut OreLedger,now:Tick,amount:i64)->bool{
    let q=l.probe(now).unwrap();let row=review(&q,now,p(10,10),amount);
    l.observe(now,&q,Some(&row))
}
#[test]fn same_cells_two_spaced_low_samples_trigger_local_pressure(){
    let (mut l,_)=seeded();
    assert_eq!(l.status(1)[0].1,OreStatus::Stable);
    assert!(l.probe(300).is_none());
    assert!(low(&mut l,301,20));assert_eq!(l.status(301)[0].1,OreStatus::Declining);
    assert!(!l.depleted(301));assert!(low(&mut l,601,10));assert!(l.depleted(601));
}
#[test]fn incomplete_or_missing_panel_never_becomes_zero(){
    let (mut l,_)=seeded();assert!(low(&mut l,301,0));
    let q=l.probe(601).unwrap();let mut r=review(&q,601,p(10,10),0);r.complete=false;
    assert!(!l.observe(601,&q,Some(&r)));assert_eq!(l.status(601)[0].1,OreStatus::Declining);
    assert!(l.probe(720).is_none());let q=l.probe(721).unwrap();
    assert!(!l.observe(721,&q,None));assert_eq!(l.status(1202)[0].1,OreStatus::Unknown);
}
#[test]fn panel_requires_exact_same_order_cells_component_and_type(){
    for mutation in 0..5{
        let (mut l,_)=seeded();let q=l.probe(301).unwrap();let mut r=review(&q,301,p(10,10),0);
        match mutation{0=>r.rows.pop().map(|_|()).unwrap(),1=>r.rows.swap(0,1),2=>r.rows[0].at=p(20,20),
            3=>r.zone+=1,_=>r.miner_ty+=1}
        assert!(!l.observe(301,&q,Some(&r)));assert_eq!(l.status(301)[0].1,OreStatus::Stable);
    }
}
#[test]fn seed_rejects_duplicates_zero_and_outside_radius(){
    for mutation in 0..3{
        let a=bay(4,10);let mut l=OreLedger::default();l.sync(&[a]);let q=l.probe(1).unwrap();
        let mut r=seed(&q,1,p(10,10),100);
        match mutation{0=>r.rows[1]=r.rows[0],1=>r.rows[0].amount=0,_=>r.rows[0].at=p(60,60)}
        assert!(!l.observe(1,&q,Some(&r)));assert_eq!(l.status(1)[0].1,OreStatus::Unknown);
    }
}
#[test]fn positive_rebound_resets_depletion_dwell(){
    let(mut l,_)=seeded();assert!(low(&mut l,301,5));assert!(low(&mut l,601,5));assert!(l.depleted(601));
    assert!(low(&mut l,901,60));assert!(!l.depleted(901));assert_eq!(l.status(901)[0].1,OreStatus::Stable);
    assert!(low(&mut l,1201,10));assert!(!l.depleted(1201));
}
#[test]fn stale_low_observations_do_not_bridge_long_gap(){
    let(mut l,_)=seeded();assert!(low(&mut l,301,5));assert!(low(&mut l,1501,5));
    assert!(!l.depleted(1501));assert!(low(&mut l,1801,5));assert!(l.depleted(1801));
}
#[test]fn fair_rotation_and_new_bay_unknown_prevent_global_pressure(){
    let(mut l,a)=seeded();let b=bay(5,40);l.sync(&[a,b]);
    let q=l.probe(2).unwrap();assert_eq!(q.bay.id,b.id);assert!(!l.observe(2,&q,None));
    let q=l.probe(122).unwrap();assert_eq!(q.bay.id,b.id);
    assert!(l.observe(122,&q,Some(&seed(&q,122,p(40,10),100))));
    assert!(low(&mut l,301,0));
    let q=l.probe(422).unwrap();assert_eq!(q.bay.id,b.id);
    assert!(l.observe(422,&q,Some(&review(&q,422,p(40,10),100))));
    assert!(low(&mut l,601,0));
    assert!(!l.depleted(601)); // the second bay is not proved depleted
}
#[test]fn new_incarnation_or_relocated_bay_drops_old_history(){
    let(mut l,mut a)=seeded();assert!(low(&mut l,301,0));assert!(low(&mut l,601,0));
    a.id.incarnation+=1;l.sync(&[a]);assert!(!l.depleted(601));assert!(l.probe(601).unwrap().context.is_none());
    let q=l.probe(601).unwrap();assert!(l.observe(601,&q,Some(&seed(&q,601,p(10,10),100))));
    a.cell=p(13,10).cell;l.sync(&[a]);assert_eq!(l.status(601)[0].1,OreStatus::Unknown);
}
#[test]fn failed_reseed_resumes_exact_review_instead_of_forgetting_depletion(){
    let(mut l,_)=seeded();for now in (301..=3301).step_by(300){assert!(low(&mut l,now,0));}
    let q=l.probe(3601).unwrap();assert!(q.context.is_none());assert!(!l.observe(3601,&q,None));
    let q=l.probe(3721).unwrap();assert_eq!(q.context,Some((106,5)));
    assert!(l.observe(3721,&q,Some(&review(&q,3721,p(10,10),0))));assert!(l.depleted(3721));
}
#[test]fn excessive_bays_remain_unknown_and_are_not_declared_depleted(){
    let mut l=OreLedger::default();let rows=(0..12).map(|n|bay(n+1,10+n as u16*10)).collect::<Vec<_>>();
    l.sync(&rows);assert_eq!(l.status(1).len(),12);assert!(!l.depleted(1));
}
#[test]fn current_sight_is_exact_bounded_and_does_not_refresh_from_read(){
    let mut c=Coverage::default();c.observe(1,&[p(10,10),p(10,10)]);
    assert_eq!(c.recent(1),vec![p(10,10)]);assert!(lg::near(&c.recent(1),p(12,11)));
    assert!(!c.recent(1).contains(&p(12,11)));assert!(c.recent(902).is_empty());
    for tick in 2..=9{let points=(0..48).map(|x|p(x,tick as u16)).collect::<Vec<_>>();c.observe(tick,&points);}
    assert_eq!(c.recent(9).len(),256);
}
#[test]fn coordinate_coverage_expires_and_future_reads_are_not_current(){
    let mut c=Coverage::default();c.observe(100,&[p(7,7)]);
    assert!(c.recent(99).is_empty());assert_eq!(c.recent(1000),vec![p(7,7)]);
    assert!(c.recent(1001).is_empty());
}

fn fixture(now:Tick,actor_hp:u16)->HostSnapshot{
    let assets=[asset(1,Role::Yard,p(10,10)),asset(2,Role::Building(Item::Power),p(11,10)),
        asset(3,Role::Building(Item::Barracks),p(11,11)),bay(4,12),asset(5,Role::Building(Item::Weapons),p(12,11)),
        asset(6,Role::Truck,p(14,10))].to_vec();
    let actor=Fighter{id:id(20),ty:220,at:p(40,10),domain:TargetDomain::Land,hp:actor_hp,cost:1200,idle:true,attacking:false};
    let home=Core{id:id(1),ty:101,at:p(10,10),role:Role::Yard};
    let mut own_types=assets.iter().map(|a|(a.id,a.ty)).collect::<Vec<_>>();own_types.push((actor.id,actor.ty));
    let auth=Authority{epoch:1,allowed:own_types.iter().flat_map(|(id,_)|[(*id,Domain::Forces),(*id,Domain::Production)]).collect()};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:now,revision:now,host_generation:Fact::Unknown},
        own_handles:own_types.iter().map(|(a,_)|a.native).collect(),own_types,own_pages:1,auxiliary:AuxiliaryLines::default(),
        native_land:None,defense:Default::default(),aux_production:Default::default(),autonomous:true,power:Some(100),
        now,auth,assets,offers:vec![],cash:8000,line:Line::Empty,site:None,front:None,district:None};
    f.aux_production.theater=Some(t::Frame{at:now,contacts_complete:true,fighters_complete:true,
        cores:vec![home],fighters:vec![actor],..Default::default()});
    f.aux_production.campaign=Some(campaign::Frame{at:now,complete:true,sightings:vec![]});
    f.aux_production.long_game=Some(Frame{at:now,regroup:Some(Regroup{at:now,actor,home,post:p(36,10)}),..Default::default()});
    f
}
fn g(f:&HostSnapshot)->&Frame{f.aux_production.long_game.as_ref().unwrap()}
fn t(f:&HostSnapshot)->&t::Frame{f.aux_production.theater.as_ref().unwrap()}
fn tm(f:&mut HostSnapshot)->&mut t::Frame{f.aux_production.theater.as_mut().unwrap()}
fn gm(f:&mut HostSnapshot)->&mut Frame{f.aux_production.long_game.as_mut().unwrap()}
fn tick(f:&mut HostSnapshot,now:Tick){
    f.now=now;f.stamp.tick=now;f.stamp.revision=now;tm(f).at=now;
    f.aux_production.campaign.as_mut().unwrap().at=now;gm(f).at=now;
    if let Some(q)=gm(f).regroup.as_mut(){q.at=now;}
}
fn contact(n:i64,at:Post)->Sight{
    Sight{contact:Contact{id:n,ty:n+1000,at,hp:600,domain:TargetDomain::Land,building:true},owner:99,kind:Kind::Production}
}
fn visible(f:&mut HostSnapshot,s:Vec<Sight>,complete:bool){
    tm(f).contacts=s.iter().map(|s|s.contact).collect();tm(f).contacts_complete=complete;
    let c=f.aux_production.campaign.as_mut().unwrap();c.sightings=s;c.complete=complete;
}
#[derive(Default)]struct Sink(Vec<Order>);
impl CommandSink<Order> for Sink{fn submit(&mut self,_:ActorId,o:&Order)->bool{self.0.push(*o);true}}
fn rally_fixture()->(HostSnapshot,Runtime,Sink){
    let mut f=fixture(1,1000);let q=g(&f).regroup.unwrap();gm(&mut f).regroup=None;
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,301);gm(&mut f).regroup=Some(Regroup{at:301,..q});(f,r,s)
}

#[test]fn regroup_requires_current_complete_and_ordinary_idle_safe_actor(){
    let f=fixture(1,1000);let q=g(&f).regroup.unwrap();assert!(q.admits(t(&f)));
    let mut f=fixture(1,1000);tm(&mut f).contacts_complete=false;assert!(!q.admits(t(&f)));
    let mut f=fixture(1,1000);tm(&mut f).fighters_complete=false;assert!(!q.admits(t(&f)));
    let mut f=fixture(1,1000);tm(&mut f).fighters[0].idle=false;assert!(!q.admits(t(&f)));
    let mut f=fixture(1,1000);tm(&mut f).fighters[0].domain=TargetDomain::Sea;assert!(!q.admits(t(&f)));
    assert!(!(Regroup{post:p(35,10),..q}).admits(t(&fixture(1,1000))));
    assert!(!(Regroup{post:p(42,10),..q}).admits(t(&fixture(1,1000))));
}
#[test]fn regroup_never_strips_any_current_core_reserve(){
    let mut f=fixture(1,1000);let q=g(&f).regroup.unwrap();
    tm(&mut f).cores.push(Core{id:id(9),ty:109,at:p(41,10),role:Role::Building(Item::Weapons)});
    assert!(!q.admits(t(&f)));
}
#[test]fn contact_near_actor_home_or_post_refuses_regroup(){
    for at in [p(42,10),p(11,10),p(34,20)]{
        let mut f=fixture(1,1000);let q=g(&f).regroup.unwrap();visible(&mut f,vec![contact(91,at)],true);assert!(!q.admits(t(&f)));
    }
}
#[test]fn runtime_rally_leg_then_exact_later_arrival(){
    let (mut f,mut r,mut s)=rally_fixture();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(r.long_game_posture(301),Posture::Rally);
    assert!(s.0.iter().any(|o|matches!(o,Order::Regroup{..})));assert_eq!(r.long_game_priority(),vec![id(20)]);
    // A same-tick duplicate cannot submit or prove effect.
    r.advance(&f,&mut s);assert_eq!(s.0.len(),1);
    tick(&mut f,331);gm(&mut f).regroup=None;tm(&mut f).fighters[0].at=p(36,10);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.long_game_priority().is_empty());
    assert_eq!(r.long_game_regroup_outcomes().last().unwrap().result,lg::RegroupResult::Arrived);
}
#[test]fn runtime_regroup_missing_or_wrong_identity_is_not_success(){
    let (mut f,mut r,mut s)=rally_fixture();r.advance(&f,&mut s);
    tick(&mut f,331);gm(&mut f).regroup=None;tm(&mut f).fighters[0].at=p(36,10);
    tm(&mut f).fighters[0].id.incarnation+=1;f.own_types.retain(|(a,_)|*a!=id(20));
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(r.long_game_priority().is_empty());
    assert_eq!(r.long_game_regroup_outcomes().last().unwrap().result,lg::RegroupResult::AuthorityOrIdentityLost);
}
#[test]fn partial_reconciliation_and_timeout_no_false_arrival(){
    let (mut f,mut r,mut s)=rally_fixture();r.advance(&f,&mut s);
    tick(&mut f,331);gm(&mut f).regroup=None;tm(&mut f).fighters.clear();tm(&mut f).fighters_complete=false;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.long_game_priority(),vec![id(20)]);
    tick(&mut f,541);assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(r.long_game_priority().is_empty());
    assert_eq!(r.long_game_regroup_outcomes().last().unwrap().result,lg::RegroupResult::TimedOutUnknown);
}
#[test]fn runtime_denies_non_delegated_actor_and_stale_quote(){
    for bad in 0..2{
        let (mut f,mut r,mut s)=rally_fixture();
        if bad==0{f.auth.allowed.remove(&(id(20),Domain::Forces));}else{gm(&mut f).regroup.as_mut().unwrap().at=0;}
        r.advance(&f,&mut s);
        assert!(!s.0.iter().any(|o|matches!(o,Order::Regroup{..})));
    }
}
#[test]fn no_regroup_under_base_alarm(){
    let mut f=fixture(1,1000);visible(&mut f,vec![contact(90,p(13,10))],true);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(r.long_game_posture(1),Posture::Recovery);assert!(!s.0.iter().any(|o|matches!(o,Order::Regroup{..})));
}
#[test]fn exact_origin_rechecked_by_shared_sight_then_revisit_not_victory(){
    let mut f=fixture(1,1000);gm(&mut f).regroup=None;let e=contact(90,p(100,10));visible(&mut f,vec![e],true);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,301);visible(&mut f,vec![],true);gm(&mut f).sight=vec![e.contact.at];r.advance(&f,&mut s);
    assert_eq!(r.campaign_regions().get(&(4,0)).unwrap().hostile_assets,0);
    assert!(r.campaign_recon_sites(301).is_empty());
    assert!(r.campaign_recon_sites(1501).contains(&e.contact.at));
    assert_eq!(r.campaign_directive(1501).unwrap().mode,Mode::Hold);
    tick(&mut f,1531);gm(&mut f).sight.clear();visible(&mut f,vec![e],true);r.advance(&f,&mut s);
    assert_eq!(r.campaign_regions().get(&(4,0)).unwrap().hostile_assets,1);
}
#[test]fn shared_sight_without_complete_contact_list_does_not_clear_memory(){
    let mut f=fixture(1,1000);gm(&mut f).regroup=None;let e=contact(90,p(100,10));visible(&mut f,vec![e],true);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,301);visible(&mut f,vec![],false);gm(&mut f).sight=vec![e.contact.at];r.advance(&f,&mut s);
    assert_eq!(r.campaign_regions().get(&(4,0)).unwrap().hostile_assets,1);
}
#[test]fn rehang_only_restores_coordinate_coverage_not_regroup_lease(){
    let (mut f,mut r,mut s)=rally_fixture();gm(&mut f).sight=vec![p(50,50)];
    r.advance(&f,&mut s);assert_eq!(r.long_game_priority(),vec![id(20)]);
    let old=r.suspend_production();let mut next=Runtime::new(331,2,2);next.restore_production(old);
    assert_eq!(next.long_game_recent(331),vec![p(50,50)]);assert!(next.long_game_priority().is_empty());
    assert!(next.long_game_ore_status(331).is_empty());
}
#[test]fn stale_m19_frame_does_not_refresh_coverage(){
    let mut f=fixture(1,1000);gm(&mut f).at=0;gm(&mut f).sight=vec![p(50,50)];
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert!(r.long_game_recent(1).is_empty());
}

fn depleted_runtime()->(HostSnapshot,Runtime,Sink){
    let mut f=fixture(1,1000);gm(&mut f).regroup=None;
    for a in [bay(9,70),Asset{ty:106,..asset(10,Role::Truck,p(72,10))}]{
        f.assets.push(a);f.own_handles.push(a.id.native);f.own_types.push((a.id,a.ty));
        f.auth.allowed.insert((a.id,Domain::Forces));f.auth.allowed.insert((a.id,Domain::Production));
    }
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    for now in [1,31,301,331,601,631]{
        tick(&mut f,now);
        let q=r.long_game_ore_probe(&f.assets,now).unwrap();
        let center=if q.bay.id==id(4){p(12,10)}else{p(70,10)};
        let panel=if q.context.is_none(){seed(&q,now,center,100)}else{review(&q,now,center,0)};
        gm(&mut f).ore=Some(panel);gm(&mut f).ore_probe=Some(q);r.advance(&f,&mut s);
    }
    assert!(r.long_game_ore_pressure(631));(f,r,s)
}
fn miner_district()->District{
    District{vehicle:Line::Empty,roster:Some(Roster{infantry:Line::Empty,reserve:Some(1400),mobile:vec![],choices:vec![],
        matchup:None,held_tiers:None,native_products:vec![]}),truck:Some((106,1400)),fields:BTreeMap::new(),working:vec![],ore:None,bay_waiting:None}
}
#[test]fn measured_panel_pressure_restrains_optional_truck_but_not_last_miner(){
    let(mut f,mut r,mut s)=depleted_runtime();tick(&mut f,661);gm(&mut f).ore_probe=None;gm(&mut f).ore=None;
    f.district=Some(miner_district());r.advance(&f,&mut s);
    assert!(!s.0.iter().any(|o|matches!(o,Order::Train(_,Product::Miner))));
    tick(&mut f,691);f.assets.retain(|a|a.role!=Role::Truck);f.own_handles.retain(|n|*n!=6&&*n!=10);
    f.own_types.retain(|(a,_)|*a!=id(6)&&*a!=id(10));r.advance(&f,&mut s);
    assert!(s.0.iter().any(|o|matches!(o,Order::Train(106,Product::Miner))));
}
#[test]fn fresh_positive_stock_overrides_local_panel_pressure(){
    let(mut f,mut r,mut s)=depleted_runtime();tick(&mut f,661);gm(&mut f).ore_probe=None;gm(&mut f).ore=None;
    let mut d=miner_district();
    d.ore=Some(skylyn::ra2::runtime::service::OreEvidence{at:661,bays:vec![id(4),id(9)],lower_stock:32,mean_distance:10,complete:false});
    f.district=Some(d);r.advance(&f,&mut s);
    assert!(s.0.iter().any(|o|matches!(o,Order::Train(106,Product::Miner))));
}

#[test]fn newly_added_bay_cannot_seed_over_existing_panel(){
    let(mut l,a)=seeded();let b=bay(5,11);l.sync(&[a,b]);
    let q=l.probe(2).unwrap();assert_eq!(q.bay.id,b.id);assert_eq!(q.excluded.len(),8);
    let overlapping=seed(&q,2,p(11,10),100);
    assert!(!l.observe(2,&q,Some(&overlapping)));assert_eq!(l.status(2)[1].1,OreStatus::Unknown);
}
