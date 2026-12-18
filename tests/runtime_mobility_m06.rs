//! Mock sink contracts: only later explicit frames provide effect evidence.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Offer,Order,Report,Role,Runtime,
        mobility::{self as m,Action,Choice,Contact,Frame,Intent,Kind,Native,Pad,RegionalOre,TargetDomain,Unit},
        front::{self,rotation::Post,tactical::{Incoming,Mission,NativeIntent,Pair,Ring,Slice,Victim}}}}};

fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn c(n:i64,x:u16,y:u16)->Contact{Contact{id:n,ty:900+n,at:p(x,y),hp:300,domain:TargetDomain::Sea,building:false}}
fn pad()->Pad{Pad{id:id(7),ty:7,at:p(4,4)}}
fn anchor()->Pad{Pad{id:id(8),ty:8,at:p(22,10)}}
fn native()->Native{Native{intent:Intent::Idle,target:0,destination:0,landed:true,ammo:0,capacity:0,
    ready:true,hp:100,passengers:0,zone:3}}
fn unit(n:i64,kind:Kind,from:Post,action:Action)->Unit{
    let mut u=Unit{id:id(n),ty:70,at:from,kind,native:native(),pad:None,
        cargo_complete:false,cargo:vec![],choices:vec![Choice{action,utility:100}]};
    if kind==Kind::Sortie{u.native.capacity=2;u.native.ammo=2;u.pad=Some(pad());}
    if kind==Kind::Ferry{u.native.passengers=2;u.cargo_complete=true;u.cargo=vec![(81,81),(82,82)];}
    u
}
fn frame(units:Vec<Unit>,contacts:Vec<Contact>)->HostSnapshot{
    let assets:Vec<_>=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck,Role::Building(Item::Aircraft),Role::Yard]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+1,role,
            cell:if i==6{pad().at.cell}else if i==7{p(22,14).cell}else{p(1,10).cell},ready:true,radar:false}).collect();
    let own_handles=assets.iter().map(|a|a.id.native).chain(units.iter().map(|u|u.id.native)).collect();
    let own_types=assets.iter().map(|a|(a.id,a.ty)).chain(units.iter().map(|u|(u.id,u.ty))).collect();
    let auth=Authority{epoch:1,allowed:assets.iter().map(|a|(a.id,Domain::Production))
        .chain(units.iter().map(|u|(u.id,Domain::Forces))).collect()};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles,own_pages:1,own_types,auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),autonomous:true,power:Some(100),now:1,auth,assets,offers:vec![],cash:0,
        line:Line::Empty,site:None,district:None,front:None};
    f.aux_production.operations=Some(Frame{observed_at:1,complete:true,contacts,units});f
}
fn op(f:&mut HostSnapshot)->&mut Frame{f.aux_production.operations.as_mut().unwrap()}
fn u(f:&mut HostSnapshot)->&mut Unit{&mut op(f).units[0]}
fn tick(f:&mut HostSnapshot,delta:u64){f.now+=delta;f.stamp.tick=f.now;let now=f.now;op(f).observed_at=now;}
#[derive(Default)]
struct Sink{orders:Vec<(ActorId,Order)>,reject:bool}
impl CommandSink<Order> for Sink{fn submit(&mut self,id:ActorId,action:&Order)->bool{
    self.orders.push((id,*action));!self.reject
}}
fn fire_frame()->HostSnapshot{let c=c(91,10,10);frame(vec![unit(20,Kind::Sea,p(8,10),Action::Fire{target:c})],vec![c])}
fn sail_frame()->HostSnapshot{let c=c(91,20,10);frame(vec![unit(20,Kind::Sea,p(8,10),Action::Sail{target:c,post:p(12,10)})],vec![c])}
fn launch_frame()->HostSnapshot{let mut c=c(91,22,10);c.domain=TargetDomain::Land;c.building=true;
    frame(vec![unit(20,Kind::Sortie,pad().at,Action::Launch{target:c,pad:pad()})],vec![c])}
fn ferry_frame()->HostSnapshot{frame(vec![unit(20,Kind::Ferry,p(8,10),Action::Ferry{anchor:anchor(),post:p(12,10)})],vec![])}

