//! M10 contract fixtures: same-house recovery; mock writes are not native effects.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
        specialist::*,mobility::Pad,front::rotation::Post}}};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn who(n:i64)->Identity{Identity{id:id(n),ty:100+n}}
fn anchor()->Pad{Pad{id:id(8),ty:8,at:p(22,10)}}
fn infantry(k:Kind)->Actor{Actor{who:who(20),at:p(8,10),kind:k,intent:Intent::Idle,target:0,destination:0,hp:100}}
fn carrier()->Carrier{Carrier{who:who(21),at:p(9,10),idle:true,hp:100,count:0,space:10,passenger:None,landing:true}}
fn frame(a:Actor,c:Option<Carrier>,action:Action,targets:Vec<Target>)->HostSnapshot{
    let assets:Vec<_>=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck,Role::Building(Item::Aircraft),Role::Yard]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+1,role,
            cell:if i==7{p(22,14).cell}else{p(1,10).cell},ready:true,radar:false}).collect();
    let people=[Some(a.who),c.map(|c|c.who)].into_iter().flatten().collect::<Vec<_>>();
    let own_handles=assets.iter().map(|a|a.id.native).chain(people.iter().map(|a|a.id.native)).collect();
    let own_types=assets.iter().map(|a|(a.id,a.ty)).chain(people.iter().map(|a|(a.id,a.ty))).collect();
    let auth=Authority{epoch:1,allowed:assets.iter().map(|a|(a.id,Domain::Production))
        .chain(people.iter().map(|a|(a.id,Domain::Forces))).collect()};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles,own_pages:1,own_types,auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),autonomous:true,power:Some(100),now:1,auth,assets,offers:vec![],cash:0,
        line:Line::Empty,site:None,district:None,front:None};
    f.aux_production.specialists=Some(Frame{groups:Default::default(),at:1,complete:true,actors:vec![a],carriers:c.into_iter().collect(),
        targets,choices:vec![Choice{who:a.who,at:a.at,action,utility:500}]});f
}
fn sf(f:&mut HostSnapshot)->&mut Frame{f.aux_production.specialists.as_mut().unwrap()}
fn tick(f:&mut HostSnapshot,d:u64){f.now+=d;f.stamp.tick=f.now;let now=f.now;sf(f).at=now;}
fn actor_away(f:&mut HostSnapshot){
    f.own_handles.retain(|&raw|raw!=20);f.own_types.retain(|(a,_)|a.native!=20);
    f.auth.allowed.remove(&(id(20),Domain::Forces));sf(f).actors.clear();
}
fn board_frame()->HostSnapshot{frame(infantry(Kind::Infantry),Some(carrier()),Action::Board{carrier:who(21),anchor:anchor()},vec![])}
fn target(k:TargetKind)->Target{Target{raw:91,ty:191,owner:2,at:p(9,10),hp:200,strength:400,kind:k,own:None}}
fn capture_frame()->HostSnapshot{let t=target(TargetKind::Capture);frame(infantry(Kind::Engineer),None,Action::Capture{target:t},vec![t])}
fn spy_frame()->HostSnapshot{let t=target(TargetKind::Spy);frame(infantry(Kind::Spy),None,Action::Infiltrate{target:t},vec![t])}
fn repair_frame()->HostSnapshot{
    let mut t=target(TargetKind::Repair);t.own=Some(id(91));t.owner=1;
    let mut f=frame(infantry(Kind::Engineer),None,Action::Repair{target:t},vec![t]);
    f.own_handles.push(91);f.own_types.push((id(91),t.ty));f
}
fn rt()->Runtime{let mut r=Runtime::new(1,1,1);r.set_transport_events(true);r.set_spy_events(true);r}
#[derive(Default)]struct Sink{orders:Vec<(ActorId,Order)>,reject:bool}
impl CommandSink<Order> for Sink{fn submit(&mut self,id:ActorId,action:&Order)->bool{self.orders.push((id,*action));!self.reject}}
fn ev(at:u64,k:Transfer)->TransferEvent{TransferEvent{at,kind:k,passenger:20,carrier:21,space:1,garrison:false}}
fn boarded(f:&mut HostSnapshot){
    actor_away(f);let frame=sf(f);frame.choices.clear();frame.carriers[0].count=1;frame.carriers[0].space=9;
    frame.carriers[0].passenger=Some(who(20));
}
fn complete_board(f:&mut HostSnapshot,r:&mut Runtime,s:&mut Sink){
    assert_eq!(r.advance(f,s),Report::Submitted);tick(f,120);assert!(r.transport_event(ev(f.now-1,Transfer::Entered)));
    boarded(f);assert_eq!(r.advance(f,s),Report::Observed);assert!(r.specialist_trip().is_some());
}
fn unload_frame(f:&mut HostSnapshot){
    tick(f,120);let c=&mut sf(f).carriers[0];c.at=anchor().at;
    sf(f).choices=vec![Choice{who:who(21),at:anchor().at,action:Action::Unload{passenger:who(20),anchor:anchor()},utility:2000}];
}
fn returned(f:&mut HostSnapshot,new_id:bool){
    let mut a=infantry(Kind::Infantry);a.at=p(23,10);if new_id{a.who.id.incarnation=999;}
    f.own_handles.push(20);f.own_types.push((a.who.id,a.who.ty));f.auth.allowed.insert((a.who.id,Domain::Forces));
    let frame=sf(f);frame.choices.clear();frame.actors.push(a);
    frame.carriers[0].count=0;frame.carriers[0].space=10;frame.carriers[0].passenger=None;
}
fn fresh(mut a:ActorId)->ActorId{a.session=2;a.incarnation+=1000;a}
fn rehome(f:&mut HostSnapshot){
    for a in &mut f.assets{a.id=fresh(a.id);}
    for (a,_) in &mut f.own_types{*a=fresh(*a);}
    f.auth.allowed=f.auth.allowed.iter().map(|(a,d)|(fresh(*a),*d)).collect();f.auth.epoch=2;
    if let Some(v)=&mut f.aux_production.specialists{
        for a in &mut v.actors{a.who.id=fresh(a.who.id);}
        for c in &mut v.carriers{c.who.id=fresh(c.who.id);} // limbo passenger retains old ID as evidence
        for t in &mut v.targets{t.own=t.own.map(fresh);}
        v.choices.clear();v.complete=false;
    }
}
fn revive(r:&mut Runtime,f:&mut HostSnapshot)->Runtime{
    let state=r.suspend_production();rehome(f);let mut n=Runtime::new(f.now,2,2);n.restore_production(state);n
}
#[test]fn restored_capture_requires_exact_positive_owned_target_on_observation_only_frame(){
    let mut f=capture_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    actor_away(&mut f);tick(&mut f,120);let mut n=revive(&mut r,&mut f);
    assert!(n.specialist_observation_due());assert_eq!(n.specialist_blocked(),[20]);
    let mut t=target(TargetKind::Capture);t.owner=1;t.own=Some(fresh(id(91)));
    f.own_handles.push(91);f.own_types.push((t.own.unwrap(),t.ty));
    let mut wrong=t;wrong.at=p(10,10);sf(&mut f).targets=vec![wrong];
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    tick(&mut f,1);sf(&mut f).targets=vec![t];assert_eq!(n.advance(&f,&mut s),Report::Observed);
    assert!(n.specialist_blocked().is_empty());assert_eq!(s.orders.len(),1);
}
#[test]fn restored_repair_requires_retained_exact_mission_and_current_full_health(){
    let mut f=repair_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);sf(&mut f).actors[0].intent=Intent::Capture;sf(&mut f).actors[0].target=91;
    r.advance(&f,&mut s);actor_away(&mut f);tick(&mut f,1);
    let mut n=revive(&mut r,&mut f);sf(&mut f).targets[0].hp=399;
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    tick(&mut f,1);sf(&mut f).targets[0].hp=400;
    assert_eq!(n.advance(&f,&mut s),Report::Observed);assert_eq!(s.orders.len(),1);
}
#[test]fn restored_repair_without_mission_does_not_credit_healed_building(){
    let mut f=repair_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);actor_away(&mut f);tick(&mut f,120);
    let mut n=revive(&mut r,&mut f);sf(&mut f).targets[0].hp=400;
    assert_ne!(n.advance(&f,&mut s),Report::Observed);assert_eq!(n.specialist_blocked(),[20]);
}
#[test]fn suspended_spy_accepts_only_exact_bounded_native_event_then_absence(){
    let mut f=spy_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);let mut state=r.suspend_production();
    assert!(!state.spy_event(2,92,20));assert!(!state.spy_event(2,91,21));
    assert!(!state.spy_event(0,91,20));assert!(!state.spy_event(1202,91,20));
    assert!(state.spy_event(2,91,20));
    tick(&mut f,120);rehome(&mut f);let mut n=Runtime::new(f.now,2,2);n.restore_production(state);
    assert_ne!(n.advance(&f,&mut s),Report::Observed);tick(&mut f,1);actor_away(&mut f);
    assert_eq!(n.advance(&f,&mut s),Report::Observed);assert_eq!(s.orders.len(),1);
}
#[test]fn suspended_board_requires_exact_event_manifest_and_fresh_anchor(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);let mut state=r.suspend_production();
    assert!(!state.transport_event(ev(1202,Transfer::Entered)));assert!(!state.transport_event(ev(2,Transfer::Exited)));
    assert!(state.transport_event(ev(2,Transfer::Entered)));
    tick(&mut f,120);boarded(&mut f);rehome(&mut f);
    let mut n=Runtime::new(f.now,2,2);n.restore_production(state);
    sf(&mut f).carriers[0].passenger=Some(who(22));assert_ne!(n.advance(&f,&mut s),Report::Observed);
    tick(&mut f,1);sf(&mut f).carriers[0].passenger=Some(who(20));
    assert_eq!(n.advance(&f,&mut s),Report::Observed);
    let trip=n.specialist_trip().unwrap();assert_eq!(trip.carrier.id,fresh(id(21)));
    assert_eq!(trip.anchor.id,fresh(id(8)));assert_eq!(trip.passenger,who(20));
    assert_eq!(n.mobility_ferry_goals(),[(fresh(id(21)),trip.anchor)]);assert_eq!(s.orders.len(),1);
}
#[test]fn loaded_trip_renews_current_carrier_and_anchor_without_credit_or_old_order(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    tick(&mut f,120);let mut n=revive(&mut r,&mut f);
    sf(&mut f).carriers[0].passenger=None;
    assert_ne!(n.advance(&f,&mut s),Report::Observed);assert!(n.specialist_trip().is_none());
    assert_eq!(n.specialist_blocked(),[20,21]);
    tick(&mut f,1);sf(&mut f).carriers[0].passenger=Some(who(20));
    let a=f.assets.iter_mut().find(|a|a.id.native==8).unwrap();a.ready=false;
    n.advance(&f,&mut s);assert!(n.specialist_trip().is_none());
    tick(&mut f,1);f.assets.iter_mut().find(|a|a.id.native==8).unwrap().ready=true;
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    let trip=n.specialist_trip().unwrap();assert_eq!(trip.carrier.id,fresh(id(21)));assert_eq!(trip.anchor.id,fresh(id(8)));
    assert_eq!(s.orders.len(),1);assert!(n.specialist_blocked().is_empty());
}
#[test]fn suspended_unload_needs_exit_and_current_returned_passenger(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    unload_frame(&mut f);assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    let mut state=r.suspend_production();assert!(state.transport_event(ev(f.now+1,Transfer::Exited)));
    tick(&mut f,120);rehome(&mut f);let mut n=Runtime::new(f.now,2,2);n.restore_production(state);
    sf(&mut f).carriers[0].count=0;sf(&mut f).carriers[0].passenger=None;
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    tick(&mut f,1);
    let mut a=infantry(Kind::Infantry);a.at=p(23,10);a.who.id=fresh(a.who.id);
    f.own_handles.push(20);f.own_types.push((a.who.id,a.who.ty));f.auth.allowed.insert((a.who.id,Domain::Forces));
    sf(&mut f).actors.push(a);assert_eq!(n.advance(&f,&mut s),Report::Observed);
    assert!(n.specialist_blocked().is_empty());assert!(n.specialist_trip().is_none());assert_eq!(s.orders.len(),2);
}
fn placement(defense:bool)->HostSnapshot{
    let mut f=board_frame();f.aux_production.specialists=None;
    if defense{f.auxiliary.defense=Line::Ready(90);f.defense.ready_site=Some(CellKey(99));}
    else{f.line=Line::Ready(90);f.site=Some(CellKey(99));}
    f
}
fn restamp(f:&mut HostSnapshot,d:u64){f.now+=d;f.stamp.tick=f.now;}
fn put(f:&mut HostSnapshot,n:i64,cell:CellKey,ready:bool,role:Role){
    let id=ActorId{session:2,native:n,incarnation:n as u64+1000};
    f.own_handles.push(n);f.own_types.push((id,90));
    f.assets.push(Asset{id,ty:90,role,cell,ready,radar:false});
}
fn placement_case(defense:bool){
    let mut f=placement(defense);let mut r=rt();let mut s=Sink::default();
    r.advance(&f,&mut s);restamp(&mut f,15);r.advance(&f,&mut s);
    let expected=if defense{Order::PlaceDefense(90,CellKey(99))}else{Order::Place(90,CellKey(99))};
    assert_eq!(s.orders.iter().map(|(_,o)|*o).collect::<Vec<_>>(),[expected]);
    restamp(&mut f,15);let mut n=revive(&mut r,&mut f);
    if defense{f.auxiliary.defense=Line::Empty;}else{f.line=Line::Empty;}
    n.advance(&f,&mut s);
    let role=Role::Building(if defense{Item::Defense}else{Item::Radar});
    restamp(&mut f,15);put(&mut f,93,CellKey(95),true,role);
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    restamp(&mut f,15);put(&mut f,94,CellKey(99),false,role);
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    restamp(&mut f,15);f.assets.iter_mut().find(|a|a.id.native==94).unwrap().ready=true;
    assert_eq!(n.advance(&f,&mut s),Report::Observed);assert_eq!(s.orders.len(),1);
}
#[test]fn detached_building_place_requires_new_ready_exact_site(){placement_case(false);}
#[test]fn detached_defense_place_requires_new_ready_exact_site(){placement_case(true);}

