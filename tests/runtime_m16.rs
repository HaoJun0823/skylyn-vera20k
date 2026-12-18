//! M16 mock-sink contract fixtures; NOT native execution or compile evidence.
use skylyn::{core::*,ra2::{CellKey,l0::plan_policy::BuildPlanItem as Item,
    runtime::{Asset,AuxiliaryLines,HostSnapshot,Line,Order,Report,Role,Runtime,
        specialist::{*,group::{Mode,Site,Manifest,Quote}},mobility::Pad,front::rotation::Post}}};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:n as u64}}
fn p(x:u16,y:u16)->Post{Post{cell:CellKey(1+i64::from(x)+512*i64::from(y)),xy:(x,y)}}
fn who(n:i64)->Identity{Identity{id:id(n),ty:100+n}}
fn anchor()->Pad{Pad{id:id(8),ty:8,at:p(22,10)}}
fn actor(n:i64,k:Kind,at:Post)->Actor{Actor{who:who(n),at,kind:k,intent:Intent::Idle,target:0,destination:0,hp:100}}
fn manifest(raws:&[i64])->Manifest{Manifest::new(raws.iter().map(|&n|(n,who(n).ty)).collect()).unwrap()}
fn neutral()->Site{Site{mode:Mode::Garrison,raw:90,ty:190,owner:2,at:p(9,10),own:None,hp:100,cargo:None,space:-1}}
fn owned(mode:Mode,raws:&[i64],hp:u16,at:Post)->Site{
    Site{mode,raw:90,ty:190,owner:1,at,own:Some(id(90)),hp,cargo:Some(manifest(raws)),space:5-raws.len() as i64}
}
fn setup(actors:Vec<Actor>,site:Site)->HostSnapshot{
    let assets:Vec<_>=[Role::Yard,Role::Building(Item::Power),Role::Building(Item::Barracks),
        Role::Building(Item::Refinery),Role::Building(Item::Weapons),Role::Truck,Role::Building(Item::Aircraft),Role::Yard]
        .into_iter().enumerate().map(|(i,role)|Asset{id:id(i as i64+1),ty:i as i64+1,role,
            cell:if i==7{p(22,14).cell}else{p(1,10).cell},ready:true,radar:false}).collect();
    let people=actors.iter().map(|a|a.who).chain(site.own.map(|id|Identity{id,ty:site.ty})).collect::<Vec<_>>();
    let own_handles=assets.iter().map(|a|a.id.native).chain(people.iter().map(|a|a.id.native)).collect();
    let own_types=assets.iter().map(|a|(a.id,a.ty)).chain(people.iter().map(|a|(a.id,a.ty))).collect();
    let auth=Authority{epoch:1,allowed:assets.iter().map(|a|(a.id,Domain::Production))
        .chain(people.iter().map(|a|(a.id,Domain::Forces))).collect()};
    let mut f=HostSnapshot{stamp:snapshot::SnapshotStamp{tick:1,revision:1,host_generation:Fact::Unknown},
        own_handles,own_pages:1,own_types,auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),autonomous:true,power:Some(100),now:1,auth,assets,offers:vec![],cash:0,
        line:Line::Empty,site:None,district:None,front:None};
    f.aux_production.specialists=Some(Frame{at:1,complete:true,actors,carriers:vec![],targets:vec![],choices:vec![],
        groups:group::Frame{sites:vec![site],..Default::default()}});f
}
fn sf(f:&mut HostSnapshot)->&mut Frame{f.aux_production.specialists.as_mut().unwrap()}
fn tick(f:&mut HostSnapshot,d:u64){f.now+=d;f.stamp.tick=f.now;let now=f.now;sf(f).at=now;}
fn rt()->Runtime{let mut r=Runtime::new(1,1,1);r.set_transport_events(true);r.set_spy_events(true);r}
#[derive(Default)]struct Sink(Vec<(ActorId,Order)>);
impl CommandSink<Order> for Sink{fn submit(&mut self,id:ActorId,action:&Order)->bool{self.0.push((id,*action));true}}
fn away(f:&mut HostSnapshot,raw:i64){
    f.own_handles.retain(|&n|n!=raw);f.own_types.retain(|(id,_)|id.native!=raw);
    f.auth.allowed.retain(|(id,_)|id.native!=raw);sf(f).actors.retain(|a|a.who.id.native!=raw);
}
fn show_site(f:&mut HostSnapshot,site:Site){
    f.own_handles.retain(|&n|n!=site.raw);f.own_types.retain(|(id,_)|id.native!=site.raw);
    f.auth.allowed.retain(|(id,_)|id.native!=site.raw);
    if let Some(id)=site.own{f.own_handles.push(site.raw);f.own_types.push((id,site.ty));f.auth.allowed.insert((id,Domain::Forces));}
    sf(f).groups.sites=vec![site];sf(f).choices.clear();
}
fn board(f:&mut HostSnapshot,raw:i64,want:u8){
    let site=sf(f).groups.sites[0];let a=*sf(f).actors.iter().find(|a|a.who.id.native==raw).unwrap();
    let q=Quote{site,anchor:(site.mode==Mode::Ferry).then_some(anchor()),want};
    sf(f).choices=vec![Choice{who:a.who,at:a.at,action:Action::GroupBoard{q},utility:2000}];
}
fn unload(f:&mut HostSnapshot,want:u8){
    let site=sf(f).groups.sites[0];let q=Quote{site,anchor:(site.mode==Mode::Ferry).then_some(anchor()),want};
    sf(f).choices=vec![Choice{who:Identity{id:site.own.unwrap(),ty:site.ty},at:site.at,action:Action::GroupUnload{q},utility:3000}];
}
fn event(at:u64,raw:i64,k:Transfer,mode:Mode,space:i64)->TransferEvent{
    TransferEvent{at,kind:k,passenger:raw,carrier:90,space,garrison:mode==Mode::Garrison}
}
fn returned(f:&mut HostSnapshot,raw:i64,k:Kind,at:Post,fresh:bool){
    let mut a=actor(raw,k,at);if fresh{a.who.id.incarnation+=999;}
    f.own_handles.push(raw);f.own_types.push((a.who.id,a.who.ty));f.auth.allowed.insert((a.who.id,Domain::Forces));sf(f).actors.push(a);
}
fn garrison()->HostSnapshot{
    let mut f=setup(vec![actor(20,Kind::Infantry,p(8,10)),actor(21,Kind::Infantry,p(9,9))],neutral());
    board(&mut f,20,2);f
}
fn convoy()->HostSnapshot{
    let mut f=setup(vec![actor(20,Kind::Engineer,p(8,10)),actor(21,Kind::Spy,p(9,9))],owned(Mode::Ferry,&[],100,p(9,10)));
    board(&mut f,20,2);f
}
fn fill(f:&mut HostSnapshot,r:&mut Runtime,s:&mut Sink,mode:Mode){
    assert_eq!(r.advance(f,s),Report::Submitted);
    tick(f,120);away(f,20);show_site(f,owned(mode,&[20],100,p(9,10)));
    assert!(r.transport_event(event(f.now-1,20,Transfer::Entered,mode,1)));
    assert_eq!(r.advance(f,s),Report::Observed);
    tick(f,120);board(f,21,2);
    assert_eq!(r.advance(f,s),Report::Submitted);
    tick(f,120);away(f,21);show_site(f,owned(mode,&[20,21],100,p(9,10)));
    assert!(r.transport_event(event(f.now-1,21,Transfer::Entered,mode,if mode==Mode::Garrison{2}else{1})));
    assert_eq!(r.advance(f,s),Report::Observed);assert_eq!(r.group_plans()[0].manifest(),manifest(&[20,21]));
}
#[test]fn manifest_is_sorted_unique_and_bounded(){
    assert_eq!(manifest(&[21,20]),manifest(&[20,21]));
    assert!(Manifest::new(vec![(7,4),(7,5)]).is_none());
    assert!(Manifest::new(vec![(1,1),(2,2),(3,3),(4,4)]).is_none());
}
#[test]fn garrison_requires_registered_events_and_complete_domain(){
    let mut f=garrison();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,120);r.set_transport_events(true);sf(&mut f).complete=false;
    r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn garrison_rejects_transport_form_wrong_passenger_and_wrong_count(){
    let f=garrison();let mut r=rt();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    for e in [event(2,20,Transfer::Entered,Mode::Ferry,1),event(2,21,Transfer::Entered,Mode::Garrison,1),
        event(2,20,Transfer::Entered,Mode::Garrison,2),event(2,20,Transfer::Exited,Mode::Garrison,0)]{
        assert!(!r.transport_event(e));
    }
    assert!(r.group_plans().is_empty());assert_eq!(r.specialist_blocked(),vec![20,90]);
}
#[test]fn garrison_native_hint_and_missing_actor_are_not_occupancy(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    assert!(r.receipt(NativeReceipt{tick:1,subject:20,code:17,other:90,cell:0,type_id:0,result:Ok(())}));
    tick(&mut f,120);away(&mut f,20);show_site(&mut f,owned(Mode::Garrison,&[20],100,p(9,10)));
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(r.group_plans().is_empty());
}
#[test]fn garrison_event_needs_positive_exact_manifest(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,120);away(&mut f,20);show_site(&mut f,owned(Mode::Garrison,&[22],100,p(9,10)));
    assert!(r.transport_event(event(f.now-1,20,Transfer::Entered,Mode::Garrison,1)));
    assert_ne!(r.advance(&f,&mut s),Report::Observed);
    assert!(r.group_plans().is_empty());
}
#[test]fn sequential_two_person_garrison_reserves_site_and_tracks_members(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Garrison);
    assert_eq!(s.0.len(),2);assert!(r.specialist_blocked().contains(&90));assert!(!r.group_plans()[0].travel);
}
#[test]fn garrison_wont_unload_healthy_or_untracked_building(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Garrison);
    tick(&mut f,120);unload(&mut f,2);r.advance(&f,&mut s);assert_eq!(s.0.len(),2);
    let mut f=setup(vec![],owned(Mode::Garrison,&[20,21],50,p(9,10)));unload(&mut f,2);
    let mut other=rt();other.advance(&f,&mut s);assert_eq!(s.0.len(),2);
}
#[test]fn garrison_death_or_partial_return_cannot_satisfy_evacuation(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Garrison);
    tick(&mut f,120);show_site(&mut f,owned(Mode::Garrison,&[20,21],50,p(9,10)));unload(&mut f,2);
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);show_site(&mut f,neutral());
    assert!(r.transport_event(event(f.now-1,20,Transfer::Exited,Mode::Garrison,1)));
    assert!(r.transport_event(event(f.now-1,21,Transfer::Exited,Mode::Garrison,0)));
    returned(&mut f,20,Kind::Infantry,p(8,10),true);
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(!r.group_plans().is_empty());
}
#[test]fn garrison_needs_every_exit_and_fresh_own_actor_then_releases_group(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Garrison);
    tick(&mut f,120);show_site(&mut f,owned(Mode::Garrison,&[20,21],50,p(9,10)));unload(&mut f,2);
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);show_site(&mut f,neutral());
    returned(&mut f,20,Kind::Infantry,p(8,10),true);returned(&mut f,21,Kind::Infantry,p(9,9),true);
    assert!(r.transport_event(event(f.now-1,20,Transfer::Exited,Mode::Garrison,1)));
    assert_ne!(r.advance(&f,&mut s),Report::Observed);tick(&mut f,120);
    assert!(r.transport_event(event(f.now-1,21,Transfer::Exited,Mode::Garrison,0)));
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.group_plans().is_empty());
}
#[test]fn convoy_secondary_carrier_requires_current_grant(){
    let mut f=convoy();f.auth.allowed.remove(&(id(90),Domain::Forces));
    let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.0.is_empty());
}
#[test]fn two_specialists_board_then_seed_exact_m06_convoy_goal(){
    let mut f=convoy();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Ferry);
    assert!(r.group_plans()[0].travel);
    assert_eq!(r.mobility_ferry_goals(),vec![(id(90),anchor())]);assert!(!r.specialist_blocked().contains(&90));
}
#[test]fn convoy_requires_destination_and_exact_tracked_cargo(){
    let mut f=convoy();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Ferry);
    tick(&mut f,120);unload(&mut f,2);r.advance(&f,&mut s);assert_eq!(s.0.len(),2);
    tick(&mut f,120);show_site(&mut f,owned(Mode::Ferry,&[20,22],100,anchor().at));unload(&mut f,2);
    r.advance(&f,&mut s);assert_eq!(s.0.len(),2);assert!(r.group_plans().is_empty());
}
#[test]fn convoy_unload_reconciles_all_returned_members_and_clears_goal(){
    let mut f=convoy();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Ferry);
    tick(&mut f,120);show_site(&mut f,owned(Mode::Ferry,&[20,21],100,anchor().at));unload(&mut f,2);
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);tick(&mut f,120);show_site(&mut f,owned(Mode::Ferry,&[],100,anchor().at));
    returned(&mut f,20,Kind::Engineer,p(21,10),true);returned(&mut f,21,Kind::Spy,p(23,10),true);
    for n in [20,21]{assert!(r.transport_event(event(f.now-1,n,Transfer::Exited,Mode::Ferry,1)));}
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.group_plans().is_empty());
    assert!(r.mobility_ferry_goals().is_empty());
}
#[test]fn timeout_and_suspension_retain_exact_group_raw_quarantine(){
    let mut f=garrison();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);tick(&mut f,1000);
    sf(&mut f).choices.clear();r.advance(&f,&mut s);
    let mut state=r.suspend_production();assert!(state.transport_event(event(f.now+1,20,Transfer::Entered,Mode::Garrison,1)));
    let mut next=rt();next.restore_production(state);tick(&mut f,120);
    assert_eq!(next.specialist_blocked(),vec![20,90]);away(&mut f,20);
    show_site(&mut f,owned(Mode::Garrison,&[20],100,p(9,10)));
    assert_eq!(next.advance(&f,&mut s),Report::Observed);assert_eq!(s.0.len(),1);
}
#[test]fn enemy_capture_needs_exact_live_ownership_then_records_prize(){
    let mut f=setup(vec![actor(20,Kind::Engineer,p(8,10))],neutral());
    let t=Target{raw:90,ty:190,owner:2,at:p(9,10),hp:100,strength:400,kind:TargetKind::EnemyCapture,own:None};
    sf(&mut f).targets=vec![t];sf(&mut f).choices=vec![Choice{who:who(20),at:p(8,10),action:Action::Capture{target:t},utility:900}];
    let mut r=rt();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);away(&mut f,20);sf(&mut f).targets.clear();sf(&mut f).choices.clear();
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(r.captured_sites(f.now).is_empty());
    tick(&mut f,120);show_site(&mut f,owned(Mode::Garrison,&[],100,p(9,10)));
    sf(&mut f).targets=vec![Target{owner:1,own:Some(id(90)),..t}];
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.captured_sites(f.now)[0].id,id(90));
    assert!(r.captured_sites(f.now+3600).is_empty());
}
