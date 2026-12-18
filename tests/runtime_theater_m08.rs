//! M08 policy and transaction fixtures. Mock submission is not native effect.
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
#[test]fn air_and_sea_can_threaten_actual_core(){
    let mut t=theater();assert_eq!(t.defense().unwrap().target.domain,TargetDomain::Air);
    t.contacts[0].domain=TargetDomain::Sea;assert_eq!(t.defense().unwrap().target.domain,TargetDomain::Sea);
    t.contacts[0].at=p(100,100);assert!(t.defense().is_none());
}
#[test]fn force_is_hp_weighted_material_not_bounded_front_count(){
    let mut t=theater();t.fighters[0].hp=500;t.fighters[1].attacking=true;
    assert_eq!(t.force(),Some(t::Force{members:3,attacking:1,points:2250}));
    t.fighters_complete=false;assert!(t.force().is_none());
}
#[test]fn duplicate_fighter_identity_is_not_a_complete_force(){
    let mut t=theater();t.fighters.push(t.fighters[0]);assert!(t.force().is_none());
}
#[test]fn skipped_force_samples_do_not_invent_losses(){
    let mut d=Director::default();
    let s=Signals{yards:1,refineries:1,harvesters:2,credits:9000,..Default::default()};
    d.observe_with_points(1,s,Some(3000));
    d.observe_with_points(121,s,None);assert!(!d.rebuilding_force());
    d.observe_with_points(241,s,Some(800));assert!(d.rebuilding_force());
}
#[test]fn partial_contact_scan_cannot_launch_relief(){
    let mut t=theater();let s=t.support[0];assert!(t.admits(s));t.contacts_complete=false;assert!(!t.admits(s));
}
#[test]fn donor_keeps_two_reserves_and_cannot_be_under_attack(){
    let mut t=theater();let s=t.support[0];t.fighters.pop();assert!(!t.admits(s));
    t=theater();t.contacts.push(enemy(92,11,11,TargetDomain::Land,false));assert!(!t.admits(s));
}
#[test]fn ticket_retains_actor_outside_donor_apron_without_stripping_reserve(){
    let mut t=theater();let s=t.support[0];t.fighters[0].at=p(25,10);
    assert!(t.donors(s.destination).is_empty());
    t.relief=Some(Relief{actor:s.actor.id,ty:s.actor.ty,donor:s.donor,destination:s.destination});
    assert_eq!(t.donors(s.destination),vec![(s.donor,t.fighters[0])]);
}
#[test]fn actual_regional_move_uses_lease_and_requires_later_arrival(){
    let mut f=snap(theater());let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(matches!(s.0.as_slice(),[Order::RegionalSupport{..}]));
    r.advance(&f,&mut s);assert_eq!(s.0.len(),1);
    tick(&mut f,120);let t=f.aux_production.theater.as_mut().unwrap();t.support.clear();t.fighters_complete=false;t.fighters.clear();
    assert_ne!(r.advance(&f,&mut s),Report::Observed);
    tick(&mut f,150);let t=f.aux_production.theater.as_mut().unwrap();let mut u=theater().fighters[0];u.at=p(16,10);t.fighters.push(u);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);
}
#[test]fn regional_move_needs_current_grant(){
    let mut f=snap(theater());f.auth.allowed.remove(&(id(20),Domain::Forces));
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn offensive_focus_requires_combined_positive_force_and_complete_contacts(){
    let mut t=theater();t.contacts=vec![enemy(91,100,100,TargetDomain::Land,true)];
    t.fighters=(20..30).map(|n|fighter(n,95,95,TargetDomain::Land)).collect();
    assert!(t.focus().is_none());t.fighters[9].domain=TargetDomain::Sea;
    assert_eq!(t.focus().unwrap().target,t.contacts[0]);t.contacts_complete=false;assert!(t.focus().is_none());
}
fn ability_frame()->HostSnapshot{
    let mut f=snap(theater());let t=f.aux_production.theater.as_mut().unwrap();t.support.clear();
    let core=t.cores[1];let threat=t.contacts[0];
    let q=ab::Quote{kind:ab::Kind::Paradrop,at:1,provider:id(3),provider_ty:103,raw:999,ty:300,type_id:4,core,threat,target:p(42,10)};
    f.aux_production.ability=Some(ab::Frame{at:1,quote:Some(q),charge:vec![Charge{raw:999,ty:300,ready:true,percent:100}],..Default::default()});f
}
#[test]fn ability_needs_grant_and_event_registration(){
    let mut f=ability_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
    tick(&mut f,2);r.set_ability_events(true);f.auth.allowed.remove(&(id(3),Domain::Abilities));
    f.aux_production.ability.as_mut().unwrap().quote.as_mut().unwrap().at=2;
    r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn ability_event_and_later_charge_transition_are_both_required(){
    let mut f=ability_frame();let mut r=Runtime::new(1,1,1);r.set_ability_events(true);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert!(matches!(s.0.as_slice(),[Order::Ability{..}]));
    assert!(!r.ability_event(2,5,p(42,10).cell.0));assert!(!r.ability_event(2,4,p(43,10).cell.0));
    tick(&mut f,3);let a=f.aux_production.ability.as_mut().unwrap();a.quote=None;a.charge[0].ready=false;a.charge[0].percent=1;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
    assert!(r.ability_event(4,4,p(42,10).cell.0));tick(&mut f,5);assert_eq!(r.advance(&f,&mut s),Report::Observed);
}
#[test]fn ability_timeout_does_not_authorize_another_launch(){
    let mut f=ability_frame();let mut r=Runtime::new(1,1,1);r.set_ability_events(true);let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,500);f.aux_production.ability.as_mut().unwrap().quote.as_mut().unwrap().at=500;
    r.advance(&f,&mut s);assert_eq!(s.0.len(),1);assert!(!r.ability_event(501,4,p(42,10).cell.0));
}
#[test]fn expansion_requires_remote_measured_unique_ore_and_live_spare_maker(){
    let mut t=theater();t.contacts.clear();t.support.clear();t.cores.truncate(1);
    let mut f=snap(t);let plot=ex::Plot{actor:id(30),ty:130,into:101,goal:p(48,10),origin:p(47,9),size:(4,4)};
    f.assets.push(Asset{id:id(30),ty:130,role:Role::Maker(101),cell:p(44,10).cell,ready:true,radar:false});
    f.auth.allowed.insert((id(30),Domain::Forces));f.own_types.push((id(30),130));f.own_handles.push(30);
    let mut q=ex::Quote{at:1,action:ex::Action{plot,from:p(44,10),post:Some(p(48,10))},ore:(40..56).map(|x|p(x,15)).collect()};
    // refinery is part of the exact core census, even in policy fixtures.
    f.aux_production.theater.as_mut().unwrap().cores.push(core(3,9,10,Role::Building(Item::Refinery)));
    assert!(q.valid(&f));q.ore=vec![p(45,15);16];assert!(!q.valid(&f));
    q.ore=(40..56).map(|x|p(x,15)).collect();q.action.post=Some(p(52,10));assert!(!q.valid(&f));
}
