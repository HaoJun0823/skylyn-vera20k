//! M18 effect/geometry/accounting fixtures; mock sink never proves native effects.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,theater::{self as t,Core},
        mobility::{Contact,TargetDomain},ability::{self as ab,Charge,Kind,Quote,area::*},
        front::rotation::Post,reinforce::Roster,service::District}}};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn enemy(n:i64,x:u16,y:u16,building:bool)->Contact{Contact{id:n,ty:100+n,at:p(x,y),hp:300,domain:TargetDomain::Land,building}}
fn row(c:Contact,class:Class)->Row{Row{raw:c.id,ty:c.ty,at:c.at,side:Side::Enemy,class,own:None,hp:c.hp,strength:400,cost:2000,
    valuable:c.building,immune:false,mech:false,attacking:false}}
fn ownrow(o:Position,class:Class)->Row{Row{raw:o.id.native,ty:o.ty,at:o.at,side:Side::Own,class,own:Some(o.id),hp:80,strength:100,cost:900,
    valuable:false,immune:false,mech:class==Class::Vehicle,attacking:class==Class::Vehicle}}
fn position(n:i64,at:Post)->Position{Position{id:id(n),ty:100+n,at,target:0,target_cell:None,destination:0,destination_cell:None}}
fn profile(kind:Kind)->Profile{match kind{
    Kind::Missile|Kind::Storm|Kind::Mutator|Kind::Dominator=>Profile{kind,reach:3,guard:8,hold:900,damage:500,debit:0,payload:vec![]},
    Kind::Curtain=>Profile{kind,reach:1,guard:2,hold:0,damage:0,debit:0,payload:vec![]},
    Kind::Shield=>Profile{kind,reach:10,guard:10,hold:0,damage:0,debit:0,payload:vec![]},
    Kind::Reveal=>Profile{kind,reach:3,guard:3,hold:0,damage:0,debit:0,payload:vec![]},
    Kind::Delivery=>Profile{kind,reach:1,guard:8,hold:0,damage:0,debit:0,payload:vec![(140,2)]},
    _=>panic!("legacy"),
}}
fn fixture(kind:Kind)->HostSnapshot{
    let own=vec![position(1,p(10,10)),position(2,p(11,10)),position(3,p(12,10)),position(4,p(13,10)),position(5,p(14,10))];
    let roles=[Role::Yard,Role::Building(Item::Refinery),Role::Building(Item::Power),Role::Truck,Role::Building(Item::Weapons)];
    let assets=own.iter().zip(roles).map(|(o,role)|Asset{id:o.id,ty:o.ty,role,cell:o.at.cell,ready:true,radar:false}).collect::<Vec<_>>();
    let actors=own.iter().map(|o|(o.id,o.ty)).collect::<Vec<_>>();
    let auth=Authority{epoch:1,allowed:actors.iter().flat_map(|(id,_)|[(*id,Domain::Production),(*id,Domain::Forces),(*id,Domain::Abilities)]).collect()};
    let core=Core{id:id(1),ty:101,at:p(10,10),role:Role::Yard};
    let threat=enemy(91,50,50,true);
    let theater=t::Frame{at:1,contacts_complete:true,fighters_complete:true,contacts:vec![threat],cores:vec![core],..Default::default()};
    let q=Quote{kind,at:1,provider:id(5),provider_ty:105,raw:999,ty:300,type_id:4,core,threat,target:threat.at};
    let proof=Proof{at:1,center:q.target,profile:profile(kind),own,rows:vec![row(threat,Class::Building)],
        visible_complete:true,apron:true,all_visible:true,unseen:vec![],storm_clear:true};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles:actors.iter().map(|(id,_)|id.native).collect(),own_types:actors,own_pages:1,auxiliary:AuxiliaryLines::default(),
        native_land:None,defense:Default::default(),aux_production:Default::default(),autonomous:true,power:Some(100),now:1,
        auth,assets,offers:vec![],cash:20_000,line:Line::Empty,site:None,front:None,
        district:Some(District{vehicle:Line::Empty,roster:Some(Roster{infantry:Line::Empty,reserve:Some(2000),mobile:vec![],
            choices:vec![],matchup:None,held_tiers:None,native_products:vec![]}),truck:None,fields:BTreeMap::new(),
            working:vec![],ore:None,bay_waiting:None})};
    f.aux_production.theater=Some(theater);
    f.aux_production.ability=Some(ab::Frame{at:1,quote:Some(q),charge:vec![Charge{raw:999,ty:300,ready:true,percent:100}],
        proof:Some(proof),arrival_baseline:Some(f.own_handles.clone()),..Default::default()});
    f
}
fn frame(f:&HostSnapshot)->&ab::Frame{f.aux_production.ability.as_ref().unwrap()}
fn proof(f:&mut HostSnapshot)->&mut Proof{f.aux_production.ability.as_mut().unwrap().proof.as_mut().unwrap()}
fn t(f:&HostSnapshot)->&t::Frame{f.aux_production.theater.as_ref().unwrap()}
fn valid(f:&HostSnapshot)->bool{frame(f).quote.unwrap().valid(f,t(f),frame(f))}
fn score(f:&HostSnapshot,blocked:&BTreeSet<i64>)->Option<i64>{frame(f).proof.as_ref().unwrap().score(frame(f).quote.unwrap(),t(f),blocked)}
fn tick(f:&mut HostSnapshot,now:u64){
    f.now=now;f.stamp.tick=now;f.aux_production.theater.as_mut().unwrap().at=now;
    let a=f.aux_production.ability.as_mut().unwrap();a.at=now;
    if let Some(q)=a.quote.as_mut(){q.at=now;}
    if let Some(p)=a.proof.as_mut(){p.at=now;}
}
fn add_own(f:&mut HostSnapshot,o:Position,class:Class){
    f.own_handles.push(o.id.native);f.own_types.push((o.id,o.ty));f.auth.allowed.insert((o.id,Domain::Forces));
    proof(f).own.push(o);proof(f).rows.push(ownrow(o,class));
}
fn update_target(f:&mut HostSnapshot,kind:Kind,to:Post,threat:Contact){
    let a=f.aux_production.ability.as_mut().unwrap();
    let q=a.quote.as_mut().unwrap();q.kind=kind;q.threat=threat;q.target=to;
    let p=a.proof.as_mut().unwrap();p.profile=profile(kind);p.center=to;p.rows.clear();
    f.aux_production.theater.as_mut().unwrap().contacts=vec![threat];
}
fn activate(f:&mut HostSnapshot,r:&mut Runtime,s:&mut Sink){
    let q=frame(f).quote.unwrap();
    assert!(r.ability_event(f.now+1,q.type_id,q.target.cell.0));
    let next=f.now+2;tick(f,next);
    let a=f.aux_production.ability.as_mut().unwrap();a.quote=None;a.charge[0].ready=false;a.charge[0].percent=1;
    assert_eq!(r.advance(f,s),Report::Observed);
}
#[derive(Default)]struct Sink(Vec<Order>);
impl CommandSink<Order> for Sink{fn submit(&mut self,_:ActorId,o:&Order)->bool{self.0.push(*o);true}}
fn enabled()->Runtime{let mut r=Runtime::new(1,1,1);r.set_ability_events(true);r}

