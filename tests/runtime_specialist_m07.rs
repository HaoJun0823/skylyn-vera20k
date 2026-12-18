//! S0 contract fixtures. Mock sink reports submission, never native effects.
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
#[test]fn boarding_has_dual_participants_and_no_same_frame_repeat(){
    let f=board_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);r.advance(&f,&mut s);
    assert_eq!(s.orders.len(),1);assert_eq!(r.specialist_blocked(),vec![20,21]);
}
#[test]fn boarding_requires_event_registration_and_current_complete_projection(){
    let mut f=board_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);tick(&mut f,1);r.set_transport_events(true);sf(&mut f).complete=false;
    r.advance(&f,&mut s);tick(&mut f,1);sf(&mut f).complete=true;sf(&mut f).at=1;
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]fn board_cannot_seize_unauthorized_secondary_carrier(){
    let mut f=board_frame();f.auth.allowed.remove(&(id(21),Domain::Forces));
    let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]fn native_accepted_hint_is_not_board_effect(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    assert!(r.receipt(NativeReceipt{tick:1,subject:20,code:25,other:21,cell:0,type_id:0,result:Ok(())}));
    tick(&mut f,120);boarded(&mut f);assert_ne!(r.advance(&f,&mut s),Report::Observed);
    assert!(r.specialist_trip().is_none());assert_eq!(r.specialist_blocked(),vec![20,21]);
}
#[test]fn unrelated_garrison_or_wrong_passenger_events_are_not_evidence(){
    let f=board_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    for e in [TransferEvent{garrison:true,..ev(2,Transfer::Entered)},TransferEvent{passenger:22,..ev(2,Transfer::Entered)},
        TransferEvent{carrier:22,..ev(2,Transfer::Entered)},TransferEvent{space:2,..ev(2,Transfer::Entered)},ev(0,Transfer::Entered),ev(2,Transfer::Exited)]{
        assert!(!r.transport_event(e));
    }
    assert!(r.specialist_trip().is_none());
}
#[test]fn matching_event_without_positive_actual_single_manifest_does_not_release(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,120);assert!(r.transport_event(ev(f.now-1,Transfer::Entered)));boarded(&mut f);
    sf(&mut f).carriers[0].passenger=Some(who(22));r.advance(&f,&mut s);
    assert!(r.specialist_trip().is_none());tick(&mut f,120);sf(&mut f).carriers[0].passenger=Some(who(20));
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.specialist_trip().is_some());
}
#[test]fn board_completion_seeds_exact_m06_anchor_and_releases_pair(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    assert_eq!(r.specialist_trip().unwrap().passenger,who(20));
    assert_eq!(r.mobility_ferry_goals(),vec![(id(21),anchor())]);assert!(r.specialist_blocked().is_empty());
}
#[test]fn unload_needs_tracked_trip_not_preloaded_cargo(){
    let mut f=board_frame();boarded(&mut f);unload_frame(&mut f);
    let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]fn unload_requires_current_landing_and_exact_anchor(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    unload_frame(&mut f);sf(&mut f).carriers[0].landing=false;r.advance(&f,&mut s);
    tick(&mut f,120);sf(&mut f).carriers[0].landing=true;sf(&mut f).carriers[0].at=p(21,10);
    r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);
}
#[test]fn unload_completes_only_with_exit_and_fresh_own_incarnation(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    unload_frame(&mut f);assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);assert!(r.transport_event(ev(f.now-1,Transfer::Exited)));returned(&mut f,true);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.specialist_trip().is_none());
    assert!(r.mobility_ferry_goals().is_empty());assert!(r.specialist_blocked().is_empty());assert_eq!(s.orders.len(),2);
}
#[test]fn unload_zero_count_and_original_incarnation_do_not_prove_delivery(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    unload_frame(&mut f);r.advance(&f,&mut s);tick(&mut f,120);returned(&mut f,false);
    assert!(r.transport_event(ev(f.now-1,Transfer::Exited)));assert_ne!(r.advance(&f,&mut s),Report::Observed);
    assert!(r.specialist_trip().is_some());assert_eq!(r.specialist_blocked(),vec![21]);
}
#[test]fn unload_disappearance_without_exit_is_not_delivery(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();complete_board(&mut f,&mut r,&mut s);
    unload_frame(&mut f);r.advance(&f,&mut s);tick(&mut f,120);returned(&mut f,true);
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert!(r.specialist_trip().is_some());
}
#[test]fn timeout_and_same_house_restore_keep_guarded_raw_pair(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,1000);r.advance(&f,&mut s);assert_eq!(r.specialist_blocked(),vec![20,21]);
    let state=r.suspend_production();let mut next=rt();next.restore_production(state);
    tick(&mut f,120);next.advance(&f,&mut s);assert_eq!(next.specialist_blocked(),vec![20,21]);
    assert!(next.specialist_trip().is_none());assert_eq!(s.orders.len(),1);
}
#[test]fn capture_requires_new_positive_own_building_not_disappearance(){
    let mut f=capture_frame();let mut r=rt();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);actor_away(&mut f);sf(&mut f).targets.clear();sf(&mut f).choices.clear();
    assert_ne!(r.advance(&f,&mut s),Report::Observed);let mut t=target(TargetKind::Capture);
    t.owner=1;t.own=Some(id(91));f.own_handles.push(91);f.own_types.push((id(91),t.ty));
    tick(&mut f,120);sf(&mut f).targets.push(t);assert_eq!(r.advance(&f,&mut s),Report::Observed);
    assert!(r.specialist_blocked().is_empty());
}
#[test]fn repair_requires_prior_exact_mission_and_later_full_health(){
    let mut f=repair_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,120);sf(&mut f).actors[0].intent=Intent::Capture;sf(&mut f).actors[0].target=91;
    sf(&mut f).choices.clear();r.advance(&f,&mut s);
    tick(&mut f,120);actor_away(&mut f);sf(&mut f).targets[0].hp=400;
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.specialist_blocked().is_empty());
}
#[test]fn healed_building_alone_is_not_engineer_transaction_confirmation(){
    let mut f=repair_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,120);actor_away(&mut f);sf(&mut f).targets[0].hp=400;sf(&mut f).choices.clear();
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.specialist_blocked(),vec![20]);
}
#[test]fn spy_disappearance_never_guesses_success_or_recruits_again(){
    let mut f=spy_frame();let mut r=rt();let mut s=Sink::default();r.advance(&f,&mut s);
    tick(&mut f,1000);actor_away(&mut f);sf(&mut f).targets.clear();sf(&mut f).choices.clear();
    assert_ne!(r.advance(&f,&mut s),Report::Observed);assert_eq!(r.specialist_blocked(),vec![20]);
    assert!(!r.specialist_recruit_allowed(Kind::Spy));assert!(r.specialist_recruit_allowed(Kind::Engineer));
}
#[test]fn staged_arrival_is_reversible_local_endpoint_not_specialist_effect(){
    let t=target(TargetKind::Capture);
    let mut f=frame(infantry(Kind::Engineer),None,Action::Stage{target:t,post:p(8,9)},vec![t]);
    let mut r=rt();let mut s=Sink::default();assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    tick(&mut f,120);sf(&mut f).actors[0].at=p(8,9);sf(&mut f).choices.clear();
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert!(r.specialist_blocked().is_empty());
}
#[test]fn local_sink_rejection_cools_without_transport_ticket(){
    let mut f=board_frame();let mut r=rt();let mut s=Sink{reject:true,..Default::default()};r.advance(&f,&mut s);
    tick(&mut f,30);r.advance(&f,&mut s);assert_eq!(s.orders.len(),1);assert!(r.specialist_trip().is_none());
}
#[test]fn copilot_or_revoked_subject_cannot_send_specialist_orders(){
    let mut f=capture_frame();let mut r=rt();let mut s=Sink::default();f.autonomous=false;
    r.advance(&f,&mut s);tick(&mut f,120);f.autonomous=true;f.auth.allowed.remove(&(id(20),Domain::Forces));
    r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
