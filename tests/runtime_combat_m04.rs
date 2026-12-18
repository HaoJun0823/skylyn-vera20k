//! M04 offline contracts, exercising the same Runtime/Gateway as the guest.
use skylyn::{
    core::*,
    ra2::{CellKey, l0::plan_policy::BuildPlanItem as Item, runtime::{
        Asset, AuxiliaryLines, HostSnapshot, Line, Offer, Order, Report, Role, Runtime,
        front::{Contact, Front, Unit, rotation::Post,
            tactical::{Incoming, Maneuver, Mission, NativeIntent, Pair, Ring, Slice, Victim}},
    }},
};

fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn cell(x:u16,y:u16)->CellKey{CellKey(1+i64::from(x)+i64::from(y)*512)}
fn ring(cells:i32)->Ring{Ring{minimum:0,maximum:cells*256,volley:50_000,rate90:50_000}}
fn target()->Victim{Victim{ty:900,contact:Contact{
    target:90,ty:900,hp:200,cell:cell(10,10),xy:(10,10),building:false,
}}}
fn idle()->NativeIntent{NativeIntent{mission:Mission::Idle,target:0,destination:0,
    weapon_ready:Some(true),target_in_range:None,can_fire:None}}
fn attacking(ready:bool)->NativeIntent{NativeIntent{mission:Mission::Attack,target:90,destination:0,
    weapon_ready:Some(ready),target_in_range:Some(true),can_fire:Some(ready)}}
fn pair()->Pair{Pair{victim:target(),hp:200,answer:Some(ring(6)),incoming:Incoming::Direct(ring(6)),shooting_me:false}}
fn post(x:u16,y:u16)->Post{Post{cell:cell(x,y),xy:(x,y)}}
fn census()->HostSnapshot{
    let assets:Vec<_>=[Role::Yard, Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),
            ty:i as i64+1,role,cell:cell(1,10),ready:true,radar:false}).collect();
    let u=Unit{id:id(20),ty:70,xy:(7,10),cell:cell(7,10),idle:true,
        firing:false,target:None,hp:1000,interruptible:true,posts:vec![],
        native:Some(idle()),tactical:Some(Slice{observed_at:1,origin:cell(7,10),
            single_weapon:true,hazards_complete:true,extra_threats:vec![],pairs:vec![pair()],posts:vec![]})};
    let mut auth=Authority{epoch:1,allowed:assets.iter().map(|a|(a.id,Domain::Production)).collect()};
    auth.allowed.insert((u.id,Domain::Forces));
    let own_handles=assets.iter().map(|a|a.id.native).chain([u.id.native]).collect();
    let own_types=assets.iter().map(|a|(a.id,a.ty)).chain([(u.id,u.ty)]).collect();
    HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles,own_pages:1,own_types,auxiliary:AuxiliaryLines::default(),native_land:None,
        defense:Default::default(),aux_production:Default::default(),autonomous:true,power:Some(100),
        now:1,auth,assets,offers:vec![],cash:0,line:Line::Empty,site:None,district:None,
        front:Some(Front{points:vec![],units:vec![u],bases:vec![(1,10)],
            contacts:vec![target().contact],complete:true,scout_seen:vec![]})}
}
fn unit(f:&mut HostSnapshot)->&mut Unit{&mut f.front.as_mut().unwrap().units[0]}
fn slice(f:&mut HostSnapshot)->&mut Slice{unit(f).tactical.as_mut().unwrap()}
fn at(f:&mut HostSnapshot,x:u16,y:u16){
    let u=unit(f);u.cell=cell(x,y);u.xy=(x,y);u.tactical.as_mut().unwrap().origin=u.cell;
}
fn native(f:&mut HostSnapshot,n:NativeIntent){
    let u=unit(f);u.native=Some(n);u.idle=n.mission==Mission::Idle;
}
fn next(f:&mut HostSnapshot,delta:u64){
    f.now+=delta;f.stamp.tick=f.now;let now=f.now;slice(f).observed_at=now;
}
#[derive(Default)]
struct Orders(Vec<Order>);
impl CommandSink<Order> for Orders{fn submit(&mut self,_:ActorId,a:&Order)->bool{self.0.push(*a);true}}