#[test]fn ordinary_current_strike_needs_typed_primary_and_complete_own_census(){
    let mut f=fixture(Kind::Missile);assert!(valid(&f));
    proof(&mut f).rows[0].ty+=1;assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);proof(&mut f).own.pop();assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);proof(&mut f).visible_complete=false;assert!(!valid(&f));
}
#[test]fn rejects_stale_stamp_charge_and_low_power(){
    let mut f=fixture(Kind::Missile);proof(&mut f).at=0;assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);f.aux_production.ability.as_mut().unwrap().charge[0].percent=99;assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);f.power=Some(-1);assert!(!valid(&f));
}
#[test]fn own_noncombat_actor_and_neutral_or_allied_structure_block_strike(){
    let mut f=fixture(Kind::Missile);add_own(&mut f,position(20,p(56,50)),Class::Infantry);assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);let mut r=row(enemy(92,59,50,true),Class::Building);r.side=Side::Other;
    proof(&mut f).rows.push(r);assert!(!valid(&f));
}
#[test]fn protected_target_and_active_own_intent_veto_strike(){
    let mut f=fixture(Kind::Missile);assert!(score(&f,&BTreeSet::from([91])).is_none());
    proof(&mut f).own[3].target=91;assert!(!valid(&f));
    let mut f=fixture(Kind::Missile);let o=&mut proof(&mut f).own[3];o.destination=9999;o.destination_cell=Some(p(80,80));o.at=p(20,20);
    assert!(!valid(&f));
}
#[test]fn unresolved_nonzero_own_destination_is_not_assumed_safe(){
    let mut f=fixture(Kind::Missile);proof(&mut f).own[3].destination=888;assert!(!valid(&f));
}
#[test]fn storm_already_raging_and_custom_unbounded_profile_rejected(){
    let mut f=fixture(Kind::Storm);proof(&mut f).storm_clear=false;assert!(!valid(&f));
    let mut f=fixture(Kind::Storm);proof(&mut f).profile.guard=33;assert!(!valid(&f));
}
#[test]fn mutator_needs_three_current_infantry(){
    let mut f=fixture(Kind::Mutator);let c=enemy(91,50,50,false);update_target(&mut f,Kind::Mutator,c.at,c);
    proof(&mut f).rows.push(row(c,Class::Infantry));assert!(!valid(&f));
    for i in 92..94{proof(&mut f).rows.push(row(enemy(i,51,50,false),Class::Infantry));}
    assert!(valid(&f));proof(&mut f).rows[1].immune=true;assert!(!valid(&f));
}
#[test]fn dominator_requires_cluster_not_single_expensive_target(){
    let mut f=fixture(Kind::Dominator);assert!(!valid(&f));
    for i in 92..94{proof(&mut f).rows.push(row(enemy(i,51,50,false),Class::Vehicle));}
    assert!(valid(&f));
}
#[test]fn curtain_requires_two_positive_mechanical_participants_no_organics(){
    let mut f=fixture(Kind::Curtain);let c=enemy(91,48,50,false);update_target(&mut f,Kind::Curtain,p(43,50),c);
    add_own(&mut f,position(20,p(43,50)),Class::Vehicle);add_own(&mut f,position(21,p(44,50)),Class::Vehicle);
    assert!(valid(&f));proof(&mut f).rows[1].mech=false;assert!(!valid(&f));
    proof(&mut f).rows[1].mech=true;add_own(&mut f,position(22,p(43,51)),Class::Infantry);assert!(!valid(&f));
}
#[test]fn curtain_needs_authority_and_positive_ground_apron(){
    let mut f=fixture(Kind::Curtain);let c=enemy(91,48,50,false);update_target(&mut f,Kind::Curtain,p(43,50),c);
    add_own(&mut f,position(20,p(43,50)),Class::Vehicle);add_own(&mut f,position(21,p(44,50)),Class::Vehicle);
    f.auth.allowed.remove(&(id(21),Domain::Forces));assert!(!valid(&f));
    f.auth.allowed.insert((id(21),Domain::Forces));proof(&mut f).all_visible=false;assert!(!valid(&f));
}
#[test]fn reveal_needs_positive_distinct_nonvisible_cell_within_radius(){
    let mut f=fixture(Kind::Reveal);let c=enemy(91,25,25,false);update_target(&mut f,Kind::Reveal,c.at,c);
    assert!(!valid(&f));proof(&mut f).unseen=vec![p(26,25)];assert!(valid(&f));
    proof(&mut f).unseen.push(p(26,25));assert!(!valid(&f));
    proof(&mut f).unseen=vec![p(30,30)];assert!(!valid(&f));
}
fn shield()->HostSnapshot{
    let mut f=fixture(Kind::Shield);let c=enemy(91,16,10,false);update_target(&mut f,Kind::Shield,p(10,10),c);
    f.aux_production.theater.as_mut().unwrap().contacts.push(enemy(92,15,10,false));
    let own=proof(&mut f).own.clone();
    proof(&mut f).rows=own.into_iter().map(|o|ownrow(o,Class::Building)).collect();
    proof(&mut f).rows[0].hp=19;
    f.aux_production.ability.as_mut().unwrap().core_health=vec![CoreHealth{raw:1,ty:101,at:p(10,10),hp:19,strength:100}];
    f
}
#[test]fn shield_only_after_fresh_same_core_decline_and_two_threats(){
    let mut f=shield();assert!(valid(&f));let mut r=enabled();let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.0.is_empty());
    tick(&mut f,2);proof(&mut f).rows[0].hp=15;
    f.aux_production.ability.as_mut().unwrap().core_health[0].hp=15;
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(s.0.len(),1);
    activate(&mut f,&mut r,&mut s);assert_eq!(r.ability_outcomes()[0].effect,Effect::ActivationOnly);
}
#[test]fn shield_decline_must_be_current_and_not_reused_across_suspend(){
    let mut f=shield();let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);
    let recovery=r.suspend_production();let mut r=enabled();r.restore_production(recovery);
    tick(&mut f,2);proof(&mut f).rows[0].hp=15;f.aux_production.ability.as_mut().unwrap().core_health[0].hp=15;
    r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn paid_ability_refuses_missing_reserve_and_holds_unknown_debit(){
    let mut f=fixture(Kind::Missile);proof(&mut f).profile.debit=1200;
    f.district.as_mut().unwrap().roster.as_mut().unwrap().reserve=None;
    let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
    f.district.as_mut().unwrap().roster.as_mut().unwrap().reserve=Some(2000);tick(&mut f,2);
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(r.committed(),1200);
    let mut revived=enabled();revived.restore_production(r.suspend_production());
    assert_eq!(revived.committed(),1200);
    tick(&mut f,500);revived.advance(&f,&mut s);assert_eq!(revived.committed(),1200);assert_eq!(s.0.len(),1);
}
#[test]fn charge_alone_does_not_release_paid_debt_event_plus_later_charge_does(){
    let mut f=fixture(Kind::Missile);proof(&mut f).profile.debit=1200;
    let mut r=enabled();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,2);let a=f.aux_production.ability.as_mut().unwrap();a.charge[0].ready=false;a.charge[0].percent=0;
    r.advance(&f,&mut s);assert_eq!(r.committed(),1200);
    activate(&mut f,&mut r,&mut s);assert_eq!(r.committed(),0);assert!(r.ability_outcomes().is_empty());
}
#[test]fn strike_hazard_survives_suspension_and_allows_only_outward_egress(){
    let f=fixture(Kind::Missile);let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);
    let h=r.ability_hazards(1)[0];assert!(h.conflicts(p(30,50),p(70,50)));assert!(h.conflicts(p(55,50),p(54,50)));
    assert!(!h.conflicts(p(55,50),p(56,50)));assert!(!h.conflicts(p(1,1),p(3,3)));
    let mut revived=enabled();revived.restore_production(r.suspend_production());
    assert_eq!(revived.ability_hazards(2),vec![h]);assert!(revived.ability_hazards(h.until).is_empty());
}
#[test]fn disappearing_enemy_is_not_damage_witness_later_positive_lower_hp_is(){
    let mut f=fixture(Kind::Missile);let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);activate(&mut f,&mut r,&mut s);
    tick(&mut f,4);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:4,..Default::default()}];
    r.advance(&f,&mut s);assert!(r.ability_outcomes().is_empty());
    tick(&mut f,5);let mut c=t(&f).contacts[0];c.hp=200;
    f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:5,contacts:vec![c],..Default::default()}];
    r.advance(&f,&mut s);assert_eq!(r.ability_outcomes()[0].effect,Effect::LocalDamageObserved(1));
}
#[test]fn observation_after_expiry_is_not_credited(){
    let mut f=fixture(Kind::Missile);let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);activate(&mut f,&mut r,&mut s);
    tick(&mut f,1000);let mut c=t(&f).contacts[0];c.hp=200;
    f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:1000,contacts:vec![c],..Default::default()}];
    r.advance(&f,&mut s);assert_eq!(r.ability_outcomes()[0].effect,Effect::Unverified);
}
#[test]fn reveal_later_visibility_requires_exact_probe_and_send_tick(){
    let mut f=fixture(Kind::Reveal);let c=enemy(91,25,25,false);update_target(&mut f,Kind::Reveal,c.at,c);proof(&mut f).unseen=vec![p(26,25)];
    let mut r=enabled();let mut s=Sink::default();r.advance(&f,&mut s);activate(&mut f,&mut r,&mut s);
    tick(&mut f,4);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:2,at:4,visible_cells:vec![p(26,25)],..Default::default()}];
    r.advance(&f,&mut s);assert!(r.ability_outcomes().is_empty());
    tick(&mut f,5);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:5,visible_cells:vec![p(26,25)],..Default::default()}];
    r.advance(&f,&mut s);assert_eq!(r.ability_outcomes()[0].effect,Effect::VisibilityGain(1));
}
fn delivery()->HostSnapshot{
    let mut f=fixture(Kind::Delivery);let c=enemy(91,16,10,false);update_target(&mut f,Kind::Delivery,p(2,10),c);
    let own=proof(&mut f).own.clone();proof(&mut f).rows=vec![ownrow(own[0],Class::Building),ownrow(own[1],Class::Building)];
    // Every own actor within guard must be represented, including the core.
    f
}
#[test]fn delivery_requires_manifest_baseline_and_empty_safe_apron(){
    let mut f=delivery();assert!(valid(&f));
    proof(&mut f).apron=false;assert!(!valid(&f));proof(&mut f).apron=true;
    f.aux_production.ability.as_mut().unwrap().arrival_baseline=None;let mut r=enabled();let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn delivery_only_matches_new_exact_manifest_not_old_limbo_or_partial_sample(){
    let mut f=delivery();f.aux_production.ability.as_mut().unwrap().arrival_baseline.as_mut().unwrap().push(40);
    let mut r=enabled();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);activate(&mut f,&mut r,&mut s);
    let arrival=|raw|Arrival{raw,ty:140,at:p(2,10),class:Class::Vehicle};
    tick(&mut f,4);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:4,arrivals:vec![arrival(40),arrival(41)],arrivals_complete:true,..Default::default()}];
    r.advance(&f,&mut s);assert!(r.ability_outcomes().is_empty());
    tick(&mut f,5);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:5,arrivals:vec![arrival(41),arrival(42)],arrivals_complete:false,..Default::default()}];
    r.advance(&f,&mut s);assert!(r.ability_outcomes().is_empty());
    tick(&mut f,6);f.aux_production.ability.as_mut().unwrap().samples=vec![Sample{sent:1,at:6,arrivals:vec![arrival(41),arrival(42)],arrivals_complete:true,..Default::default()}];
    r.advance(&f,&mut s);assert_eq!(r.ability_outcomes()[0].effect,Effect::MatchedArrival(2));
}