mod hospital_movement {

use skylyn::{core::*,ra2::{CellKey,l0::{plan_policy::BuildPlanItem as Item,strategy_policy::{Director,Signals}},
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,theater::{self as t,Core,Fighter,Support,Relief},
        mobility::{Contact,TargetDomain},ability::{self as ab,Charge},expansion::{self as ex},front::rotation::Post}}};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn core(n:i64,x:u16,y:u16,role:Role)->Core{Core{id:id(n),ty:100+n,at:p(x,y),role}}
fn fighter(n:i64,x:u16,y:u16,d:TargetDomain)->Fighter{Fighter{id:id(n),ty:100+n,at:p(x,y),domain:d,hp:1000,cost:900,idle:true,attacking:false}}
fn enemy(n:i64,x:u16,y:u16,d:TargetDomain,building:bool)->Contact{Contact{id:n,ty:200+n,at:p(x,y),hp:300,domain:d,building}}
fn theater()->t::Frame{
    let donor=core(1,10,10,Role::Yard);let destination=core(2,50,10,Role::Yard);
    let threat=enemy(91,54,10,TargetDomain::Air,false);
    let fighters=vec![fighter(20,12,10,TargetDomain::Land),fighter(21,11,10,TargetDomain::Land),fighter(22,10,11,TargetDomain::Land)];
    let s=Support{actor:fighters[0],donor,destination,threat,post:p(16,10)};
    t::Frame{at:1,contacts_complete:true,fighters_complete:true,contacts:vec![threat],cores:vec![donor,destination],fighters,support:vec![s],relief:None}
}
fn snap(t:t::Frame)->HostSnapshot{
    let mut assets=t.cores.iter().map(|c|Asset{id:c.id,ty:c.ty,role:c.role,cell:c.at.cell,ready:true,radar:false}).collect::<Vec<_>>();
    assets.push(Asset{id:id(3),ty:103,role:Role::Building(Item::Refinery),cell:p(9,10).cell,ready:true,radar:false});
    assets.push(Asset{id:id(4),ty:104,role:Role::Truck,cell:p(8,10).cell,ready:true,radar:false});
    let actors=assets.iter().map(|a|(a.id,a.ty)).chain(t.fighters.iter().map(|a|(a.id,a.ty))).collect::<Vec<_>>();
    let auth=Authority{epoch:1,allowed:actors.iter().flat_map(|(id,_)|[(*id,Domain::Production),(*id,Domain::Forces),(*id,Domain::Abilities)]).collect()};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:t.at,revision:1,host_generation:Fact::Unknown},
        own_handles:actors.iter().map(|(a,_)|a.native).collect(),own_types:actors,own_pages:1,auxiliary:AuxiliaryLines::default(),
        native_land:None,defense:Default::default(),aux_production:Default::default(),autonomous:true,power:Some(100),now:t.at,
        auth,assets,offers:vec![],cash:0,line:Line::Empty,site:None,front:None,district:None};
    f.aux_production.theater=Some(t);f
}
fn tick(f:&mut HostSnapshot,now:u64){f.now=now;f.stamp.tick=now;if let Some(t)=&mut f.aux_production.theater{t.at=now;}
    if let Some(a)=&mut f.aux_production.ability{a.at=now;}}
