use skylyn::{core::*,ra2::l0::naval::*};
use std::collections::{BTreeMap,BTreeSet};
#[test]
fn disconnected_water_is_not_shore_support(){
    assert!(!shore_connection(&[(1,1)],&[(10,10)],(12,10),8,0,|_,_|Fact::Unknown));
    assert!(shore_connection(&[(1,1)],&[(10,10)],(12,10),8,0,|_,_|Fact::Known(true)));
}
#[test]
fn remembered_contact_expires_without_claiming_kill(){
    let id=ActorId{session:1,native:1,incarnation:1};
    let mut m=MaritimeMemory::default();
    let mut f=MaritimeFrame{observed_at:1,visible_hostile:BTreeMap::from([(id,(4,5))]),
        own:BTreeSet::new(),hulls:BTreeMap::new(),swept:BTreeSet::new()};
    m.observe(1,&f);
    assert!(m.search_cells(1).contains(&(4,5)));
    f.observed_at=200;f.visible_hostile.clear();f.swept.insert((4,5));
    m.observe(200,&f);
    assert!(m.search_cells(200).is_empty());
}

#[test]
fn detector_search_requires_current_positive_route(){
    use skylyn::ra2::*;
    let a=ActorId{session:1,native:1,incarnation:1};
    let e=ActorId{native:2,..a};
    let mut w=World{tick:1,authority:Authority{epoch:1,allowed:BTreeSet::from([(a,Domain::Forces)])},
        maritime:Some(MaritimeFrame{observed_at:1,visible_hostile:BTreeMap::new(),
            own:BTreeSet::from([a]),hulls:BTreeMap::from([(a,HullSample{cell:(1,1),
                hp:Fact::Known(100),water:Fact::Known(true),sensed:Fact::Known(true),
                explained:Fact::Known(true)})]),swept:BTreeSet::new()}),..World::default()};
    w.actors.insert(a,UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    let mut m=MaritimeMemory::default();
    m.observe(1,&MaritimeFrame{observed_at:1,visible_hostile:BTreeMap::from([(e,(4,5))]),own:BTreeSet::from([a]),hulls:BTreeMap::new(),swept:BTreeSet::new()});
    let mut s=SearchSurvey{observed_at:1,posts:BTreeMap::from([(a,vec![SearchPost{cell:CellKey(45),xy:(4,5),detector:Fact::Known(true),reachable:Fact::Unknown,safe:Fact::Known(true)}])])};
    assert!(search_candidates(&w,&m,&s).is_empty());
    s.posts.get_mut(&a).unwrap()[0].reachable=Fact::Known(true);
    assert_eq!(search_candidates(&w,&m,&s),vec![(a,CellKey(45),(4,5))]);
    w.tick=2;
    assert!(search_candidates(&w,&m,&s).is_empty());
}

#[test]
fn naval_search_rejects_unconfirmed_or_stale_hulls(){
    use skylyn::ra2::*;
    let a=ActorId{session:7,native:1,incarnation:1};
    let mut w=World{tick:20,authority:Authority{epoch:1,allowed:BTreeSet::from([(a,Domain::Forces)])},
        maritime:Some(MaritimeFrame{observed_at:19,visible_hostile:BTreeMap::new(),
            own:BTreeSet::from([a]),hulls:BTreeMap::from([(a,HullSample{cell:(1,1),
                hp:Fact::Known(100),water:Fact::Known(true),sensed:Fact::Known(true),
                explained:Fact::Known(true)})]),swept:BTreeSet::new()}),..World::default()};
    w.actors.insert(a,UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),
        movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    let mut m=MaritimeMemory::default();
    let e=ActorId{native:2,..a};
    m.observe(20,&MaritimeFrame{observed_at:20,visible_hostile:BTreeMap::from([(e,(4,5))]),
        own:BTreeSet::new(),hulls:BTreeMap::new(),swept:BTreeSet::new()});
    let s=SearchSurvey{observed_at:20,posts:BTreeMap::from([(a,vec![SearchPost{
        cell:CellKey(45),xy:(4,5),detector:Fact::Known(true),
        reachable:Fact::Known(true),safe:Fact::Known(true)}])])};
    assert!(search_candidates(&w,&m,&s).is_empty(),"stale maritime frame must be rejected");
    w.maritime.as_mut().unwrap().observed_at=20;
    w.maritime.as_mut().unwrap().hulls.get_mut(&a).unwrap().water=Fact::Unknown;
    assert!(search_candidates(&w,&m,&s).is_empty(),"unknown water state is not afloat evidence");
    w.maritime.as_mut().unwrap().hulls.get_mut(&a).unwrap().water=Fact::Known(true);
    w.maritime.as_mut().unwrap().own.clear();
    assert!(search_candidates(&w,&m,&s).is_empty(),"non-owned hull cannot be tasked");
}


#[test]
fn reaching_search_post_is_not_search_completion(){
    let movement=Evidence::Satisfied;
    let stale=MaritimeFrame{observed_at:4,visible_hostile:BTreeMap::new(),
        own:BTreeSet::new(),hulls:BTreeMap::new(),swept:BTreeSet::new()};
    assert_eq!(search_task_evidence(5,(8,9),Some(&stale),movement),Evidence::Pending);
    assert_eq!(search_task_evidence(5,(8,9),None,movement),Evidence::Pending);
}

#[test]
fn only_current_swept_observation_completes_search(){
    let frame=MaritimeFrame{observed_at:5,visible_hostile:BTreeMap::new(),
        own:BTreeSet::new(),hulls:BTreeMap::new(),swept:BTreeSet::from([(8,9)])};
    assert_eq!(search_task_evidence(5,(8,9),Some(&frame),Evidence::Satisfied),Evidence::Satisfied);
    assert_eq!(search_task_evidence(6,(8,9),Some(&frame),Evidence::Satisfied),Evidence::Pending);
    assert_eq!(search_task_evidence(5,(7,9),Some(&frame),Evidence::Satisfied),Evidence::Pending);
}


#[test]
fn naval_fire_candidates_require_current_visible_identity_and_range(){
    use skylyn::ra2::*;
    use skylyn::ra2::combat::{CombatActor,CombatFrame,FireContact,TargetPresence};
    let own=ActorId{session:12,native:1,incarnation:1};
    let enemy=ActorId{native:2,..own};
    let mut w=World{
        tick:30,
        authority:Authority{epoch:1,allowed:BTreeSet::from([(own,Domain::Forces)])},
        maritime:Some(MaritimeFrame{
            observed_at:30,
            visible_hostile:BTreeMap::from([(enemy,(8,9))]),
            own:BTreeSet::from([own]),
            hulls:BTreeMap::from([(own,HullSample{cell:(2,3),hp:Fact::Known(100),
                water:Fact::Known(true),sensed:Fact::Known(true),explained:Fact::Known(true)})]),
            swept:BTreeSet::new(),
        }),
        combat:Some(CombatFrame{
            observed_at:30,
            targets:BTreeMap::from([(enemy,TargetPresence::Hostile{
                xy:(8,9),health:Fact::Known(100)})]),
            actors:BTreeMap::from([(own,CombatActor{
                contacts:BTreeMap::from([(enemy,FireContact{
                    compatible:Fact::Known(true),in_range:Fact::Known(true)})]),
                ..CombatActor::default()
            })]),
        }),
        ..World::default()
    };
    w.actors.insert(own,UnitFacts{
        position:Fact::Known(CellKey(1)),xy:Some((2,3)),
        movement:Fact::Known(BTreeSet::from([Mode::Native]))
    });
    assert_eq!(visible_fire_targets(&w,own),vec![(enemy,(8,9))]);

    // A stale combat frame cannot authorize firing, even if the maritime
    // observation still lists the same lifetime identity.
    w.combat.as_mut().unwrap().observed_at=29;
    assert!(visible_fire_targets(&w,own).is_empty());
}

#[test]
fn naval_fire_candidates_never_use_remembered_or_unmatched_contacts(){
    use skylyn::ra2::*;
    use skylyn::ra2::combat::{CombatActor,CombatFrame,FireContact,TargetPresence};
    let own=ActorId{session:13,native:1,incarnation:1};
    let enemy=ActorId{native:2,..own};
    let mut w=World{
        tick:40,
        authority:Authority{epoch:1,allowed:BTreeSet::from([(own,Domain::Forces)])},
        maritime:Some(MaritimeFrame{
            observed_at:40,visible_hostile:BTreeMap::new(),
            own:BTreeSet::from([own]),
            hulls:BTreeMap::from([(own,HullSample{cell:(1,1),hp:Fact::Known(100),
                water:Fact::Known(true),sensed:Fact::Known(true),explained:Fact::Known(true)})]),
            swept:BTreeSet::new(),
        }),
        combat:Some(CombatFrame{
            observed_at:40,
            targets:BTreeMap::from([(enemy,TargetPresence::Hostile{
                xy:(5,6),health:Fact::Known(100)})]),
            actors:BTreeMap::from([(own,CombatActor{
                contacts:BTreeMap::from([(enemy,FireContact{
                    compatible:Fact::Known(true),in_range:Fact::Known(true)})]),
                ..CombatActor::default()
            })]),
        }),
        ..World::default()
    };
    w.actors.insert(own,UnitFacts{
        position:Fact::Known(CellKey(1)),xy:Some((1,1)),
        movement:Fact::Known(BTreeSet::from([Mode::Native]))
    });
    assert!(visible_fire_targets(&w,own).is_empty(),"combat contact without current maritime visibility is not a fire target");

    w.maritime.as_mut().unwrap().visible_hostile.insert(enemy,(4,6));
    assert!(visible_fire_targets(&w,own).is_empty(),"coordinate disagreement fails closed");

    w.maritime.as_mut().unwrap().visible_hostile.insert(enemy,(5,6));
    w.maritime.as_mut().unwrap().hulls.get_mut(&own).unwrap().water=Fact::Unknown;
    assert!(visible_fire_targets(&w,own).is_empty(),"unknown afloat state fails closed");
}
