//! M14 authored offline fixtures. Mock command acceptance is not native
//! deployment, movement, guard acquisition or a hit/kill receipt.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,runtime::{
    Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
    front::{Contact,Front,Unit,rotation::Post,tactical::{Incoming,Mission,NativeIntent,Pair,Ring,Slice,Victim}},
    ground_ops::{self as g,Actor,DangerReview,Hazard,Intent},
}}};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn post(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn victim()->Victim{Victim{ty:90,contact:Contact{target:90,ty:90,hp:200,cell:post(10,10).cell,xy:(10,10),building:false}}}
fn idle()->NativeIntent{NativeIntent{mission:Mission::Idle,target:0,destination:0,
    weapon_ready:Some(true),target_in_range:None,can_fire:None}}
fn frame()->HostSnapshot{
    let assets:Vec<_>=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+1,role,
            cell:post(1,10).cell,ready:true,radar:false}).collect();
    let u=Unit{id:id(20),ty:70,xy:(7,10),cell:post(7,10).cell,idle:true,firing:false,target:None,hp:1000,
        interruptible:true,posts:vec![],native:Some(idle()),tactical:None};
    let own_types:Vec<_>=assets.iter().map(|a|(a.id,a.ty)).chain([(u.id,u.ty)]).collect();
    let auth=Authority{epoch:1,allowed:own_types.iter().flat_map(|(id,_)|[(*id,Domain::Production),(*id,Domain::Forces)]).collect()};
    let actor=Actor{id:u.id,ty:u.ty,at:post(7,10),hp:1000,mission:Intent::Guard,target:0,destination:0,
        moving:false,deployed:false,controllable:true,pose_capable:true,deploy_target:Some(victim()),quiet:false};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles:own_types.iter().map(|(a,_)|a.native).collect(),own_types,own_pages:1,now:1,
        auth,assets,auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),autonomous:true,power:Some(100),offers:vec![],cash:0,
        line:Line::Empty,site:None,district:None,front:Some(Front{units:vec![u],points:vec![],bases:vec![(1,10)],
            contacts:vec![victim().contact],complete:true,scout_seen:vec![]})};
    f.aux_production.ground_ops=Some(g::Frame{at:1,scene:true,actors:vec![actor],danger:vec![]});f
}
fn row(f:&mut HostSnapshot)->&mut Actor{&mut f.aux_production.ground_ops.as_mut().unwrap().actors[0]}
fn unit(f:&mut HostSnapshot)->&mut Unit{&mut f.front.as_mut().unwrap().units[0]}
fn tick(f:&mut HostSnapshot,n:u64){f.now+=n;f.stamp.tick=f.now;f.stamp.revision+=1;
    f.aux_production.ground_ops.as_mut().unwrap().at=f.now;
    let now=f.now;if let Some(s)=&mut unit(f).tactical{s.observed_at=now;}}
fn resting(f:&mut HostSnapshot,deployed:bool){row(f).deployed=deployed;unit(f).interruptible=!deployed;unit(f).idle=!deployed;}
#[derive(Default)]struct Sink(Vec<Order>);
impl CommandSink<Order> for Sink{fn submit(&mut self,_:ActorId,a:&Order)->bool{self.0.push(*a);true}}

#[test]
fn m14_pose_requires_current_capable_idle_and_positive_own_authority(){
    for mode in 0..6{
        let mut f=frame();
        match mode{
            0=>row(&mut f).pose_capable=false,
            1=>row(&mut f).moving=true,
            2=>row(&mut f).deploy_target=None,
            3=>{f.auth.allowed.remove(&(id(20),Domain::Forces));},
            4=>f.own_pages=0,
            _=>f.aux_production.ground_ops.as_mut().unwrap().at=0,
        }
        let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
        r.advance(&f,&mut s);assert!(s.0.is_empty(),"mode {mode}");
    }
}

