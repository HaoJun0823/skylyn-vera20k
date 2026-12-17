use skylyn::{core::*,ra2::{*,ability::{AbilityId,LaunchAttempt},chrono_ops::*,l0::chrono::{ChronoSurvey,Landing}}};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn k<T>(v:T)->Fact<T>{Fact::Known(v)}
fn pair()->Pair{Pair{source:id(1),select:AbilityId(10),warp:AbilityId(11)}}
fn request()->Request{Request{pair:pair(),source_cell:CellKey(2),destination_cell:CellKey(102),
    target:id(9),min_score:1,deadline:450,no_progress_limit:300}}
fn setup()->World{
    let r=request();
    let mut w=World{tick:1,..Default::default()};w.authority.epoch=1;
    w.authority.allowed.insert((id(1),Domain::Abilities));
    let mut members=BTreeMap::new();let mut source_members=BTreeMap::new();let mut combat=BTreeMap::new();
    for (n,x) in [(2,10),(3,11)]{
        let a=id(n);w.authority.allowed.insert((a,Domain::Forces));
        w.actors.insert(a,UnitFacts{position:k(CellKey(n)),xy:Some((x,10)),movement:k(BTreeSet::from([Mode::Native]))});
        let mut c=CombatActor::default();c.native_target=k(None);c.contacts.insert(r.target,FireContact{compatible:k(true),in_range:k(false)});combat.insert(a,c);
        members.insert(a,Landing{origin:(x as u16,10),landing:(x as u16+40,50),native_origin:CellKey(n),native_landing:CellKey(n+100),
            compatible:k(true),safe:k(true),unoccupied:k(true),approach:k(true),saved:k(40),points:k(300)});
        source_members.insert(a,SourceMember{eligible:k(true),mechanical_ground:k(true),cargo_free:k(true),
            manual:k(false),warping:k(false),native_destination:k(None),native_target:k(None)});
    }
    w.combat=Some(CombatFrame{observed_at:1,targets:BTreeMap::from([(r.target,TargetPresence::Hostile{xy:(60,50),health:k(300)})]),actors:combat});
    let landings=members.keys().map(|&a|(a,LandingProof{visible:k(true),playfield:k(true),walkable:k(true),connected:k(true),control_safe:k(true)})).collect();
    let c=Candidate{source_cell:r.source_cell,destination_cell:r.destination_cell,extent:(100,100),landings,affected:members.keys().copied().collect(),
        source_members,target_invulnerable:k(false),target_protected:k(false),
        survey:ChronoSurvey{observed_at:1,source:(10,10),destination:(50,50),target:r.target,target_cell:(60,50),
            home:Some((0,10)),source_admitted:k(true),destination_admitted:k(true),target_eligible:k(true),complete:k(true),members}};
    w.chrono=Some(Frame{observed_at:1,offers:BTreeMap::from([(r.pair,Offer{pair_supported:k(true),unpaid_pair:k(true),
        source_ready:k(true),warp_ready:k(false),selected:k(None),candidates:vec![c]})]),
        receipts:vec![],arrivals:vec![],arrival_state:BTreeMap::new()});
    w
}
fn offer(w:&mut World)->&mut Offer{w.chrono.as_mut().unwrap().offers.get_mut(&pair()).unwrap()}
fn tick(w:&mut World,n:Tick){
    w.tick=n;w.combat.as_mut().unwrap().observed_at=n;
    let f=w.chrono.as_mut().unwrap();f.observed_at=n;
    for o in f.offers.values_mut(){for c in &mut o.candidates{c.survey.observed_at=n;}}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{fn submit(&mut self,a:ActorId,x:&Action)->bool{self.0.push((a,x.clone()));true}}
fn launch(w:&World,c:&mut Controller,s:&mut Sink)->(TaskId,LaunchAttempt){
    let id=c.plan_chrono(w,request()).unwrap();
    c.update(w,s,8);assert_eq!(s.0.len(),1);
    let op=c.chrono_operation(id).unwrap();assert_eq!(op.stage,Stage::SourcePending);
    (id,op.source_attempt.unwrap())
}
fn select(w:&mut World,a:LaunchAttempt,n:Tick){
    tick(w,n);
    let o=offer(w);o.source_ready=k(false);o.warp_ready=k(true);o.selected=k(Some(a));
    w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:a,observed_at:n,effect:Effect::Selected});
}
fn begin_warp(w:&mut World,c:&mut Controller,s:&mut Sink,id:TaskId,a:LaunchAttempt)->LaunchAttempt{
    select(w,a,16);c.update(w,s,8);
    let op=c.chrono_operation(id).unwrap();assert_eq!(op.stage,Stage::WarpPending);
    assert_eq!(s.0.len(),2);let warp=op.warp_attempt.unwrap();
    assert_eq!(warp.ability,pair().warp);assert_ne!(warp.task,a.task);warp
}
fn arrive(w:&mut World,a:LaunchAttempt,actors:&[ActorId]){
    tick(w,46);
    let f=w.chrono.as_mut().unwrap();
    for &actor in actors{
        let x=if actor==id(2){50}else{51};
        let u=w.actors.get_mut(&actor).unwrap();u.position=k(CellKey(actor.native+100));u.xy=Some((x,50));
        f.arrival_state.insert(actor,ArrivalState{warping:k(false),eligible:k(true),native_attack_target:k(None)});
        f.arrivals.push(ArrivalReceipt{attempt:a,actor,observed_at:46,origin:CellKey(actor.native),landing:CellKey(actor.native+100)});
    }
}
fn started(w:&mut World,a:LaunchAttempt){
    tick(w,31);let o=offer(w);o.selected=k(None);o.warp_ready=k(false);
    w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:a,observed_at:31,effect:Effect::Started});
}
#[test]
fn two_clicks_and_actual_all_arrivals_then_fixed_attack(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (op,a)=launch(&w,&mut c,&mut s);let b=begin_warp(&mut w,&mut c,&mut s,op,a);
    started(&mut w,b);c.update(&w,&mut s,8);
    assert_eq!(c.chrono_operation(op).unwrap().stage,Stage::Arriving);assert_eq!(s.0.len(),2);
    arrive(&mut w,b,&[id(2),id(3)]);c.update(&w,&mut s,8);
    assert_eq!(c.chrono_operation(op).unwrap().stage,Stage::Completed);
    assert_eq!(s.0.iter().filter(|(_,x)|matches!(x,Action::Attack{target} if *target==request().target)).count(),2);
}
#[test]
fn source_command_acceptance_is_not_selection(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (id,a)=launch(&w,&mut c,&mut s);
    tick(&mut w,16);offer(&mut w).selected=k(Some(a));offer(&mut w).warp_ready=k(true);
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);assert_eq!(c.chrono_operation(id).unwrap().stage,Stage::SourcePending);
}
#[test]
fn selection_receipt_does_not_replace_native_source_state(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (id,a)=launch(&w,&mut c,&mut s);select(&mut w,a,16);
    offer(&mut w).selected=Fact::Unknown;c.update(&w,&mut s,8);
    assert_eq!(s.0.len(),1);assert_eq!(c.chrono_operation(id).unwrap().stage,Stage::Selected);
}
#[test]
fn exact_cohort_drift_or_unsafe_landing_vetoes_partner(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (_,a)=launch(&w,&mut c,&mut s);select(&mut w,a,16);
    offer(&mut w).candidates[0].affected.insert(id(4));c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    tick(&mut w,31);let p=&mut offer(&mut w).candidates[0];p.affected.remove(&id(4));p.survey.members.get_mut(&id(2)).unwrap().safe=k(false);
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
}
#[test]
fn wrong_or_paid_partner_cannot_be_planned(){
    let mut w=setup();let mut c=Controller::default();let mut r=request();r.pair.warp=r.pair.select;
    assert!(c.plan_chrono(&w,r).is_err());
    offer(&mut w).unpaid_pair=k(false);assert!(c.plan_chrono(&w,request()).is_err());
}
#[test]
fn atomic_member_reservation_and_source_lease(){
    let w=setup();let mut c=Controller::default();
    let t=c.plan(Intent{goal:Goal::Reach{cell:CellKey(99),xy:(99,10)},candidates:vec![id(3)],
        deadline:200,no_progress_limit:100},&w).unwrap();
    assert!(c.plan_chrono(&w,request()).is_err());
    assert_eq!(c.l2.holder(&Resource::Actor(id(3))),Some(t));
    assert!(c.l2.holder(&Resource::Actor(id(1))).is_none());
    assert!(c.l2.holder(&Resource::Actor(id(2))).is_none());
}
#[test]
fn partial_arrival_and_warp_started_are_not_attack_permission(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (op,a)=launch(&w,&mut c,&mut s);let b=begin_warp(&mut w,&mut c,&mut s,op,a);
    started(&mut w,b);c.update(&w,&mut s,8);
    arrive(&mut w,b,&[id(2)]);c.update(&w,&mut s,8);
    assert_eq!(c.chrono_operation(op).unwrap().confirmed,BTreeSet::from([id(2)]));assert_eq!(s.0.len(),2);
    // A physically displaced member without its exact correlated receipt is not complete.
    tick(&mut w,61);let u=w.actors.get_mut(&id(3)).unwrap();u.position=k(CellKey(103));u.xy=Some((51,50));
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),2);
}
#[test]
fn wrong_revision_receipts_do_not_start_partner(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (_,a)=launch(&w,&mut c,&mut s);
    let mut wrong=a;wrong.revision+=1;select(&mut w,wrong,16);
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
}
#[test]
fn cancellation_keeps_pending_source_quarantined_until_native_clear(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (op,a)=launch(&w,&mut c,&mut s);assert!(c.cancel_chrono(op));
    select(&mut w,a,16);c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
    assert!(c.plan_chrono(&w,request()).is_err());
    tick(&mut w,31);let o=offer(&mut w);o.selected=k(None);o.source_ready=k(true);
    w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:a,observed_at:31,effect:Effect::Cleared});
    c.update(&w,&mut s,0);assert_eq!(c.chrono_operation(op).unwrap().stage,Stage::Aborted);
    assert!(c.plan_chrono(&w,request()).is_ok());
}
#[test]
fn no_effect_warp_does_not_clear_original_selection(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (op,a)=launch(&w,&mut c,&mut s);let b=begin_warp(&mut w,&mut c,&mut s,op,a);
    tick(&mut w,31);w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:b,observed_at:31,effect:Effect::NoEffect});
    c.update(&w,&mut s,8);assert!(c.chrono_operation(op).unwrap().stopped);
    assert!(c.chrono_operation(op).unwrap().active());assert_eq!(s.0.len(),2);
}
#[test]
fn player_grant_loss_after_source_selection_never_sends_partner(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (op,a)=launch(&w,&mut c,&mut s);select(&mut w,a,16);w.authority.allowed.remove(&(id(3),Domain::Forces));
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);assert!(c.chrono_operation(op).unwrap().stopped);
}
#[test]
fn stale_chrono_frame_does_not_launch(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let op=c.plan_chrono(&w,request()).unwrap();w.tick=2;c.update(&w,&mut s,8);
    assert!(s.0.is_empty());assert_eq!(c.chrono_operation(op).unwrap().stage,Stage::Selecting);
}
#[test]
fn current_landing_requires_visible_connected_playfield_and_cell_key_consistency(){
    let mut w=setup();let mut c=Controller::default();
    offer(&mut w).candidates[0].landings.get_mut(&id(2)).unwrap().visible=Fact::Unknown;
    assert!(c.plan_chrono(&w,request()).is_err());
    let p=&mut offer(&mut w).candidates[0];p.landings.get_mut(&id(2)).unwrap().visible=k(true);
    p.survey.members.get_mut(&id(2)).unwrap().native_origin=CellKey(999);
    assert!(c.plan_chrono(&w,request()).is_err());
}
#[test]
fn capacity_wait_does_not_materialize_source_attempt(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let t=c.plan_chrono(&w,request()).unwrap();c.update(&w,&mut s,0);
    assert!(s.0.is_empty());assert_eq!(c.chrono_operation(t).unwrap().source_attempt,None);
    tick(&mut w,16);c.update(&w,&mut s,1);assert_eq!(s.0.len(),1);
}
#[test]
fn ambiguous_rejection_waits_until_exact_native_no_effect(){
    struct Reject(usize);
    impl CommandSink<Action> for Reject{fn submit(&mut self,_:ActorId,_:&Action)->bool{self.0+=1;false}}
    let mut w=setup();let mut c=Controller::default();let mut s=Reject(0);
    let t=c.plan_chrono(&w,request()).unwrap();c.update(&w,&mut s,1);
    let a=c.chrono_operation(t).unwrap().source_attempt.unwrap();assert_eq!(s.0,1);
    tick(&mut w,16);c.update(&w,&mut s,1);assert_eq!(s.0,1);
    tick(&mut w,31);w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:a,observed_at:31,effect:Effect::NoEffect});
    c.update(&w,&mut s,0);assert_eq!(c.chrono_operation(t).unwrap().stage,Stage::Aborted);
}
#[test]
fn same_tick_conflicting_selection_receipts_cannot_launch_partner(){
    let mut w=setup();let mut c=Controller::default();let mut s=Sink::default();
    let (_,a)=launch(&w,&mut c,&mut s);select(&mut w,a,16);
    w.chrono.as_mut().unwrap().receipts.push(Receipt{attempt:a,observed_at:16,effect:Effect::NoEffect});
    c.update(&w,&mut s,8);assert_eq!(s.0.len(),1);
}
