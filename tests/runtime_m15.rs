//! M15 offline Runtime/Gateway fixtures; mock submissions are NOT native
//! effects. All sight, force, and cell observations are explicit inputs.
use skylyn::{core::*,ra2::{CellKey,l0::{campaign_policy::Phase,plan_policy::BuildPlanItem as Item},runtime::{
    Asset,AuxiliaryLines,HostSnapshot,Line,Order,Role,Runtime,
    campaign::{self,Kind,Mode,Sight},theater::{self,Core,Fighter},mobility::{Contact as Enemy,TargetDomain},
    front::{Contact,Front,Unit,rotation::Post,tactical::{Incoming,Maneuver,Mission,NativeIntent,Pair,Ring,Slice,Victim}},
}}};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{xy:(x,y),cell:CellKey(1+i64::from(x)+512*i64::from(y))}}
fn contact(n:i64,x:u16,y:u16,building:bool,kind:Kind)->Sight{
    Sight{owner:1000,kind,contact:Enemy{id:n,ty:900+n,hp:200,at:p(x,y),building,domain:TargetDomain::Land}}
}
fn land(c:Sight)->Contact{Contact{target:c.contact.id,ty:c.contact.ty,hp:c.contact.hp,cell:c.contact.at.cell,xy:c.contact.at.xy,building:c.contact.building}}
fn actor(n:i64,x:u16,y:u16)->Unit{
    let at=p(x,y);Unit{id:id(n),ty:70,xy:at.xy,cell:at.cell,idle:true,firing:false,target:None,hp:1000,interruptible:true,
        posts:vec![],native:Some(NativeIntent{mission:Mission::Idle,target:0,destination:0,weapon_ready:Some(true),target_in_range:None,can_fire:None}),tactical:None}
}
fn sync_census(f:&mut HostSnapshot){
    f.own_types=f.assets.iter().map(|a|(a.id,a.ty)).chain(f.front.as_ref().unwrap().units.iter().map(|u|(u.id,u.ty))).collect();
    f.own_handles=f.own_types.iter().map(|(a,_)|a.native).collect();
    f.auth.allowed=f.assets.iter().map(|a|(a.id,Domain::Production)).chain(f.front.as_ref().unwrap().units.iter().map(|u|(u.id,Domain::Forces))).collect();
}
fn snap(n:usize,contacts:&[Sight])->HostSnapshot{
    let assets=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+100,role,cell:p(1,10).cell,ready:true,radar:false}).collect();
    let mut units=vec![actor(20,2,10),actor(21,3,10)];
    for i in 0..n{units.push(actor(22+i as i64,30+i as u16/3,8+i as u16%3));}
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},own_handles:vec![],
        own_pages:1,own_types:vec![],auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),autonomous:true,power:Some(100),now:1,auth:Authority{epoch:1,allowed:Default::default()},
        assets,offers:vec![],cash:0,line:Line::Empty,site:None,district:None,
        front:Some(Front{points:vec![],units,bases:vec![(1,10)],contacts:vec![],complete:true,scout_seen:vec![]})};
    sync_census(&mut f);update(&mut f,1,contacts);f
}
fn update(f:&mut HostSnapshot,now:Tick,contacts:&[Sight]){
    f.now=now;f.stamp.tick=now;f.stamp.revision=now;
    let front=f.front.as_mut().unwrap();
    front.contacts=contacts.iter().copied().filter(|s|s.contact.domain==TargetDomain::Land).map(land).collect();
    front.scout_seen.clear();
    for u in &mut front.units{
        let pairs=front.contacts.iter().copied().map(|c|Pair{victim:Victim{contact:c,ty:c.ty},hp:c.hp,
            answer:Some(Ring{minimum:0,maximum:4*256,volley:50_000,rate90:50_000}),incoming:Incoming::None,shooting_me:false}).collect();
        u.tactical=Some(Slice{observed_at:now,origin:u.cell,single_weapon:true,hazards_complete:true,pairs,extra_threats:vec![],
            posts:vec![p(u.xy.0+4,u.xy.1),p(u.xy.0.saturating_sub(4),u.xy.1)]});
    }
    let fighters=front.units.iter().map(|u|Fighter{id:u.id,ty:u.ty,at:Post{cell:u.cell,xy:u.xy},domain:TargetDomain::Land,
        hp:u.hp,cost:600,idle:u.idle,attacking:false}).collect();
    let cores=f.assets.iter().filter(|a|matches!(a.role,Role::Yard|Role::Building(Item::Refinery|Item::Weapons)))
        .map(|a|Core{id:a.id,ty:a.ty,at:Post{cell:a.cell,xy:if a.id.native==9{(1,60)}else{(1,10)}},role:a.role}).collect();
    f.aux_production.theater=Some(theater::Frame{at:now,contacts_complete:true,fighters_complete:true,
        contacts:contacts.iter().map(|s|s.contact).collect(),cores,fighters,..Default::default()});
    f.aux_production.campaign=Some(campaign::Frame{at:now,complete:true,sightings:contacts.to_vec()});
}
#[derive(Default)]struct Sink(Vec<(ActorId,Order)>);
impl CommandSink<Order> for Sink{fn submit(&mut self,id:ActorId,action:&Order)->bool{self.0.push((id,*action));true}}
fn mode(r:&Runtime,now:Tick)->Mode{r.campaign_directive(now).unwrap().mode}
fn campaign_target(r:&Runtime,now:Tick)->Option<(i64,i64)>{r.campaign_directive(now).unwrap().targets.first().copied()}

