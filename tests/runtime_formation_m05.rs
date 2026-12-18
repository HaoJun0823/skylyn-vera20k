//! M05 offline active Runtime/Gateway contracts. Mock sink accepts commands,
//! not native effects; subsequent fixture frames explicitly observe intent.
use skylyn::{core::*,ra2::{CellKey,l0::{plan_policy::BuildPlanItem as Item,tactical::Threat},
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
        front::{Contact,Front,Unit,rotation::Post,
        tactical::{Incoming,Maneuver,Mission,NativeIntent,Pair,Ring,Slice,Victim}}}}};

fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn cell(x:u16,y:u16)->CellKey{CellKey(1+i64::from(x)+i64::from(y)*512)}
fn post(x:u16,y:u16)->Post{Post{cell:cell(x,y),xy:(x,y)}}
fn ring(cells:i32)->Ring{Ring{minimum:0,maximum:cells*256,volley:50_000,rate90:50_000}}
fn contact(n:i64,x:u16,y:u16,building:bool)->Contact{
    Contact{target:n,ty:900+n,hp:200,cell:cell(x,y),xy:(x,y),building}
}
fn victim(c:Contact)->Victim{Victim{contact:c,ty:c.ty}}
fn pair(c:Contact,range:i32)->Pair{Pair{victim:victim(c),hp:c.hp,answer:Some(ring(range)),
    incoming:Incoming::None,shooting_me:false}}
fn idle()->NativeIntent{NativeIntent{mission:Mission::Idle,target:0,destination:0,
    weapon_ready:Some(true),target_in_range:None,can_fire:None}}
fn unit(n:i64,x:u16,y:u16,contacts:&[Contact],range:i32,posts:Vec<Post>)->Unit{
    Unit{id:id(n),ty:70,xy:(x,y),cell:cell(x,y),idle:true,firing:false,target:None,hp:1000,
        interruptible:true,posts:vec![],native:Some(idle()),tactical:Some(Slice{observed_at:1,
            origin:cell(x,y),single_weapon:true,hazards_complete:true,
            pairs:contacts.iter().copied().map(|c|pair(c,range)).collect(),extra_threats:vec![],posts})}
}
fn frame(units:Vec<Unit>,contacts:Vec<Contact>,bases:Vec<(u16,u16)>)->HostSnapshot {
    let assets:Vec<_>=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+1,
            role,cell:cell(1,10),ready:true,radar:false}).collect();
    let own_handles=assets.iter().map(|a|a.id.native).chain(units.iter().map(|u|u.id.native)).collect();
    let own_types=assets.iter().map(|a|(a.id,a.ty)).chain(units.iter().map(|u|(u.id,u.ty))).collect();
    let auth=Authority{epoch:1,allowed:assets.iter().map(|a|(a.id,Domain::Production))
        .chain(units.iter().map(|u|(u.id,Domain::Forces))).collect()};
    HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles,own_pages:1,own_types,auxiliary:AuxiliaryLines::default(),native_land:None,
        defense:Default::default(),aux_production:Default::default(),autonomous:true,
        power:Some(100),now:1,auth,assets,offers:vec![],cash:0,line:Line::Empty,site:None,district:None,
        front:Some(Front{points:vec![],units,bases,contacts,complete:true,scout_seen:vec![]})}
}
fn u(f:&mut HostSnapshot,n:i64)->&mut Unit{
    f.front.as_mut().unwrap().units.iter_mut().find(|u|u.id==id(n)).unwrap()
}
fn s(f:&mut HostSnapshot,n:i64)->&mut Slice{u(f,n).tactical.as_mut().unwrap()}
fn native(f:&mut HostSnapshot,n:i64,intent:NativeIntent){
    let u=u(f,n);u.idle=intent.mission==Mission::Idle;u.native=Some(intent);
}
fn advance(f:&mut HostSnapshot,d:u64){
    f.now+=d;f.stamp.tick=f.now;let now=f.now;
    for u in &mut f.front.as_mut().unwrap().units{if let Some(s)=&mut u.tactical{s.observed_at=now;}}
}
fn move_to(f:&mut HostSnapshot,n:i64,p:Post){
    native(f,n,NativeIntent{mission:Mission::Move,destination:p.cell.0,..idle()});
}
fn arrive(f:&mut HostSnapshot,n:i64,p:Post){
    let u=u(f,n);u.cell=p.cell;u.xy=p.xy;u.idle=true;u.native=Some(idle());
    u.tactical.as_mut().unwrap().origin=p.cell;
}
#[derive(Default)]
struct Orders(Vec<(ActorId,Order)>);
impl CommandSink<Order> for Orders{
    fn submit(&mut self,id:ActorId,action:&Order)->bool{self.0.push((id,*action));true}
}