#[test]
fn fresh_surface_attack_submits_only_once_per_frame(){
    let f=fire_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert_eq!(r.mobility_priority(),vec![id(20)]);
}
#[test]
fn no_attack_from_stale_frame_or_invisible_contact(){
    let mut f=fire_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    tick(&mut f,1);op(&mut f).observed_at=1;r.advance(&f,&mut s);
    tick(&mut f,1);op(&mut f).contacts.clear();r.advance(&f,&mut s);
    assert!(s.orders.is_empty());
}
#[test]
fn partial_sight_allows_positive_fire_not_speculative_sailing(){
    let mut f=sail_frame();op(&mut f).complete=false;let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
    let mut f=fire_frame();op(&mut f).complete=false;tick(&mut f,1);r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);
}
#[test]
fn surface_move_leg_reconciles_exact_arrival(){
    let mut f=sail_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).at=p(12,10);u(&mut f).choices.clear();
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.mobility_priority().is_empty());
}
#[test]
fn unrelated_native_destination_does_not_confirm_leg(){
    let mut f=sail_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Move;u(&mut f).native.destination=p(13,10).cell.0;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(s.orders.len(),1);
}
#[test]
fn sortie_requires_full_ammo_fresh_pad_and_complete_scan(){
    let mut f=launch_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    u(&mut f).native.ammo=1;r.advance(&f,&mut s);tick(&mut f,1);
    u(&mut f).native.ammo=2;u(&mut f).pad=None;r.advance(&f,&mut s);tick(&mut f,1);
    u(&mut f).pad=Some(pad());op(&mut f).complete=false;r.advance(&f,&mut s);tick(&mut f,1);
    op(&mut f).complete=true;r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
}
#[test]
fn sortie_holds_actor_until_observed_recovery_and_rearm(){
    let mut f=launch_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Attack;u(&mut f).native.target=91;
    u(&mut f).native.landed=false;u(&mut f).native.ammo=1;u(&mut f).pad=None;
    r.advance(&f,&mut s);tick(&mut f,60);u(&mut f).native.intent=Intent::Return;u(&mut f).native.target=0;
    u(&mut f).native.ammo=0;r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Idle;u(&mut f).native.landed=true;
    u(&mut f).pad=Some(pad());r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
    assert_eq!(r.mobility_priority(),vec![id(20)]);
    tick(&mut f,60);u(&mut f).native.ammo=2;
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.mobility_priority().is_empty());
    tick(&mut f,60);r.advance(&f,&mut s);assert_eq!(s.orders.len(),2);
}
#[test]
fn untouched_loaded_aircraft_is_not_a_completed_sortie(){
    let mut f=launch_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    assert_eq!(r.mobility_priority(),vec![id(20)]);assert_eq!(s.orders.len(),1);
}
#[test]
fn unsupported_air_target_is_not_guessed_ground_target(){
    let mut f=launch_frame();let mut x=op(&mut f).contacts[0];x.domain=TargetDomain::Air;
    op(&mut f).contacts[0]=x;u(&mut f).choices[0].action=Action::Launch{target:x,pad:pad()};
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]
fn ferry_requires_exact_positive_cargo(){
    let mut f=ferry_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    u(&mut f).cargo.pop();r.advance(&f,&mut s);tick(&mut f,1);u(&mut f).cargo.push((82,82));
    u(&mut f).cargo_complete=false;r.advance(&f,&mut s);tick(&mut f,1);u(&mut f).cargo_complete=true;
    r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
}
#[test]
fn ferry_releases_leg_not_cargo_and_preserves_anchor(){
    let mut f=ferry_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).at=p(12,10);u(&mut f).choices.clear();r.advance(&f,&mut s);
    assert_eq!(r.mobility_ferry_goals(),vec![(id(20),anchor())]);
    assert_eq!(u(&mut f).native.passengers,2);
    tick(&mut f,60);u(&mut f).choices.push(Choice{action:Action::Ferry{anchor:anchor(),post:p(16,10)},utility:100});
    r.advance(&f,&mut s);assert_eq!(s.orders.len(),2);
}
#[test]
fn changed_cargo_does_not_confirm_ferry_leg(){
    let mut f=ferry_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).at=p(12,10);u(&mut f).cargo[0]=(83,83);u(&mut f).choices.clear();
    r.advance(&f,&mut s);assert!(r.mobility_priority().is_empty());
    assert!(r.mobility_ferry_goals().is_empty());assert_eq!(s.orders.len(),1);
}
#[test]
fn revoked_actor_or_non_autonomous_seat_cannot_send(){
    let mut f=fire_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    f.auth.allowed.remove(&(id(20),Domain::Forces));r.advance(&f,&mut s);
    tick(&mut f,1);f.auth.allowed.insert((id(20),Domain::Forces));f.autonomous=false;
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]
fn native_refusal_cools_down_without_completion(){
    let mut f=fire_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink{reject:true,..Default::default()};
    r.advance(&f,&mut s);tick(&mut f,20);r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert!(r.mobility_priority().is_empty());
}
#[test]
fn only_one_tactical_writer_attempt_with_ground_response(){
    let mut f=fire_frame();let goal=front::Contact{target:92,ty:192,hp:200,cell:p(10,10).cell,xy:(10,10),building:false};
    let victim=Victim{contact:goal,ty:192};
    let a=front::Unit{id:id(21),ty:71,xy:(8,10),cell:p(8,10).cell,idle:true,firing:false,target:None,
        hp:1000,interruptible:true,posts:vec![],native:Some(NativeIntent{mission:Mission::Idle,target:0,
        destination:0,weapon_ready:Some(true),target_in_range:None,can_fire:None}),
        tactical:Some(Slice{observed_at:1,origin:p(8,10).cell,single_weapon:true,hazards_complete:true,
        pairs:vec![Pair{victim,hp:200,answer:Some(Ring{minimum:0,maximum:6*256,volley:40_000,rate90:40_000}),
        incoming:Incoming::None,shooting_me:false}],extra_threats:vec![],posts:vec![]})};
    f.own_handles.push(21);f.own_types.push((id(21),71));f.auth.allowed.insert((id(21),Domain::Forces));
    f.front=Some(front::Front{points:vec![],units:vec![a],bases:vec![(1,10)],contacts:vec![goal],complete:true,scout_seen:vec![]});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert!(matches!(s.orders[0].1,Order::Mobility{..}));
}
#[test]
fn regional_quote_needs_current_own_foothold_miners_and_stock(){
    let mut f=fire_frame();f.assets.push(Asset{id:id(9),ty:9,role:Role::Truck,cell:p(20,10).cell,ready:true,radar:false});
    f.auth.allowed.insert((id(6),Domain::Forces));f.auth.allowed.insert((id(9),Domain::Forces));
    f.offers.push(Offer{item:Item::Refinery,product:400,cost:2000,power:0});
    let mut q=RegionalOre{at:1,yard:id(8),yard_ty:8,product:400,site:p(20,10).cell,
        miners:vec![id(6),id(9)],bays:vec![id(4)],lower_stock:55,complete:true};
    assert!(q.valid(&f));q.lower_stock=54;assert!(!q.valid(&f));q.lower_stock=55;
    q.miners=vec![id(6),id(6)];assert!(!q.valid(&f));q.miners=vec![id(6),id(9)];
    tick(&mut f,1);assert!(!q.valid(&f));
}
#[test]
fn danger_segment_checks_interior_not_only_endpoints(){
    assert!(m::intersects(p(0,0),p(12,0),p(6,1),2));
    assert!(!m::intersects(p(0,0),p(12,0),p(6,3),2));
    assert!(m::intersects(p(0,0),p(0,0),p(1,1),2));
}

