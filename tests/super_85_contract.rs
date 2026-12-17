use skylyn::{core::*,ra2::{*,ability::*,super_ops::*,shield_ops as shield,micro::Category}};
use std::collections::{BTreeMap,BTreeSet};
fn id(n:i64)->ActorId{ActorId{session:1,native:n,incarnation:1}}
fn k<T>(v:T)->Fact<T>{Fact::Known(v)}
fn row(a:ActorId,p:(u16,u16),relation:Relation,category:Category)->AreaRow{
    AreaRow{actor:a,cell:p,foundation:vec![p],relation:k(relation),category:k(category),
        cost:k(400),hp:k(100),strength:k(100),ground:k(true),invulnerable:k(false),immune:k(false),
        affected:k(true),capture_eligible:k(true),mutation_eligible:k(true),organic:k(false),
        manual:k(false),combat:k(true),critical:k(false),protected_prize:k(false),
        strategic_building:k(false),protectable:k(true),incoming:k(0),threat_output:k(0),
        engaged:k(false),points:k(100),damage:BTreeMap::new()}
}
fn offer(kind:AreaKind,rows:Vec<AreaRow>)->AreaOffer{
    AreaOffer{kind,ready:k(true),complete:k(true),rule_supported:k(true),
        offsets:vec![(0,0),(1,0)],blast_offsets:vec![],damage_enabled:k(false),
        no_power_outage:k(true),native_nonexplosive_mutation:k(true),rows,
        admitted:BTreeMap::from([((10,10),CellKey(10))])}
}
fn world(kind:AreaKind,rows:Vec<AreaRow>)->World{
    let mut w=World{tick:1,..Default::default()};
    w.authority.epoch=1;w.authority.allowed.insert((id(1),Domain::Abilities));
    let mut targets=BTreeMap::new();
    for r in &rows{
        let xy=(i32::from(r.cell.0),i32::from(r.cell.1));
        if r.relation==k(Relation::Hostile){targets.insert(r.actor,TargetPresence::Hostile{xy,health:r.hp.clone()});}
        if r.relation==k(Relation::Own){
            w.authority.allowed.insert((r.actor,Domain::Forces));
            w.actors.insert(r.actor,UnitFacts{position:k(CellKey(r.actor.native)),xy:Some(xy),movement:k(BTreeSet::from([Mode::Native]))});
        }
    }
    w.combat=Some(CombatFrame{observed_at:1,targets,actors:BTreeMap::new()});
    w.super_area=Some(AreaFrame{observed_at:1,offers:BTreeMap::from([((id(1),AbilityId(1)),offer(kind,rows))])});
    w.abilities=Some(AbilityFrame{observed_at:1,offers:BTreeMap::new(),receipts:vec![]});
    w
}
fn area(w:&mut World)->&mut AreaOffer{w.super_area.as_mut().unwrap().offers.get_mut(&(id(1),AbilityId(1))).unwrap()}
fn rank(w:&World,kind:AreaKind)->Vec<Advice>{ranked(w,id(1),AbilityId(1),kind,&BTreeSet::new(),&BTreeSet::new(),1)}
fn decision()->AbilityDecision{AbilityDecision{source:id(1),ability:AbilityId(1),target:CellKey(10),min_net:1,deadline:200}}
fn tick(w:&mut World,t:Tick){
    w.tick=t;
    if let Some(f)=w.super_area.as_mut(){f.observed_at=t;}
    if let Some(f)=w.combat.as_mut(){f.observed_at=t;}
    if let Some(f)=w.abilities.as_mut(){f.observed_at=t;}
    for f in w.shield_ops.values_mut(){f.observed_at=t;}
}
#[derive(Default)]
struct Sink(Vec<(ActorId,Action)>);
impl CommandSink<Action> for Sink{fn submit(&mut self,a:ActorId,v:&Action)->bool{self.0.push((a,v.clone()));true}}
#[test]
fn damage_before_dominator_capture_changes_center_order(){
    let mut w=world(AreaKind::Dominator,vec![row(id(9),(10,10),Relation::Hostile,Category::Vehicle)]);
    let o=area(&mut w);o.damage_enabled=k(true);o.offsets.push((-1,0));o.blast_offsets=o.offsets.clone();
    o.admitted.insert((11,10),CellKey(11));
    o.rows[0].damage=BTreeMap::from([((10,10),k(100)),((11,10),k(20))]);
    let r=rank(&w,AreaKind::Dominator);assert_eq!(r.len(),2);
    assert_eq!((r[0].key,r[0].net,r[1].net),(CellKey(11),2000,400));
}
#[test]
fn dominator_foundation_collateral_veto(){
    let mut friendly=row(id(2),(9,10),Relation::Own,Category::Building);
    friendly.foundation.push((10,10));friendly.capture_eligible=k(false);
    let mut w=world(AreaKind::Dominator,vec![row(id(9),(10,10),Relation::Hostile,Category::Vehicle),friendly]);
    let o=area(&mut w);o.damage_enabled=k(true);o.blast_offsets=vec![(0,0)];
    o.rows[0].damage.insert((10,10),k(10));
    assert!(rank(&w,AreaKind::Dominator).is_empty());
}
#[test]
fn dominator_rejects_actual_prize_and_hidden_hostile(){
    let mut w=world(AreaKind::Dominator,vec![row(id(9),(10,10),Relation::Hostile,Category::Vehicle)]);
    assert_eq!(rank(&w,AreaKind::Dominator).len(),1);
    assert!(ranked(&w,id(1),AbilityId(1),AreaKind::Dominator,&BTreeSet::from([id(9)]),&BTreeSet::new(),1).is_empty());
    w.combat.as_mut().unwrap().targets.clear();assert!(rank(&w,AreaKind::Dominator).is_empty());
}
#[test]
fn mutation_threshold_and_friendly_infantry_veto(){
    let mut w=world(AreaKind::Mutation,vec![row(id(9),(10,10),Relation::Hostile,Category::Infantry)]);
    area(&mut w).rows[0].cost=k(299);assert!(rank(&w,AreaKind::Mutation).is_empty());
    area(&mut w).rows[0].cost=k(300);assert_eq!(rank(&w,AreaKind::Mutation)[0].net,600);
    area(&mut w).rows.push(row(id(8),(11,10),Relation::Allied,Category::Infantry));
    assert!(rank(&w,AreaKind::Mutation).is_empty());
}
#[test]
fn mutation_requires_actual_nonexplosive_rules(){
    let mut w=world(AreaKind::Mutation,vec![row(id(9),(10,10),Relation::Hostile,Category::Infantry)]);
    area(&mut w).native_nonexplosive_mutation=Fact::Unknown;assert!(rank(&w,AreaKind::Mutation).is_empty());
}
#[test]
fn curtain_requires_threat_or_explicit_preparation_and_no_organic_collateral(){
    let mut w=world(AreaKind::Curtain,vec![row(id(2),(10,10),Relation::Own,Category::Vehicle)]);
    assert!(rank(&w,AreaKind::Curtain).is_empty());
    area(&mut w).rows[0].incoming=k(100);assert_eq!(rank(&w,AreaKind::Curtain)[0].net,1700);
    area(&mut w).rows.push(row(id(3),(11,10),Relation::Own,Category::Infantry));
    assert!(rank(&w,AreaKind::Curtain).is_empty());
}
#[test]
fn typed_launch_rechecks_exact_current_offer(){
    let mut w=world(AreaKind::Mutation,vec![row(id(9),(10,10),Relation::Hostile,Category::Infantry)]);
    let mut c=Controller::default();let mut sink=Sink::default();
    let task=c.plan_area_ability(&w,w.abilities.as_ref().unwrap(),decision(),AreaKind::Mutation).unwrap();
    tick(&mut w,2);area(&mut w).ready=k(false);c.update(&w,&mut sink,1);assert!(sink.0.is_empty());
    tick(&mut w,3);area(&mut w).ready=k(true);c.update(&w,&mut sink,1);
    assert_eq!(sink.0.len(),1);assert!(matches!(c.ability_job(task).unwrap().state,LaunchState::Pending(_)));
}
fn prepared()->(World,shield::Request){
    let mut w=world(AreaKind::Curtain,vec![row(id(2),(10,10),Relation::Own,Category::Vehicle),
        row(id(3),(11,10),Relation::Own,Category::Vehicle)]);
    let r=shield::Request{launch:decision(),target:id(9),homes:BTreeMap::from([
        (id(2),shield::Home{cell:CellKey(20),xy:(5,10)}),(id(3),shield::Home{cell:CellKey(30),xy:(6,10)})]),
        deadline:1000,no_progress_limit:600};
    let c=w.combat.as_mut().unwrap();c.targets.insert(id(9),TargetPresence::Hostile{xy:(25,20),health:k(100)});
    let mut members=BTreeMap::new();
    for (&a,&home) in &r.homes{
        let mut contact=CombatActor::default();contact.contacts.insert(id(9),FireContact{compatible:k(true),in_range:k(false)});
        contact.native_target=k(None);c.actors.insert(a,contact);
        members.insert(a,shield::Member{origin:CellKey(a.native),eligible:k(true),protection:k(0),
            output:k(100000),approach:k(40),withdrawal:k(40),protected_attack:k(true),native_attack_target:k(None),
            retreat:Some(shield::Retreat{home,reachable:k(true),safe_leg:k(true),safe_destination:k(true),native_move_target:k(None)})});
    }
    w.shield_ops.insert(r.key(),shield::Frame{observed_at:1,duration:k(500),target_xy:k((25,20)),members,receipts:vec![]});
    (w,r)
}
fn launch(w:&World,r:&shield::Request,c:&mut Controller,s:&mut Sink)->(TaskId,LaunchAttempt){
    let t=c.plan_shield_strike(w,w.abilities.as_ref().unwrap(),r.clone()).unwrap();
    c.update(w,s,8);
    assert_eq!(s.0.len(),1);
    let LaunchState::Pending(a)=c.ability_job(t).unwrap().state else{panic!("expected pending launch")};
    (t,a)
}
fn applied(w:&mut World,r:&shield::Request,a:LaunchAttempt,actors:&[ActorId]){
    tick(w,16);w.abilities.as_mut().unwrap().receipts=vec![LaunchReceipt{attempt:a,observed_at:16,effect:LaunchEffect::Applied}];
    let f=w.shield_ops.get_mut(&r.key()).unwrap();
    for &actor in actors{
        f.members.get_mut(&actor).unwrap().protection=k(400);
        f.receipts.push(shield::ProtectionReceipt{attempt:a,actor,observed_at:16,prior:0,granted:450});
    }
}
#[test]
fn prepared_shield_waits_for_both_receipts_then_withdraws_on_lost_budget(){
    let (mut w,r)=prepared();let mut c=Controller::default();let mut s=Sink::default();
    let (t,a)=launch(&w,&r,&mut c,&mut s);
    applied(&mut w,&r,a,&[id(2),id(3)]);c.update(&w,&mut s,8);
    assert_eq!(c.shield_operation(t).unwrap().stage,shield::Stage::Striking);
    assert_eq!(s.0.iter().filter(|(_,x)|matches!(x,Action::Attack{target} if *target==id(9))).count(),2);
    tick(&mut w,31);
    w.combat.as_mut().unwrap().targets.clear();
    for m in w.shield_ops.get_mut(&r.key()).unwrap().members.values_mut(){m.protection=k(80);m.native_attack_target=k(Some(id(9)));}
    c.update(&w,&mut s,8);
    assert_eq!(c.shield_operation(t).unwrap().stage,shield::Stage::Withdrawing);
    for (&actor,&home) in &r.homes{assert!(s.0.contains(&(actor,Action::Move{to:home.cell,mode:Mode::Native})));}
    tick(&mut w,46);
    for (&actor,&home) in &r.homes{
        let u=w.actors.get_mut(&actor).unwrap();u.position=k(home.cell);u.xy=Some((i32::from(home.xy.0),i32::from(home.xy.1)));
        let m=w.shield_ops.get_mut(&r.key()).unwrap().members.get_mut(&actor).unwrap();m.origin=home.cell;m.native_attack_target=k(None);
    }
    c.update(&w,&mut s,8);assert!(c.shield_operation(t).is_none());
}
#[test]
fn applied_without_all_protection_receipts_never_attacks(){
    let (mut w,r)=prepared();let mut c=Controller::default();let mut s=Sink::default();
    let (t,a)=launch(&w,&r,&mut c,&mut s);applied(&mut w,&r,a,&[id(2)]);
    c.update(&w,&mut s,8);assert_eq!(c.shield_operation(t).unwrap().stage,shield::Stage::Waiting);
    tick(&mut w,100);c.update(&w,&mut s,8);
    assert!(!s.0.iter().any(|(_,x)|matches!(x,Action::Attack{..})));
}
#[test]
fn stale_or_wrong_attempt_does_not_confirm_protection(){
    let (mut w,r)=prepared();let mut c=Controller::default();let mut s=Sink::default();
    let (_,a)=launch(&w,&r,&mut c,&mut s);applied(&mut w,&r,a,&[id(2)]);
    assert!(shield::confirms(&w,r.key(),id(2),a));
    let mut wrong=a;wrong.revision+=1;assert!(!shield::confirms(&w,r.key(),id(2),wrong));
    w.tick+=1;assert!(!shield::confirms(&w,r.key(),id(2),a));
}
#[test]
fn shield_members_are_reserved_atomically(){
    let (w,r)=prepared();let mut c=Controller::default();
    let prior=c.plan(Intent{goal:Goal::Reach{cell:CellKey(99),xy:(30,30)},candidates:vec![id(3)],
        deadline:100,no_progress_limit:99},&w).unwrap();
    assert!(c.plan_shield_strike(&w,w.abilities.as_ref().unwrap(),r).is_err());
    assert_eq!(c.l2.holder(&Resource::Actor(id(3))),Some(prior));
    assert!(c.l2.holder(&Resource::Actor(id(1))).is_none());
    assert!(c.l2.holder(&Resource::Actor(id(2))).is_none());
}
#[test]
fn unsafe_return_and_insufficient_duration_veto_prepared_launch(){
    let (mut w,r)=prepared();let mut c=Controller::default();
    w.shield_ops.get_mut(&r.key()).unwrap().duration=k(100);
    assert!(c.plan_shield_strike(&w,w.abilities.as_ref().unwrap(),r.clone()).is_err());
    let f=w.shield_ops.get_mut(&r.key()).unwrap();f.duration=k(500);
    f.members.get_mut(&id(2)).unwrap().retreat.as_mut().unwrap().safe_leg=Fact::Unknown;
    assert!(c.plan_shield_strike(&w,w.abilities.as_ref().unwrap(),r).is_err());
}
