//! M09 policy/recovery fixtures. Mock submission is not native effect.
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
fn no_threat()->t::Frame{
    let mut t=theater();t.contacts.clear();t.support.clear();t.cores.truncate(1);
    t.cores.push(core(3,9,10,Role::Building(Item::Refinery)));
    // snap supplies the refinery; callers remove duplicate only once.
    t.fighters=(20..26).map(|n|fighter(n,12,10,TargetDomain::Land)).collect();t
}
fn maker_frame()->HostSnapshot{
    let mut t=no_threat();t.cores.retain(|c|c.id!=id(3));let mut f=snap(t);
    add(&mut f,5,105,Role::Truck,p(8,11));
    add(&mut f,6,106,Role::Building(Item::Weapons),p(13,10));
    f.cash=16000;
    let t=f.aux_production.theater.as_mut().unwrap();t.cores.push(core(3,9,10,Role::Building(Item::Refinery)));
    t.cores.push(core(6,13,10,Role::Building(Item::Weapons)));
    f.district=Some(District{vehicle:Line::Empty,truck:None,
        roster:Some(Roster{infantry:Line::Empty,reserve:Some(500),mobile:t.fighters.iter().map(|u|(u.id,u.ty,Product::Armor)).collect(),
            choices:vec![],matchup:None,held_tiers:None,native_products:vec![]}),
        fields:Default::default(),working:vec![],ore:None,bay_waiting:None});
    f.aux_production.expansion_recruit=Some(ex::Recruit{at:1,source:id(6),source_ty:106,ty:130,into:101,cost:3000,
        site:ex::Site{goal:p(48,10),origin:p(47,9),size:(4,4)},access:p(16,10),
        ore:(40..56).map(|x|p(x,15)).collect()});f
}
fn retick(f:&mut HostSnapshot,now:u64){
    tick(f,now);
    if let Some(q)=&mut f.aux_production.expansion_recruit{q.at=now;}
    if let Some(q)=&mut f.aux_production.expansion{q.at=now;}
    if let Some(h)=&mut f.aux_production.hospital{h.at=now;}
}
#[test]fn maker_is_separate_identity_not_separate_native_production_lane(){
    assert_ne!(Product::Maker,Product::Armor);assert_ne!(Product::Maker,Product::Miner);
    assert_eq!(Product::Maker.scope(),CommandScope::Vehicle);
    assert_eq!(Product::Maker.factory(),Item::Weapons);
    assert_eq!(Product::Maker.native_take_index(),Product::Armor.native_take_index());
    assert_eq!(Product::Maker.line(),Product::Miner.line());
}
#[test]fn recruit_quote_requires_unique_remote_ore_current_source_and_no_spare(){
    let mut f=maker_frame();let mut q=f.aux_production.expansion_recruit.clone().unwrap();assert!(q.valid(&f));
    q.ore=vec![p(48,15);16];assert!(!q.valid(&f));
    q=f.aux_production.expansion_recruit.clone().unwrap();q.at=0;assert!(!q.valid(&f));
    q.at=1;f.auth.allowed.remove(&(id(6),Domain::Production));assert!(!q.valid(&f));
    f.auth.allowed.insert((id(6),Domain::Production));add(&mut f,30,130,Role::Maker(101),p(16,10));assert!(!q.valid(&f));
}
#[test]fn actual_maker_train_ready_collect_then_new_actor_seeds_plot(){
    let mut f=maker_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.0.is_empty());
    retick(&mut f,301);r.advance(&f,&mut s);
    assert_eq!(s.0,[Order::Train(130,Product::Maker)]);assert_eq!(r.committed(),3000);
    retick(&mut f,316);f.district.as_mut().unwrap().vehicle=Line::Ready(130);
    r.advance(&f,&mut s);assert_eq!(s.0,[Order::Train(130,Product::Maker),Order::Collect(130,Product::Maker)]);
    retick(&mut f,331);f.district.as_mut().unwrap().vehicle=Line::Empty;
    r.advance(&f,&mut s);assert!(r.expansion_plot(f.now).is_none());
    retick(&mut f,346);add(&mut f,30,130,Role::Maker(101),p(16,10));
    r.advance(&f,&mut s);assert_eq!(r.expansion_plot(f.now).unwrap().actor,id(30));assert_eq!(r.committed(),0);
}
#[test]fn maker_does_not_spend_miner_reserve_or_existing_yard(){
    let mut f=maker_frame();f.cash=10_000;let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);retick(&mut f,301);r.advance(&f,&mut s);
    assert!(s.0.is_empty());
}
#[test]fn detached_paid_maker_collect_requires_new_raw_not_new_incarnation(){
    let mut f=maker_frame();f.aux_production.expansion_recruit=None;
    let d=f.district.as_mut().unwrap();d.vehicle=Line::Ready(130);d.roster.as_mut().unwrap().native_products.push((130,Product::Maker));
    add(&mut f,31,130,Role::Maker(101),p(15,10));
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(s.0,[Order::Collect(130,Product::Maker)]);
    let mut revived=Runtime::new(2,2,2);revived.restore_production(r.suspend_production());
    rehome(&mut f,2,2);f.district.as_mut().unwrap().vehicle=Line::Empty;retick(&mut f,2);
    assert_ne!(revived.advance(&f,&mut s),Report::Observed);
    let a=ActorId{session:2,native:32,incarnation:32};f.own_handles.push(32);f.own_types.push((a,130));
    retick(&mut f,3);assert_eq!(revived.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
}
#[test]fn detached_train_auto_delivery_releases_exact_cost_only(){
    let mut f=maker_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);retick(&mut f,301);r.advance(&f,&mut s);
    assert_eq!(r.committed(),3000);
    let mut revived=Runtime::new(302,2,2);revived.restore_production(r.suspend_production());
    rehome(&mut f,2,2);retick(&mut f,302);revived.advance(&f,&mut s);assert_eq!(revived.committed(),3000);
    let a=ActorId{session:2,native:32,incarnation:32};f.own_handles.push(32);f.own_types.push((a,130));
    f.assets.push(Asset{id:a,ty:130,role:Role::Maker(101),cell:p(16,10).cell,ready:true,radar:false});
    retick(&mut f,303);assert_eq!(revived.advance(&f,&mut s),Report::Observed);
    assert_eq!(revived.committed(),0);assert_eq!(revived.expansion_plot(f.now).unwrap().actor,a);
}
fn hospital_frame()->HostSnapshot{
    let mut t=theater();t.support.clear();t.contacts.clear();let mut f=snap(t);
    add(&mut f,30,130,Role::Other,p(20,20));add(&mut f,31,131,Role::Other,p(21,20));
    let q=h::Quote{at:1,patient:Identity{id:id(30),ty:130},from:p(20,20),hp:40,strength:100,
        facility:Identity{id:id(31),ty:131},location:p(21,20)};
    f.aux_production.hospital=Some(h::Frame{at:1,quote:Some(q),observation:None,approach:None});f
}
#[test]fn hospital_rejects_missing_authority_and_nonadjacent_patient(){
    let mut f=hospital_frame();let mut q=f.aux_production.hospital.as_ref().unwrap().quote.unwrap();assert!(q.valid(&f));
    q.from=p(19,20);assert!(!q.valid(&f));
    q.from=p(20,20);f.auth.allowed.remove(&(id(31),Domain::Forces));assert!(!q.valid(&f));
}
#[test]fn hospital_limbo_then_full_return_required_across_session_change(){
    let mut f=hospital_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert!(matches!(s.0.as_slice(),[Order::Hospital{..}]));
    f.assets.retain(|a|a.id!=id(30));f.own_handles.retain(|n|*n!=30);f.own_types.retain(|(a,_)|*a!=id(30));
    retick(&mut f,2);f.aux_production.hospital.as_mut().unwrap().quote=None;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);
    f.aux_production.hospital.as_mut().unwrap().observation=Some(h::Observation::Inside{patient:30,ty:130,facility:31,facility_ty:131,hp:45});
    retick(&mut f,3);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    let mut revived=Runtime::new(4,2,2);revived.restore_production(r.suspend_production());
    rehome(&mut f,2,2);assert!(revived.specialist_blocked().contains(&30));
    let patient=ActorId{session:2,native:30,incarnation:900};let facility=f.own_types.iter().find(|(i,_)|i.native==31).unwrap().0;
    f.own_handles.push(30);f.own_types.push((patient,130));
    retick(&mut f,4);f.aux_production.hospital.as_mut().unwrap().observation=Some(h::Observation::Returned{patient,ty:130,facility,facility_ty:131,at:p(22,20),hp:90,strength:100});
    assert_ne!(revived.advance(&f,&mut s),Report::Observed);
    retick(&mut f,5);f.aux_production.hospital.as_mut().unwrap().observation=Some(h::Observation::Returned{patient,ty:130,facility,facility_ty:131,at:p(22,20),hp:100,strength:100});
    assert_eq!(revived.advance(&f,&mut s),Report::Observed);assert!(!revived.specialist_blocked().contains(&30));assert_eq!(s.0.len(),1);
}
fn recon_frame()->HostSnapshot{
    let mut f=snap(theater());let t=f.aux_production.theater.as_mut().unwrap();t.support.clear();
    let core=t.cores[1];let threat=t.contacts[0];let q=ab::Quote{kind:ab::Kind::Recon,at:1,provider:id(3),provider_ty:103,raw:999,ty:300,type_id:4,core,threat,target:threat.at};
    f.aux_production.ability=Some(ab::Frame{at:1,quote:Some(q),charge:vec![Charge{raw:999,ty:300,ready:true,percent:100}],..Default::default()});f
}
#[test]fn recon_launch_matches_current_threat_and_survives_detached_event(){
    let mut f=recon_frame();let mut r=Runtime::new(1,1,1);r.set_ability_events(true);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    let q=f.aux_production.ability.as_ref().unwrap().quote.unwrap();
    let mut suspended=r.suspend_production();
    assert!(!suspended.ability_event(2,q.type_id,q.target.cell.0+1));assert!(suspended.ability_event(2,q.type_id,q.target.cell.0));
    let mut revived=Runtime::new(3,2,2);revived.restore_production(suspended);rehome(&mut f,2,2);
    retick(&mut f,3);let a=f.aux_production.ability.as_mut().unwrap();a.quote=None;a.charge[0].ready=false;a.charge[0].percent=2;
    assert_eq!(revived.advance(&f,&mut s),Report::Observed);assert!(revived.ability_interest().is_none());assert_eq!(s.0.len(),1);
}
#[test]fn recon_not_a_fog_area_target_or_unrelated_cell(){
    let f=recon_frame();let frame=f.aux_production.ability.as_ref().unwrap();let t=f.aux_production.theater.as_ref().unwrap();
    let mut q=frame.quote.unwrap();assert!(q.valid(&f,t,frame));q.target=p(55,10);assert!(!q.valid(&f,t,frame));
}
#[test]fn detached_deployment_never_accepts_old_yard_raw_even_if_new_incarnation(){
    let mut f=maker_frame();f.aux_production.expansion_recruit=None;
    add(&mut f,30,130,Role::Maker(101),p(48,10));
    let plot=ex::Plot{actor:id(30),ty:130,into:101,goal:p(48,10),origin:p(47,9),size:(4,4)};
    f.aux_production.expansion=Some(ex::Quote{at:1,action:ex::Action{plot,from:plot.goal,post:None},
        ore:(40..56).map(|x|p(x,15)).collect()});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);retick(&mut f,301);r.advance(&f,&mut s);
    assert_eq!(s.0,[Order::Expansion{a:ex::Action{plot,from:plot.goal,post:None}}]);
    let mut revived=Runtime::new(302,2,2);revived.restore_production(r.suspend_production());
    rehome(&mut f,2,2);f.assets.retain(|a|a.id.native!=30);f.own_handles.retain(|&r|r!=30);f.own_types.retain(|(i,_)|i.native!=30);
    f.assets.iter_mut().find(|a|a.id.native==1).unwrap().cell=plot.origin.cell;
    retick(&mut f,302);assert_ne!(revived.advance(&f,&mut s),Report::Observed);
    let a=ActorId{session:2,native:40,incarnation:40};
    f.own_types.push((a,101));f.own_handles.push(40);
    f.assets.push(Asset{id:a,ty:101,role:Role::Yard,cell:plot.origin.cell,ready:true,radar:false});
    retick(&mut f,303);assert_eq!(revived.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
}