#[derive(Default)]struct Sink(Vec<Order>);
impl CommandSink<Order> for Sink{fn submit(&mut self,_:ActorId,action:&Order)->bool{self.0.push(*action);true}}

use skylyn::ra2::runtime::{hospital as h,specialist::Identity,reinforce::{Product,Roster},service::District};
fn add(f:&mut HostSnapshot,n:i64,ty:i64,role:Role,at:Post){
    f.assets.push(Asset{id:id(n),ty,role,cell:at.cell,ready:true,radar:false});
    f.own_handles.push(n);f.own_types.push((id(n),ty));
    for d in [Domain::Production,Domain::Forces,Domain::Abilities]{f.auth.allowed.insert((id(n),d));}
}
fn rehome(f:&mut HostSnapshot,session:u64,epoch:u64){
    let fresh=|mut a:ActorId|{a.session=session;a.incarnation+=1000;a};
    for a in &mut f.assets{a.id=fresh(a.id);}
    for (id,_) in &mut f.own_types{*id=fresh(*id);}
    f.auth.allowed=f.auth.allowed.iter().map(|(id,d)|(fresh(*id),*d)).collect();
    f.auth.epoch=epoch;
    // No old tactical projections or old actor quote grants.
    f.aux_production.theater=None;f.aux_production.expansion=None;f.aux_production.expansion_recruit=None;
    if let Some(d)=&mut f.district{if let Some(r)=&mut d.roster{for (id,_,_) in &mut r.mobile{*id=fresh(*id);}}}
}
fn retick(f:&mut HostSnapshot,now:u64){
    tick(f,now);
    if let Some(q)=&mut f.aux_production.expansion_recruit{q.at=now;}
    if let Some(q)=&mut f.aux_production.expansion{q.at=now;}
    if let Some(h)=&mut f.aux_production.hospital{h.at=now;}
}
fn hospital_frame()->HostSnapshot{
    let mut t=theater();t.support.clear();t.contacts.clear();let mut f=snap(t);
    add(&mut f,30,130,Role::Other,p(20,20));add(&mut f,31,131,Role::Other,p(21,20));
    let q=h::Quote{at:1,patient:Identity{id:id(30),ty:130},from:p(20,20),hp:40,strength:100,
        facility:Identity{id:id(31),ty:131},location:p(21,20)};
    f.aux_production.hospital=Some(h::Frame{at:1,quote:Some(q),observation:None,approach:None});f
}
#[test]fn reaches_apron_only_after_fresh_arrival_then_rechecks_enter(){
    let mut f=hospital_frame();
    let h=f.aux_production.hospital.as_mut().unwrap();let q=h.quote.take().unwrap();
    let a=h::Approach{q,start:p(17,20)};assert!(a.valid(&f));f.aux_production.hospital.as_mut().unwrap().approach=Some(a);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(s.0,[Order::HospitalApproach{a}]);
    retick(&mut f,2);let h=f.aux_production.hospital.as_mut().unwrap();h.approach=None;
    h.observation=Some(h::Observation::Approached{patient:q.patient,at:p(19,20)});
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
    retick(&mut f,3);f.aux_production.hospital.as_mut().unwrap().observation=Some(h::Observation::Approached{patient:q.patient,at:q.from});
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.hospital_interest().is_none());
    retick(&mut f,18);let h=f.aux_production.hospital.as_mut().unwrap();h.observation=None;h.quote=Some(h::Quote{at:18,..q});
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert!(matches!(s.0.as_slice(),[Order::HospitalApproach{..},Order::Hospital{..}]));
}
#[test]fn invalid_approach_never_enter_and_reversible_duty_not_restored(){
    let mut f=hospital_frame();let q=f.aux_production.hospital.as_mut().unwrap().quote.take().unwrap();
    assert!(!h::Approach{q,start:p(15,20)}.valid(&f));
    assert!(!h::Approach{q,start:p(18,19)}.valid(&f));
    let a=h::Approach{q,start:p(17,20)};f.aux_production.hospital.as_mut().unwrap().approach=Some(a);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    let state=r.suspend_production();let mut n=Runtime::new(2,2,2);n.restore_production(state);
    assert!(n.hospital_approach_interest().is_none());assert!(n.hospital_interest().is_none());
}
}