#[test]
fn m14_toggle_requires_stable_later_state_and_same_cell(){
    let mut f=frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(matches!(s.0.as_slice(),[Order::InfantryPose{q}] if !q.before));
    tick(&mut f,30);resting(&mut f,true);row(&mut f).mission=Intent::Transition;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.pose_interests().len(),1);
    tick(&mut f,30);row(&mut f).mission=Intent::Guard;row(&mut f).at=post(8,10);
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.pose_interests().len(),1);
    tick(&mut f,30);row(&mut f).at=post(7,10);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.pose_interests().is_empty());
    assert_eq!(s.0.len(),1);
}

#[test]
fn m14_pose_survives_rearm_without_transferring_old_task(){
    let mut f=frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);let saved=r.suspend_production();
    tick(&mut f,700);let fresh=|a:ActorId|ActorId{session:2,incarnation:a.incarnation+1000,..a};
    for a in &mut f.assets{a.id=fresh(a.id);}
    for (id,_) in &mut f.own_types{*id=fresh(*id);}
    f.auth=Authority{epoch:2,allowed:f.own_types.iter().flat_map(|(a,_)|[(*a,Domain::Forces),(*a,Domain::Production)]).collect()};
    let a=row(&mut f).id;row(&mut f).id=fresh(a);let a=unit(&mut f).id;unit(&mut f).id=fresh(a);
    let mut n=Runtime::new(f.now,2,2);n.restore_production(saved);
    assert_ne!(n.advance(&f,&mut s),Report::Observed);
    assert_eq!(n.pose_interests().len(),1);assert_eq!(s.0.len(),1);
    tick(&mut f,30);resting(&mut f,true);row(&mut f).mission=Intent::Guard;
    assert_eq!(n.advance(&f,&mut s),Report::Observed);assert!(n.pose_interests().is_empty());assert_eq!(s.0.len(),1);
}

#[test]
fn m14_stand_up_requires_sustained_complete_quiet_and_no_gap(){
    let mut f=frame();resting(&mut f,true);row(&mut f).deploy_target=None;
    f.front.as_mut().unwrap().contacts.clear();row(&mut f).quiet=true;
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,90);r.advance(&f,&mut s);assert!(s.0.is_empty());
    // Long observation gap discards previous duration.
    tick(&mut f,160);r.advance(&f,&mut s);assert!(s.0.is_empty());
    tick(&mut f,90);r.advance(&f,&mut s);assert!(s.0.is_empty());
    tick(&mut f,90);assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(matches!(s.0.as_slice(),[Order::InfantryPose{q}] if q.before&&q.target.is_none()));
}