#[test]
fn ready_actor_enters_gateway_and_observed_attack_is_not_reissued(){
    let mut f=census();let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0,[Order::Engage{ty:70,at:cell(7,10),victim:target()}]);
    assert_eq!(r.combat_priority(),[id(20)]);
    next(&mut f,30);native(&mut f,attacking(true));
    assert_eq!(r.advance(&f,&mut s),Report::Observed);
    next(&mut f,30);native(&mut f,attacking(false));
    r.advance(&f,&mut s);assert_eq!(s.0.len(),1);
}

#[test]
fn stale_unsupported_or_unknown_ready_does_not_grant_attack(){
    for case in 0..4 {
        let mut f=census();
        match case {
            0=>slice(&mut f).observed_at=0,
            1=>slice(&mut f).pairs[0].answer=None,
            2=>unit(&mut f).native.as_mut().unwrap().weapon_ready=None,
            _=>{let mut n=idle();n.target=90;n.target_in_range=Some(false);
                n.can_fire=Some(false);native(&mut f,n);}
        }
        let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
        r.advance(&f,&mut s);assert!(s.0.is_empty(),"case {case}");
    }
}

#[test]
fn existing_foreign_attack_or_move_is_not_retasked(){
    for n in [attacking(true),NativeIntent{mission:Mission::Move,
        destination:cell(9,9).0,..idle()}]{
        let mut f=census();native(&mut f,n);
        let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
        r.advance(&f,&mut s);assert!(s.0.is_empty());
    }
}
#[test]
fn vanished_target_cancels_without_reissuing_or_observing_a_kill(){
    let mut f=census();let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);next(&mut f,30);native(&mut f,attacking(true));
    r.advance(&f,&mut s);
    next(&mut f,100);f.front.as_mut().unwrap().contacts.clear();slice(&mut f).pairs.clear();
    assert_eq!(r.advance(&f,&mut s),Report::Waiting);
    assert!(r.combat_priority().is_empty());assert_eq!(s.0.len(),1);
}
#[test]
fn approach_is_a_verified_firing_post_then_observed_arrival(){
    let mut f=census();at(&mut f,3,10);
    slice(&mut f).pairs[0].incoming=Incoming::None;
    slice(&mut f).posts=vec![post(5,10),post(7,10)];
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);
    assert_eq!(s.0,[Order::CombatMove{ty:70,at:cell(3,10),victim:target(),
        post:post(7,10),style:Maneuver::Close}]);
    next(&mut f,30);native(&mut f,NativeIntent{mission:Mission::Move,destination:cell(7,10).0,..idle()});
    assert_eq!(r.advance(&f,&mut s),Report::Observed);
    next(&mut f,30);at(&mut f,7,10);native(&mut f,idle());slice(&mut f).posts.clear();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0[1],Order::Engage{ty:70,at:cell(7,10),victim:target()});
}
#[test]
fn owned_reload_may_step_out_staying_in_range(){
    let mut f=census();slice(&mut f).pairs[0].answer=Some(ring(8));
    slice(&mut f).pairs[0].incoming=Incoming::Direct(ring(2));
    slice(&mut f).posts=vec![post(6,10)];
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);next(&mut f,30);native(&mut f,attacking(true));r.advance(&f,&mut s);
    next(&mut f,30);native(&mut f,attacking(false));
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0[1],Order::CombatMove{ty:70,at:cell(7,10),victim:target(),
        post:post(6,10),style:Maneuver::Kite});
}
#[test]
fn reload_unknown_or_partial_hazard_cannot_kite(){
    for case in 0..3 {
        let mut f=census();slice(&mut f).pairs[0].answer=Some(ring(8));
        slice(&mut f).pairs[0].incoming=Incoming::Direct(ring(2));
        slice(&mut f).posts=vec![post(6,10)];
        let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
        r.advance(&f,&mut s);next(&mut f,30);native(&mut f,attacking(true));r.advance(&f,&mut s);
        next(&mut f,30);native(&mut f,attacking(false));
        match case{0=>unit(&mut f).native.as_mut().unwrap().weapon_ready=None,
            1=>slice(&mut f).hazards_complete=false,_=>slice(&mut f).single_weapon=false}
        r.advance(&f,&mut s);assert_eq!(s.0.len(),1);
    }
}
#[test]
fn wounded_actor_retreats_even_without_own_fire_estimate(){
    let mut f=census();unit(&mut f).hp=500;
    slice(&mut f).pairs[0].answer=None;
    slice(&mut f).posts=vec![post(4,10),post(8,10)];
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0,[Order::CombatMove{ty:70,at:cell(7,10),victim:target(),
        post:post(4,10),style:Maneuver::Retreat}]);
}
#[test]
fn unknown_hazard_blocks_speculative_movement_but_not_positive_attack(){
    let mut f=census();slice(&mut f).hazards_complete=false;
    slice(&mut f).pairs[0].incoming=Incoming::Unknown;
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(matches!(s.0[0],Order::Engage{..}));
    let mut f=census();at(&mut f,3,10);slice(&mut f).hazards_complete=false;
    slice(&mut f).posts=vec![post(7,10)];
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]
fn revoked_authority_or_type_mismatch_blocks_order(){
    for invalid_type in [false,true]{
        let mut f=census();
        if invalid_type{unit(&mut f).ty=71;}else{f.auth.allowed.remove(&(id(20),Domain::Forces));}
        let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
        r.advance(&f,&mut s);assert!(s.0.is_empty());
    }
}
#[test]
fn paid_production_and_nonpaying_combat_can_share_callback(){
    let mut f=census();f.front.as_mut().unwrap().bases=vec![(40,40)];f.cash=5000;f.offers.push(Offer{item:Item::Radar,product:80,cost:2000,power:-50});
    let mut r=Runtime::new(1,1,1);let mut s=Orders::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert_eq!(s.0,[Order::Queue(80),Order::Engage{ty:70,at:cell(7,10),victim:target()}]);
    assert_eq!(r.committed(),2000);
}
#[test]
fn minimum_range_and_whole_cell_uncertainty_fail_conservatively(){
    let r=Ring{minimum:2*256,..ring(6)};
    assert!(!r.contains((9,10),(10,10)));
    assert!(r.contains((7,10),(10,10)));
    assert!(!r.contains((4,10),(10,10)));
}

#[test]
fn reversible_gateway_requires_exact_later_attempt_and_leaves_task_open(){
    let actor=id(20);let auth=Authority{epoch:1,allowed:[(actor,Domain::Forces)].into()};
    let mut l2=Coordinator::default();let task=l2.assign(TaskSpec{actor,domain:Domain::Forces,
        goal:77,claims:vec![],deadline:900,no_progress_limit:300},&auth,1).unwrap();
    struct Sink;impl CommandSink<i32> for Sink{fn submit(&mut self,_:ActorId,_:&i32)->bool{true}}
    let mut g=Gateway::new(1);
    assert_eq!(g.submit(&l2,&auth,1,Proposal{actor,task,revision:1,domain:Domain::Forces,action:77},&mut Sink),Submit::Submitted);
    assert!(!g.observe_reversible(actor,task,1,&77,1));
    assert!(!g.observe_reversible(actor,task,2,&77,2));
    assert!(!g.observe_reversible(actor,task,1,&78,2));
    assert!(g.observe_reversible(actor,task,1,&77,2));
    assert_eq!(g.last(actor).unwrap().state,AttemptState::EffectObserved);
    assert!(l2.task(task).unwrap().state.active());
}