#[test]
fn multiple_raids_allocate_separate_defenders(){
    let a=contact(90,12,10,false);let b=contact(91,12,50,false);
    let contacts=vec![a,b];
    let units=vec![
        unit(20,3,10,&contacts,4,vec![post(7,10)]),unit(21,5,10,&contacts,4,vec![post(9,10)]),
        unit(22,3,50,&contacts,4,vec![post(7,50)]),unit(23,5,50,&contacts,4,vec![post(9,50)])];
    let f=frame(units,contacts,vec![(1,10),(1,50)]);
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    let hints=r.combat_objectives();
    assert!(hints.iter().any(|(id,target)|id.native==21&&*target==90));
    assert!(hints.iter().any(|(id,target)|id.native==23&&*target==91));
    assert!(hints.iter().any(|(_,target)|*target==90)&&hints.iter().any(|(_,target)|*target==91));
    assert_eq!(o.0.len(),1);
}

#[test]
fn assembled_wave_preserves_two_home_reserves(){
    let c=contact(90,50,10,true);let mut units=vec![
        unit(20,2,10,&[c],5,vec![post(6,10)]),unit(21,3,10,&[c],5,vec![post(7,10)])];
    for i in 0..10u16{units.push(unit(22+i64::from(i),25+i,10,&[c],5,vec![post(29+i,10)]));}
    let f=frame(units,vec![c],vec![(1,10)]);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    let hints=r.combat_objectives();
    assert_eq!(hints.len(),10);
    assert!(!hints.iter().any(|(id,_)|id.native==20||id.native==21));
    // Shared occupancy can block some steps, but the front-most member
    // has an unobstructed mock post and must advance, not muster.
    assert!(matches!(o.0[0].1,Order::CombatMove{style:Maneuver::Close,..}));
}

#[test]
fn scattered_members_muster_before_advancing(){
    let c=contact(90,200,10,true);
    let mut units=vec![unit(20,2,10,&[c],5,vec![]),unit(21,3,10,&[c],5,vec![])];
    for i in 0..10u16{
        let x=20+i*12;
        units.push(unit(22+i64::from(i),x,10,&[c],5,vec![post(x+4,10),post(x-4,10)]));
    }
    let f=frame(units,vec![c],vec![(1,10)]);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(r.combat_objectives().len(),10);
    assert!(matches!(o.0[0].1,Order::CombatMove{style:Maneuver::Muster{..},..}));
}

#[test]
fn two_separated_fronts_have_disjoint_members(){
    let a=contact(90,60,10,true);let b=contact(91,60,60,true);
    let mut units=vec![unit(20,2,10,&[a,b],5,vec![]),unit(21,3,10,&[a,b],5,vec![])];
    for i in 0..10u16{
        units.push(unit(22+i64::from(i),25+i,10,&[a,b],5,vec![]));
        units.push(unit(32+i64::from(i),25+i,60,&[a,b],5,vec![]));
    }
    let f=frame(units,vec![a,b],vec![(1,10)]);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    let hints=r.combat_objectives();
    assert_eq!(hints.len(),20);
    assert_eq!(hints.iter().filter(|(_,t)|*t==90).count(),10);
    assert_eq!(hints.iter().filter(|(_,t)|*t==91).count(),10);
    assert!(o.0.is_empty());
}

#[test]
fn partial_front_does_not_launch_offensive_cohort(){
    let c=contact(90,60,10,true);
    let units=(0..12u16).map(|i|unit(20+i64::from(i),25+i,10,&[c],5,vec![post(29+i,10)])).collect();
    let mut f=frame(units,vec![c],vec![(1,10)]);f.front.as_mut().unwrap().complete=false;
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    assert!(r.combat_objectives().is_empty());assert!(o.0.is_empty());
}

#[test]
fn longer_range_gun_supports_confirmed_screen_from_rear(){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,7,10,&[c],6,vec![]),
        unit(21,2,10,&[c],8,vec![post(4,10),post(6,10)])],vec![c],vec![(1,10)]);
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert_eq!(o.0[0],(id(20),Order::Engage{ty:70,at:cell(7,10),victim:victim(c)}));
    advance(&mut f,30);native(&mut f,20,NativeIntent{mission:Mission::Attack,target:90,
        target_in_range:Some(true),can_fire:Some(true),..idle()});
    assert_eq!(r.advance(&f,&mut o),Report::Submitted);
    assert_eq!(o.0[1],(id(21),Order::CombatMove{ty:70,at:cell(2,10),victim:victim(c),
        post:post(6,10),style:Maneuver::Support{screen:id(20),at:cell(7,10)}}));
}

#[test]
fn unrelated_native_attack_is_not_an_owned_screen(){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,7,10,&[c],6,vec![]),
        unit(21,2,10,&[c],8,vec![post(4,10),post(6,10)])],vec![c],vec![(1,10)]);
    native(&mut f,20,NativeIntent{mission:Mission::Attack,target:90,target_in_range:Some(true),
        can_fire:Some(true),..idle()});
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    assert!(o.0.iter().all(|(_,a)|!matches!(a,Order::CombatMove{style:Maneuver::Support{..},..})));
}

