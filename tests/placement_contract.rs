use skylyn::ra2::l0::placement::*;
#[test]
fn geometry_uses_foundation_edges(){
    assert_eq!(foundation_gap((10,10),(4,3),(14,11),(2,2)),1);
    assert_eq!(gap_for((4,3)),1);
    assert_eq!(gap_for((2,2)),2);
}
#[test]
fn proposed_foundation_must_not_seal_existing_exit(){
    let open=|c:(u16,u16)|Some(c.1==10&&c.0>=11);
    assert_eq!(preserves_exit((10,10),(1,1),4,(12,10),(1,1),open),Some(false));
    assert_eq!(preserves_exit((10,10),(1,1),4,(12,11),(1,1),open),Some(true));
    assert_eq!(preserves_exit((10,10),(1,1),4,(12,10),(1,1),|_|None),None);
}

#[test]
fn rank_never_relaxes_exit_evidence(){
    use skylyn::{core::Fact,ra2::CellKey};
    let site=|id,exit|SiteCandidate{cell:CellKey(id),xy:(id as u16,10),ring:2,openness:10,
        native_legal:Fact::Known(true),exit_preserved:exit,too_close:false,covers_reserved:false,
        ore_coverage:0,separation:0};
    let r=rank_sites(vec![site(1,Fact::Unknown),site(2,Fact::Known(false)),site(3,Fact::Known(true))],(10,10),&[],false);
    assert_eq!(r.len(),1);assert_eq!(r[0].cell,CellKey(3));
}
#[test]
fn paid_product_waits_for_correlated_receipt(){
    use skylyn::{core::ActorId,ra2::{CellKey,production::{Ticket,DecisionId},placement_job::*}};
    let factory=ActorId{session:1,native:1,incarnation:1};
    let paid=PaidProduct{ticket:Ticket{decision:DecisionId(1),attempt:1},factory,entity:ActorId{native:2,..factory},product:3};
    let mut job=SiteJob::new(paid);
    let a=job.submitted(CellKey(5),10).unwrap();
    assert!(job.submitted(CellKey(6),100).is_none());
    assert!(!job.reconcile(PlacementReceipt{attempt:PlacementAttempt{sequence:2,..a},observed_at:11,effect:PlacementEffect::NoEffect},11));
    assert!(job.reconcile(PlacementReceipt{attempt:a,observed_at:11,effect:PlacementEffect::NoEffect},11));
    assert!(job.submitted(CellKey(5),30).is_none());
    assert!(job.submitted(CellKey(6),30).is_some());
}

#[test]
fn evacuation_requires_authorized_mobile_occupants(){
    use skylyn::{core::*,ra2::{*,placement_job::*}};
    use std::collections::{BTreeMap,BTreeSet};
    let a=ActorId{session:1,native:1,incarnation:1};
    let mut w=World::default();
    w.actors.insert(a,UnitFacts{position:Fact::Known(CellKey(1)),xy:Some((1,1)),
        movement:Fact::Known(BTreeSet::from([Mode::Native]))});
    let site=BlockedSite{cell:CellKey(1),legal_after_clear:Fact::Known(true),
        occupants:BTreeMap::from([(a,vec![ExitPost{cell:CellKey(2),xy:(2,1),
            reachable:Fact::Known(true),outside:Fact::Known(true)}])])};
    assert!(evacuation(&w,&site).is_none());
    w.authority.allowed.insert((a,Domain::Forces));
    assert_eq!(evacuation(&w,&site),Some(vec![(a,CellKey(2),(2,1))]));
}