#[test]fn spied_by_pair_plus_later_consumption_confirms_entry_not_stolen_reward(){
    let mut f=spy_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);
    assert!(!r.spy_event(2,91,22));assert!(!r.spy_event(2,92,20));
    assert!(!r.spy_event(0,91,20));assert!(r.spy_event(2,91,20));
    tick(&mut f,120);sf(&mut f).choices.clear();assert_ne!(r.advance(&f,&mut s),Report::Observed);
    tick(&mut f,120);actor_away(&mut f);assert_eq!(r.advance(&f,&mut s),Report::Observed);
    assert!(r.specialist_blocked().is_empty());assert!(r.specialist_recruit_allowed(Kind::Spy));
}
#[test]fn missing_spied_by_subscription_blocks_infiltration_and_quote(){
    let f=spy_frame();let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    r.advance(&f,&mut s);assert!(s.orders.is_empty());assert!(!r.specialist_recruit_allowed(Kind::Spy));
}
fn recruit_frame()->HostSnapshot{
    use skylyn::ra2::runtime::{service::District,reinforce::{Roster,Product}};
    let mut f=board_frame();sf(&mut f).choices.clear();f.cash=4000;
    let mobile:Vec<_>=(30..34).map(|n|(id(n),70,Product::Armor)).collect();
    for &(a,t,_) in &mobile{f.own_types.push((a,t));f.own_handles.push(a.native);}
    f.district=Some(District{vehicle:Line::Empty,truck:None,fields:Default::default(),working:vec![],
        ore:None,bay_waiting:None,roster:Some(Roster{infantry:Line::Empty,reserve:Some(500),mobile,
            choices:vec![],matchup:None,held_tiers:None,native_products:vec![]})});
    f.aux_production.specialist_recruit=Some(Recruit{at:f.now,kind:Kind::Engineer,ty:710,cost:500,
        objective:target(TargetKind::Capture)});f
}
#[test]fn expert_quote_uses_shared_infantry_purchase_and_ready_collection(){
    use skylyn::ra2::runtime::reinforce::Product;
    let mut f=recruit_frame();let mut r=rt();let mut s=Sink::default();
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(s.orders[0],(id(3),Order::Train(710,Product::Infantry)));
    tick(&mut f,120);f.district.as_mut().unwrap().roster.as_mut().unwrap().infantry=Line::Ready(710);
    assert_eq!(r.advance(&f,&mut s),Report::Submitted);assert_eq!(s.orders[1],(id(3),Order::Collect(710,Product::Infantry)));
    tick(&mut f,120);f.district.as_mut().unwrap().roster.as_mut().unwrap().infantry=Line::Empty;
    f.own_types.push((id(51),710));f.own_handles.push(51);
    assert_eq!(r.advance(&f,&mut s),Report::Observed);assert_eq!(s.orders.len(),2);
}
#[test]fn expert_quote_respects_cash_reserve_staleness_and_existing_type(){
    let mut f=recruit_frame();let mut r=rt();let mut s=Sink::default();f.cash=1900;
    r.advance(&f,&mut s);tick(&mut f,120);f.cash=4000;r.advance(&f,&mut s);
    tick(&mut f,120);let now=f.now;f.aux_production.specialist_recruit.as_mut().unwrap().at=now;
    f.own_types.push((id(51),710));f.own_handles.push(51);r.advance(&f,&mut s);assert!(s.orders.is_empty());
}