#[test]
fn m15_stage_before_commit_and_live_formation_submission(){
    let c=contact(90,70,10,true,Kind::Production);
    let mut f=snap(11,&[c]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert_eq!(mode(&r,1),Mode::Stage);
    assert!(s.0.is_empty());assert!(!r.combat_objectives().is_empty());
    update(&mut f,181,&[c]);r.advance(&f,&mut s);
    assert_eq!(r.campaign_directive(181).unwrap().phase,Phase::Stockpile);assert!(s.0.is_empty());
    update(&mut f,211,&[c]);r.advance(&f,&mut s);
    assert_eq!(mode(&r,211),Mode::Commit);
    assert!(s.0.iter().any(|(a,o)|a.native>=22&&matches!(o,Order::CombatMove{style:Maneuver::Close,..})));
    assert!(!r.combat_objectives().iter().any(|(a,_)|a.native==20||a.native==21));
}
#[test]
fn m15_partial_sight_never_launches_strategic_wave(){
    let c=contact(90,70,10,true,Kind::Production);let mut f=snap(11,&[c]);
    f.aux_production.campaign.as_mut().unwrap().complete=false;
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(mode(&r,1),Mode::Hold);assert!(r.combat_objectives().is_empty());assert!(s.0.is_empty());
}
#[test]
fn m15_region_pressure_changes_current_target_order(){
    let near=contact(90,60,10,true,Kind::Production);
    let gun=contact(91,61,10,true,Kind::StaticThreat);
    let away=contact(92,100,60,true,Kind::Production);
    let mut f=snap(11,&[near,gun,away]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(campaign_target(&r,1),Some((92,992)));
    assert!(r.campaign_regions().get(&(2,0)).unwrap().memory_pressure>r.campaign_regions().get(&(4,2)).unwrap().memory_pressure);
    // Missing current threat is not automatically safe: retain decaying memory.
    update(&mut f,181,&[near,away]);r.advance(&f,&mut s);
    assert_eq!(campaign_target(&r,181),Some((92,992)));
}
#[test]
fn m15_lost_sight_recon_coordinate_not_attack_target_then_recheck(){
    let c=contact(90,70,10,true,Kind::Production);let mut f=snap(11,&[c]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    update(&mut f,301,&[]);r.advance(&f,&mut s);assert_eq!(campaign_target(&r,301),None);
    assert_eq!(r.campaign_recon_sites(301),vec![c.contact.at]);
    assert!(r.campaign_regions().get(&(2,0)).unwrap().hostile_assets>0);
    assert!(s.0.iter().all(|(_,o)|!matches!(o,Order::Engage{..}|Order::CombatMove{..})));
    update(&mut f,331,&[]);f.front.as_mut().unwrap().scout_seen.push(c.contact.at.cell);
    f.aux_production.campaign.as_mut().unwrap().complete=false;r.advance(&f,&mut s);
    assert!(r.campaign_regions().get(&(2,0)).unwrap().hostile_assets>0);
    update(&mut f,361,&[]);f.front.as_mut().unwrap().scout_seen.push(c.contact.at.cell);r.advance(&f,&mut s);
    assert_eq!(r.campaign_regions().get(&(2,0)).unwrap().hostile_assets,0);
    assert!(r.campaign_recon_sites(361).is_empty());
}
#[test]
fn m15_mobile_memory_decays_without_global_death_inference(){
    let c=contact(90,70,10,false,Kind::Combat);let mut f=snap(3,&[c]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    let start=r.campaign_regions().get(&(2,0)).unwrap().memory_pressure;
    update(&mut f,500,&[]);r.advance(&f,&mut s);
    assert!(r.campaign_regions().get(&(2,0)).unwrap().memory_pressure<start);
    update(&mut f,901,&[]);r.advance(&f,&mut s);
    assert!(!r.campaign_regions().contains_key(&(2,0)));assert_eq!(mode(&r,901),Mode::Hold);
}
#[test]
fn m15_cleanup_dwell_uses_reduced_cohort_for_current_miner(){
    let factory=contact(90,140,60,true,Kind::Production);let miner=contact(91,70,10,false,Kind::Miner);
    let mut f=snap(4,&[factory]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    for now in [31,121]{update(&mut f,now,&[miner]);r.advance(&f,&mut s);assert_ne!(mode(&r,now),Mode::Cleanup);}
    // Ordinary non-tactical frame does not magically assert an empty scene.
    update(&mut f,151,&[miner]);f.aux_production.campaign=None;f.aux_production.theater=None;
    f.front=None;r.advance(&f,&mut s);
    f.front=Some(snap(4,&[]).front.unwrap());
    update(&mut f,211,&[miner]);r.advance(&f,&mut s);
    assert_eq!(mode(&r,211),Mode::Cleanup);
    assert_eq!(r.combat_objectives().iter().filter(|(_,raw)|*raw==91).count(),4);
    assert!(s.0.iter().any(|(_,o)|matches!(o,Order::CombatMove{victim,style:Maneuver::Close,..} if victim.contact.target==91)));
}
#[test]
fn m15_unknown_or_armed_contact_blocks_cleanup_and_restarts_dwell(){
    let factory=contact(90,140,60,true,Kind::Production);let miner=contact(91,70,10,false,Kind::Miner);
    let unknown=contact(92,73,10,true,Kind::Unknown);
    let mut f=snap(4,&[factory]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    for now in [31,121,211,301]{update(&mut f,now,&[miner,unknown]);r.advance(&f,&mut s);assert_ne!(mode(&r,now),Mode::Cleanup);}
    update(&mut f,391,&[miner]);r.advance(&f,&mut s);assert_ne!(mode(&r,391),Mode::Cleanup);
}
#[test]
fn m15_separate_home_without_reserves_prevents_expedition(){
    let c=contact(90,90,10,true,Kind::Production);let mut f=snap(15,&[c]);
    f.assets.push(Asset{id:id(9),ty:109,role:Role::Yard,cell:p(1,60).cell,ready:true,radar:false});
    f.front.as_mut().unwrap().bases.push((1,60));sync_census(&mut f);update(&mut f,1,&[c]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(mode(&r,1),Mode::Hold);assert!(r.combat_objectives().is_empty());
}
#[test]
fn m15_invalid_metadata_cannot_nominate_unseen_target(){
    let c=contact(90,70,10,true,Kind::Production);let mut f=snap(11,&[]);
    f.aux_production.campaign.as_mut().unwrap().sightings.push(c);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert_eq!(mode(&r,1),Mode::Hold);assert!(r.campaign_regions().is_empty()||r.campaign_regions().values().all(|r|r.hostile_assets==0));
}
#[test]
fn m15_refit_after_positive_force_loss_stops_new_wave(){
    let c=contact(90,70,10,true,Kind::Production);let mut f=snap(11,&[c]);
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    for now in [1,181,211]{update(&mut f,now,&[c]);r.advance(&f,&mut s);}
    assert_eq!(mode(&r,211),Mode::Commit);
    f.front.as_mut().unwrap().units.retain(|u|u.id.native<25);sync_census(&mut f);
    update(&mut f,241,&[c]);r.advance(&f,&mut s);
    assert_eq!(r.campaign_directive(241).unwrap().phase,Phase::Refit);
    assert_eq!(mode(&r,241),Mode::Hold);
}
#[test]
fn m15_raw_reuse_replaces_old_intelligence_not_old_target_authority(){
    let a=contact(90,70,10,true,Kind::Production);
    let mut b=contact(90,100,60,true,Kind::StaticThreat);b.owner=1001;b.contact.ty=1999;
    let mut f=snap(11,&[a]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    update(&mut f,301,&[b]);r.advance(&f,&mut s);
    assert!(r.campaign_recon_sites(301).is_empty());
    assert!(!r.campaign_regions().contains_key(&(2,0)));
    assert_ne!(campaign_target(&r,301),Some((90,990)));
}

#[test]
fn m15_other_region_threat_does_not_claim_local_cleanup_is_global_victory(){
    let factory=contact(90,140,60,true,Kind::Production);
    let miner=contact(91,70,10,false,Kind::Miner);
    let army=contact(92,135,55,false,Kind::Combat);
    let mut f=snap(4,&[factory]);let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    for now in [31,121,211]{update(&mut f,now,&[miner,army]);r.advance(&f,&mut s);}
    assert_eq!(mode(&r,211),Mode::Cleanup);
    assert_eq!(campaign_target(&r,211),Some((91,991)));
    assert!(r.campaign_regions().get(&(5,2)).unwrap().memory_pressure>0);
}
#[test]
fn m15_pending_capture_keeps_non_defensive_land_fire_off_reserved_site(){
    use skylyn::ra2::runtime::specialist as sp;
    let c=contact(90,70,10,true,Kind::Production);
    let mut f=snap(11,&[c]);
    let u=f.front.as_mut().unwrap().units.iter_mut().find(|u|u.id.native==22).unwrap();
    u.xy=(67,10);u.cell=p(67,10).cell;
    update(&mut f,1,&[c]);
    let who=sp::Identity{id:id(200),ty:1200};
    f.own_handles.push(200);f.own_types.push((who.id,who.ty));f.auth.allowed.insert((who.id,Domain::Forces));
    let target=sp::Target{raw:c.contact.id,ty:c.contact.ty,owner:c.owner,at:c.contact.at,hp:200,
        strength:400,kind:sp::TargetKind::Capture,own:None};
    let a=sp::Actor{who,at:p(69,10),kind:sp::Kind::Engineer,intent:sp::Intent::Idle,target:0,destination:0,hp:100};
    f.aux_production.specialists=Some(sp::Frame{groups:Default::default(),at:1,complete:true,actors:vec![a],carriers:vec![],targets:vec![target],
        choices:vec![sp::Choice{who,at:a.at,action:sp::Action::Capture{target},utility:500}]});
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();r.advance(&f,&mut s);
    assert!(s.0.iter().any(|(_,o)|matches!(o,Order::Specialist{..})));
    assert_eq!(r.specialist_targets(),vec![target]);
    f.aux_production.specialists=None;update(&mut f,31,&[c]);r.advance(&f,&mut s);
    assert!(s.0.iter().all(|(_,o)|!matches!(o,Order::Engage{victim,..}|Order::CombatMove{victim,..} if victim.contact.target==90)));
}
