//! M17 mobility fixtures: deterministic policy and mock sink only, not S2.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
        mobility::{self as m,Action,Choice,Contact,Frame,Intent,Kind,Native,Pad,TargetDomain,Unit},
        front::rotation::Post}}};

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

use skylyn::ra2::{l0::campaign_policy::Phase,runtime::{campaign::{Directive,Mode as CampaignMode},theater::{self as t,Fighter,Core},
    mobility::joint::{self,Mode as JointMode}}};
use std::collections::{BTreeMap,BTreeSet};
fn patrol_frame()->HostSnapshot{
    frame(vec![unit(20,Kind::Sea,p(8,10),Action::Patrol{goal:p(20,10),post:p(12,10)})],vec![])
}
fn orphan_frame()->HostSnapshot{
    let mut a=unit(20,Kind::Sortie,p(12,10),Action::Recover{pad:pad()});
    a.native.landed=false;a.native.ammo=0;a.pad=None;
    frame(vec![a],vec![])
}
fn fighter(n:i64,domain:TargetDomain,at:Post,attacking:bool)->Fighter{
    Fighter{id:id(n),ty:70,at,domain,hp:1000,cost:1000,idle:!attacking,attacking}
}
fn shore()->(t::Frame,Directive){
    let mut target=c(95,40,10);target.domain=TargetDomain::Land;target.building=true;
    let mut fighters=(20..24).map(|n|fighter(n,TargetDomain::Land,p(33,10),n<22)).collect::<Vec<_>>();
    fighters.push(fighter(24,TargetDomain::Sea,p(34,10),false));
    let frame=t::Frame{at:10,contacts_complete:true,fighters_complete:true,contacts:vec![target],fighters,..Default::default()};
    let d=Directive{at:10,phase:Phase::Commit,mode:CampaignMode::Commit,targets:vec![(target.id,target.ty)],
        owners:BTreeMap::new(),size:10,minimum:8};
    (frame,d)
}
#[test]
fn shore_support_needs_current_campaign_and_pressure(){
    let (mut f,d)=shore();let protected=BTreeSet::new();
    assert_eq!(joint::select(&f,Some(&d),&protected,false).unwrap().mode,JointMode::ShoreSupport);
    assert!(joint::select(&f,None,&protected,false).is_none());
    let mut old=d.clone();old.at=9;
    assert!(joint::select(&f,Some(&old),&protected,false).is_none());
    f.fighters[0].attacking=false;
    assert!(joint::select(&f,Some(&d),&protected,false).is_none());
}
#[test]
fn shore_support_respects_specialist_target_and_partial_force(){
    let (mut f,d)=shore();let protected=BTreeSet::from([95]);
    assert!(joint::select(&f,Some(&d),&protected,false).is_none());
    f.fighters_complete=false;
    assert!(joint::select(&f,Some(&d),&BTreeSet::new(),false).is_none());
}
#[test]
fn visible_core_defense_can_override_partial_offense(){
    let (mut f,d)=shore();f.contacts_complete=false;f.fighters_complete=false;
    f.cores.push(Core{id:id(1),ty:1,at:p(39,10),role:Role::Yard});
    let focus=joint::select(&f,Some(&d),&BTreeSet::new(),false).unwrap();
    assert_eq!(focus.mode,JointMode::Defense);assert_eq!(focus.target.id,95);
}
#[test]
fn sea_control_needs_two_current_local_hulls(){
    let mut f=t::Frame{at:1,contacts_complete:true,fighters_complete:true,contacts:vec![c(91,30,10)],
        fighters:vec![fighter(20,TargetDomain::Sea,p(25,10),false),fighter(21,TargetDomain::Sea,p(25,11),false)],..Default::default()};
    assert_eq!(joint::select(&f,None,&BTreeSet::new(),false).unwrap().mode,JointMode::SeaControl);
    f.fighters[1].hp=699;assert!(joint::select(&f,None,&BTreeSet::new(),false).is_none());
}
#[test]
fn actual_joint_focus_admits_two_hulls_but_not_third(){
    let target=c(91,40,10);
    let mut f=frame((20..23).map(|n|unit(n,Kind::Sea,p(35,n as u16),Action::Fire{target})).collect(),vec![target]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    for _ in 0..3{
        f.aux_production.theater=Some(t::Frame{at:f.now,contacts_complete:true,fighters_complete:true,contacts:vec![target],
            fighters:(20..23).map(|n|fighter(n,TargetDomain::Sea,p(35,n as u16),false)).collect(),..Default::default()});
        r.advance(&f,&mut s);
        assert_eq!(r.joint_focus(f.now).map(|j|j.mode),Some(JointMode::SeaControl));
        tick(&mut f,60);
    }
    assert_eq!(s.orders.len(),2);assert_eq!(r.mobility_priority().len(),2);
    assert!(r.joint_focus(f.now).is_none());
}
#[test]
fn exclusive_non_joint_contact_remains_single(){
    let target=c(91,40,10);
    let mut f=frame((20..22).map(|n|unit(n,Kind::Sea,p(35,n as u16),Action::Fire{target})).collect(),vec![target]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,60);r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
}
#[test]
fn patrol_is_position_only_and_needs_complete_sample(){
    let mut f=patrol_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    op(&mut f).complete=false;r.advance(&f,&mut s);assert!(s.orders.is_empty());
    tick(&mut f,60);op(&mut f).complete=true;r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert_eq!(r.mobility_patrol_goals(f.now),vec![(id(20),p(20,10))]);
    assert!(matches!(s.orders[0].1,Order::Mobility{action:Action::Patrol{..},..}));
}
#[test]
fn patrol_requires_exact_arrival_and_marks_revisit_only_at_goal(){
    let mut f=patrol_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);
    for (x,next) in [(12,16),(16,20)]{
        tick(&mut f,60);u(&mut f).at=p(x,10);u(&mut f).choices.clear();r.advance(&f,&mut s);
        assert!(r.mobility_patrol_recent(f.now).is_empty());
        tick(&mut f,60);u(&mut f).choices=vec![Choice{action:Action::Patrol{goal:p(20,10),post:p(next,10)},utility:80}];
        r.advance(&f,&mut s);
    }
    tick(&mut f,60);u(&mut f).at=p(20,10);u(&mut f).choices.clear();r.advance(&f,&mut s);
    assert!(r.mobility_patrol_goals(f.now).is_empty());assert_eq!(r.mobility_patrol_recent(f.now),vec![p(20,10)]);
}
#[test]
fn orphan_recovery_requires_repeated_stationary_current_witness(){
    let mut f=orphan_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
    tick(&mut f,60);r.advance(&f,&mut s);assert!(s.orders.is_empty());
    tick(&mut f,60);r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert!(matches!(s.orders[0].1,Order::Mobility{action:Action::Recover{..},..}));
}
#[test]
fn orphan_watch_gap_or_motion_resets_dwell(){
    let mut f=orphan_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,181);r.advance(&f,&mut s);
    tick(&mut f,120);u(&mut f).at=p(13,10);r.advance(&f,&mut s);
    assert!(s.orders.is_empty());tick(&mut f,120);r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
}
#[test]
fn orphan_enter_and_landing_without_reload_are_not_completion(){
    let mut f=orphan_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,120);r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Return;u(&mut f).native.destination=pad().id.native;
    u(&mut f).choices.clear();r.advance(&f,&mut s);assert_eq!(r.mobility_priority(),vec![id(20)]);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Idle;u(&mut f).native.destination=0;
    u(&mut f).native.landed=true;u(&mut f).at=pad().at;u(&mut f).pad=Some(pad());r.advance(&f,&mut s);
    assert_eq!(r.mobility_priority(),vec![id(20)]);
    tick(&mut f,60);u(&mut f).native.ammo=2;r.advance(&f,&mut s);assert!(r.mobility_priority().is_empty());
}
#[test]
fn orphan_recovery_rejects_missing_or_wrong_airport(){
    let mut f=orphan_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,120);f.assets.iter_mut().find(|a|a.id==pad().id).unwrap().ready=false;
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
    tick(&mut f,60);f.assets.iter_mut().find(|a|a.id==pad().id).unwrap().ready=true;
    let wrong=Pad{at:p(5,4),..pad()};u(&mut f).choices[0].action=Action::Recover{pad:wrong};
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]
fn launch_hold_is_released_after_witnessed_orphan_not_marked_success(){
    let mut f=launch_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Attack;u(&mut f).native.target=91;
    u(&mut f).native.ammo=1;u(&mut f).native.landed=false;u(&mut f).pad=None;u(&mut f).choices.clear();r.advance(&f,&mut s);
    tick(&mut f,60);u(&mut f).native.intent=Intent::Idle;u(&mut f).native.target=0;r.advance(&f,&mut s);
    tick(&mut f,120);r.advance(&f,&mut s);
    assert!(r.mobility_priority().is_empty());assert_eq!(s.orders.len(),1);
}
#[test]
fn recovery_escape_may_exit_current_disc_but_not_enter_new_one(){
    let h=[(p(8,10),4)];
    assert!(m::escape_clear(p(10,10),p(16,10),&h));
    assert!(!m::escape_clear(p(10,10),p(1,10),&h));
    assert!(!m::escape_clear(p(10,10),p(11,10),&h));
    assert!(!m::escape_clear(p(10,10),p(16,10),&[(p(8,10),4),(p(14,10),1)]));
}
#[test]
fn incomplete_manifest_is_unknown_not_a_cargo_change(){
    let mut f=ferry_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,60);
    u(&mut f).cargo_complete=false;u(&mut f).cargo.clear();u(&mut f).choices.clear();
    r.advance(&f,&mut s);assert_eq!(r.mobility_priority(),vec![id(20)]);assert_eq!(r.mobility_ferry_goals(),vec![(id(20),anchor())]);
}
#[test]
fn joint_focus_breaks_ties_inside_direct_fire_priority_class(){
    let focus=c(91,40,10);let different=c(92,70,10);
    let mut a=unit(20,Kind::Sea,p(35,10),Action::Fire{target:focus});
    a.choices.push(Choice{action:Action::Fire{target:different},utility:10000});
    let mut b=unit(21,Kind::Sea,p(35,11),Action::Fire{target:focus});b.choices.clear();
    let mut f=frame(vec![a,b],vec![focus,different]);
    f.aux_production.theater=Some(t::Frame{at:f.now,contacts_complete:true,fighters_complete:true,
        contacts:vec![focus,different],fighters:vec![fighter(20,TargetDomain::Sea,p(35,10),false),
            fighter(21,TargetDomain::Sea,p(35,11),false)],..Default::default()});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert!(matches!(s.orders[0].1,Order::Mobility{action:Action::Fire{target},..} if target==focus));
}