fn hazard(x:u16,y:u16,n:i64,radius:u16,special:bool)->Hazard{
    Hazard{contact:Contact{target:n,ty:n,hp:100,cell:post(x,y).cell,xy:(x,y),building:false},radius,special}
}
fn review()->DangerReview{
    DangerReview{actor:id(20),ty:70,origin:post(7,10),
        hazards:vec![hazard(10,10,90,5,true)],posts:vec![post(5,10),post(9,10)]}
}
#[test]
fn m14_evasion_reduces_special_exposure_and_never_enters_new_envelope(){
    let mut d=review();let source=d.hazards[0].contact;
    assert_eq!(d.choose(|_|true),Some((source,post(5,10))));
    assert!(!d.legal(source,post(9,10)));
    d.hazards.push(hazard(4,10,91,1,false));assert!(d.choose(|_|true).is_none());
    // A diagonal corner passes closer than the start to another covering threat.
    let mut d=review();d.posts=vec![post(5,12)];d.hazards.push(hazard(7,12,92,2,false));
    assert!(!d.legal(d.hazards[0].contact,post(5,12)));
}
#[test]
fn m14_danger_move_uses_current_review_without_direct_gun_slice(){
    let mut f=frame();row(&mut f).pose_capable=false;row(&mut f).deploy_target=None;
    let d=review();let source=d.hazards[0].contact;f.front.as_mut().unwrap().contacts=vec![source];
    f.aux_production.ground_ops.as_mut().unwrap().danger.push(d);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0,[Order::EvadeGround{ty:70,at:post(7,10).cell,source,post:post(5,10)}]);
    tick(&mut f,30);unit(&mut f).native=Some(NativeIntent{mission:Mission::Move,destination:post(5,10).cell.0,..idle()});unit(&mut f).idle=false;
    r.advance(&f,&mut s);assert_eq!(r.combat_priority(),[id(20)]);
    tick(&mut f,30);unit(&mut f).cell=post(5,10).cell;unit(&mut f).xy=(5,10);unit(&mut f).native=Some(idle());unit(&mut f).idle=true;
    row(&mut f).at=post(5,10);f.aux_production.ground_ops.as_mut().unwrap().danger.clear();
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
}
#[test]
fn m14_danger_does_not_redirect_foreign_move_or_partial_own_census(){
    for mode in 0..2{
        let mut f=frame();row(&mut f).pose_capable=false;
        let d=review();f.front.as_mut().unwrap().contacts=vec![d.hazards[0].contact];f.aux_production.ground_ops.as_mut().unwrap().danger.push(d);
        if mode==0{unit(&mut f).native=Some(NativeIntent{mission:Mission::Move,destination:post(6,6).cell.0,..idle()});unit(&mut f).idle=false;}
        else{f.own_pages=0;}
        let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
    }
}
#[test]
fn m14_guard_recovers_confirmed_lost_target_without_claiming_kill(){
    let mut f=frame();row(&mut f).pose_capable=false;
    let ring=Ring{minimum:0,maximum:6*256,volley:50000,rate90:50000};
    unit(&mut f).tactical=Some(Slice{observed_at:1,origin:post(7,10).cell,single_weapon:true,hazards_complete:true,
        pairs:vec![Pair{victim:victim(),hp:200,answer:Some(ring),incoming:Incoming::None,shooting_me:false}],
        extra_threats:vec![],posts:vec![]});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert!(matches!(s.0[0],Order::Engage{..}));
    tick(&mut f,30);unit(&mut f).native=Some(NativeIntent{mission:Mission::Attack,target:90,destination:0,
        weapon_ready:Some(false),target_in_range:Some(true),can_fire:Some(false)});unit(&mut f).idle=false;
    row(&mut f).mission=Intent::Attack;row(&mut f).target=90;
    assert_eq!(r.advance(&f,&mut s),Report::Observed);
    tick(&mut f,100);f.front.as_mut().unwrap().contacts.clear();unit(&mut f).tactical.as_mut().unwrap().pairs.clear();
    row(&mut f).quiet=true;assert_ne!(r.advance(&f,&mut s),Report::Observed);
    tick(&mut f,60);assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(matches!(s.0[1],Order::GuardGround{before:Intent::Attack,target:90,..}));
    tick(&mut f,30);unit(&mut f).native=Some(idle());unit(&mut f).idle=true;row(&mut f).mission=Intent::Sleep;row(&mut f).target=0;
    assert_ne!(r.advance(&f,&mut s),Report::Observed);
    tick(&mut f,30);row(&mut f).mission=Intent::Guard;assert_eq!(r.advance(&f,&mut s),Report::Observed);
    assert_eq!(s.0.len(),2);
}
#[test]
fn m14_guard_does_not_claim_foreign_attack_or_unconfirmed_native_sleep_as_completion(){
    let mut f=frame();row(&mut f).pose_capable=false;row(&mut f).mission=Intent::Attack;row(&mut f).target=90;
    row(&mut f).quiet=true;f.front.as_mut().unwrap().contacts.clear();
    unit(&mut f).native=Some(NativeIntent{mission:Mission::Attack,target:90,can_fire:Some(false),..idle()});unit(&mut f).idle=false;
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
}