#[test]
fn financed_regional_refinery_queues_at_foothold_and_preserves_paid_anchor(){
    use skylyn::ra2::runtime::{service::District,reinforce::{Roster,Candidate,Product}};
    let mut f=frame(vec![],vec![]);
    f.assets.iter_mut().find(|a|a.id==id(8)).unwrap().cell=p(40,14).cell;
    f.assets.iter_mut().find(|a|a.id==id(6)).unwrap().cell=p(39,10).cell;
    f.assets.push(Asset{id:id(9),ty:9,role:Role::Truck,cell:p(41,10).cell,ready:true,radar:false});
    f.own_types.push((id(9),9));f.own_handles.push(9);
    // Keep the original bay's third miner capacity gate: two at the
    // separated new region, one at the original bay.
    f.assets.push(Asset{id:id(10),ty:10,role:Role::Truck,cell:p(2,10).cell,ready:true,radar:false});
    f.own_types.push((id(10),10));f.own_handles.push(10);
    f.auth.allowed.insert((id(6),Domain::Forces));f.auth.allowed.insert((id(9),Domain::Forces));
    f.front=Some(front::Front{points:vec![],units:vec![],bases:vec![(1,10),(40,14)],contacts:vec![],
        complete:true,scout_seen:vec![]});
    f.cash=10_000;f.offers.push(Offer{item:Item::Refinery,product:400,cost:2000,power:-50});
    let mobile:Vec<_>=(30..34).map(|n|(id(n),70,Product::Armor)).collect();
    for &(a,t,_) in &mobile{f.own_types.push((a,t));f.own_handles.push(a.native);}
    f.district=Some(District{vehicle:Line::Contested,truck:None,fields:Default::default(),
        working:vec![],ore:None,bay_waiting:None,roster:Some(Roster{infantry:Line::Contested,
        reserve:Some(500),mobile,choices:vec![Candidate{kind:Product::Armor,ty:70,cost:900,range:1000}],
        matchup:None,held_tiers:None,native_products:vec![]})});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
    tick(&mut f,300);
    f.aux_production.regional=Some(RegionalOre{at:f.now,yard:id(8),yard_ty:8,product:400,site:p(40,10).cell,
        miners:vec![id(6),id(9)],bays:vec![id(4)],lower_stock:55,complete:true});
    r.advance(&f,&mut s);assert_eq!(s.orders,vec![(id(8),Order::Queue(400))]);
    tick(&mut f,15);f.line=Line::Busy(400);r.advance(&f,&mut s);
    tick(&mut f,15);f.line=Line::Ready(400);f.site=Some(p(40,10).cell);r.advance(&f,&mut s);
    assert_eq!(s.orders,vec![(id(8),Order::Queue(400)),(id(8),Order::Place(400,p(40,10).cell))]);
}