fn stalled_fixture()->(HostSnapshot,Runtime,Orders){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,3,10,&[c],6,vec![post(5,10),post(7,10)])],vec![c],vec![(1,10)]);
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    assert_eq!(o.0[0].1,Order::CombatMove{ty:70,at:cell(3,10),victim:victim(c),post:post(7,10),style:Maneuver::Close});
    advance(&mut f,30);move_to(&mut f,20,post(7,10));r.advance(&f,&mut o);
    advance(&mut f,120);r.advance(&f,&mut o);
    assert_eq!(o.0.len(),1);
    (f,r,o)
}
#[test]
fn confirmed_stalled_move_recovers_via_different_witnessed_post(){
    let (mut f,mut r,mut o)=stalled_fixture();
    advance(&mut f,60);
    assert_eq!(r.advance(&f,&mut o),Report::Submitted);
    assert!(matches!(o.0[1].1,Order::CombatMove{post:p,style:Maneuver::Close,..} if p==post(5,10)));
}
#[test]
fn changed_foreign_destination_invalidates_recovery_hint(){
    let (mut f,mut r,mut o)=stalled_fixture();
    advance(&mut f,60);move_to(&mut f,20,post(9,10));r.advance(&f,&mut o);
    assert_eq!(o.0.len(),1);
}

#[test]
fn omitted_attack_pair_hazard_blocks_interior_of_approach(){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,3,10,&[c],6,vec![post(7,10)])],vec![c],vec![(1,10)]);
    s(&mut f,20).extra_threats.push(Threat{entity_id:999,cell:(5,10),reach:0,points:0});
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    assert!(o.0.is_empty());
}

#[test]
fn occupied_best_post_is_replaced_by_witnessed_alternative(){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,3,10,&[c],6,vec![post(5,10),post(7,10)]),
        unit(21,7,10,&[c],6,vec![])],vec![c],vec![(1,10)]);
    native(&mut f,21,NativeIntent{mission:Mission::Other,..idle()});
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    assert!(matches!(o.0[0].1,Order::CombatMove{post:p,style:Maneuver::Close,..} if p==post(5,10)));
}

fn recon_fixture()->(HostSnapshot,Runtime,Orders,ActorId,Post,Post){
    let units=(0..6u16).map(|i|unit(20+i64::from(i),3+i,10,&[],6,vec![post(7+i,10)])).collect();
    let mut f=frame(units,vec![],vec![(1,10)]);
    let goal=post(40,10);f.front.as_mut().unwrap().points=vec![(goal.cell,goal.xy)];
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    let (actor,Order::ReconMove{goal:g,post:p,..})=o.0[0] else{panic!("expected coordinate step")};
    assert_eq!(g,goal);assert_ne!(p,goal);assert_eq!(r.combat_recon_goals(),[goal]);
    (f,r,o,actor,p,goal)
}
#[test]
fn recon_uses_short_leg_then_continues_without_sight_credit(){
    let (mut f,mut r,mut o,actor,p,goal)=recon_fixture();
    advance(&mut f,30);move_to(&mut f,actor.native,p);r.advance(&f,&mut o);
    advance(&mut f,30);arrive(&mut f,actor.native,p);
    let next=post(p.xy.0+4,p.xy.1);s(&mut f,actor.native).posts=vec![next];
    r.advance(&f,&mut o);
    assert!(matches!(o.0[1].1,Order::ReconMove{goal:g,post:p,..} if g==goal&&p==next));
}
#[test]
fn positive_sight_finishes_recon_not_merely_arrival(){
    let (mut f,mut r,mut o,actor,p,goal)=recon_fixture();
    advance(&mut f,30);move_to(&mut f,actor.native,p);r.advance(&f,&mut o);
    advance(&mut f,30);arrive(&mut f,actor.native,p);
    f.front.as_mut().unwrap().scout_seen.push(goal.cell);
    s(&mut f,actor.native).posts=vec![post(p.xy.0+4,p.xy.1)];
    r.advance(&f,&mut o);
    assert!(r.combat_recon_goals().is_empty());assert_eq!(o.0.len(),1);
}

#[test]
fn current_visible_type_mismatch_is_not_observed_attack(){
    let c=contact(90,10,10,false);
    let mut f=frame(vec![unit(20,7,10,&[c],6,vec![])],vec![c],vec![(1,10)]);
    let mut r=Runtime::new(1,1,1);let mut o=Orders::default();r.advance(&f,&mut o);
    advance(&mut f,30);native(&mut f,20,NativeIntent{mission:Mission::Attack,target:90,
        target_in_range:Some(true),can_fire:Some(true),..idle()});
    f.front.as_mut().unwrap().contacts[0].ty=9999;
    assert_eq!(r.advance(&f,&mut o),Report::Waiting);assert_eq!(o.0.len(),1);
}

#[test]
fn remote_roster_is_not_a_physical_home_reserve(){
    let c=contact(90,80,10,true);
    let units=(0..12u16).map(|i|unit(20+i64::from(i),25+i,10,&[c],5,vec![post(29+i,10)])).collect();
    let f=frame(units,vec![c],vec![(1,10)]);let mut r=Runtime::new(1,1,1);let mut o=Orders::default();
    r.advance(&f,&mut o);
    assert!(r.combat_objectives().is_empty());assert!(o.0.is_empty());
}
