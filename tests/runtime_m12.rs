//! M12 fixtures: authorization / continuity / irreversible deployment.
use skylyn::{core::*,ra2::{CellKey,runtime::{seat,Asset,InitialSite,HostSnapshot,AuxiliaryLines,Line,Order,Report,Role,Runtime}}};
use skylyn::core::snapshot::{self,IdentityLedger,Incomplete};

#[test]
fn native_bits_independent_and_stale_epoch_denied(){
    for mask in 0..=15{
        let grant=seat::delegation(mask).unwrap();
        assert_eq!(grant.super_weapons,mask&8!=0);
        for (bit,domain) in [(1,Domain::Production),(2,Domain::Forces),(4,Domain::Abilities)]{
            assert_eq!(grant.domain_enabled(domain),mask&bit!=0);
            assert_eq!(seat::current(grant,Some(grant),domain,Some(false)),mask&bit!=0);
            assert!(!seat::current(grant,Some(grant),domain,None));
            assert!(!seat::current(grant,None,domain,Some(false)));
            for changed in [1,2,4,8]{
                assert!(!seat::current(grant,seat::delegation(mask^changed),domain,Some(false)));
            }
        }
    }
    for bad in [-1,16,255,i64::MAX]{assert!(seat::delegation(bad).is_none());}
    let full=seat::delegation(15).expect("native Bot claims DOMAIN_ALL");
    assert!(full.production&&full.forces&&full.abilities&&full.super_weapons);
    let only_super=seat::delegation(8).unwrap();
    assert!(!only_super.production&&!only_super.forces&&!only_super.abilities&&only_super.super_weapons);
}
#[test]
fn manual_holds_atomic_house_local_and_explicit_release(){
    let mut h=seat::ManualHolds::default();
    assert_eq!(h.toggle(1,&[20,21]),Some(true));
    assert!(h.contains(1,20)&&h.contains(1,21)&&!h.contains(2,20));
    assert_eq!(h.toggle(1,&[20,0]),None);
    assert!(h.contains(1,20));
    assert_eq!(h.toggle(1,&[20,22]),Some(true));
    assert_eq!(h.toggle(1,&[20,21,22]),Some(false));
    assert!(h.for_house(1).is_empty());
    assert!(h.reserve(1,20));assert!(h.reserve(2,20));
    assert_eq!(h.toggle(1,&[20]),Some(false));
    assert!(h.contains(2,20));h.clear_match();assert!(!h.contains(2,20));
}
#[test]
fn gap_withholds_old_identity_and_never_certifies_death(){
    let mut l=IdentityLedger::default();
    l.observe(1,1,1,[(9,90)]).unwrap();
    let old=l.own(9).unwrap().id;
    l.mark_gap();assert!(l.has_gap()&&l.own(9).is_none());
    assert_eq!(l.observe(1,2,3,[(9,90)]),Err(Incomplete::ClockChanged));
    assert!(l.has_gap()&&l.own(9).is_none());
    l.observe(2,3,3,[(9,90)]).unwrap();
    let fresh=l.own(9).unwrap().id;
    assert_ne!(old,fresh);assert_eq!(fresh.native,old.native);
    assert!(!l.has_gap());
    l.observe(2,4,4,[(9,90)]).unwrap();assert_eq!(l.own(9).unwrap().id,fresh);
}
#[test]
fn paged_own_census_never_promotes_prefix(){
    let read=|total:i64|move |after:i64,page:&mut[i64;128]|{
        let n=(total-after).min(128) as usize;
        for (i,x) in page[..n].iter_mut().enumerate(){*x=after+i as i64+1;}
        let last=after+n as i64;
        Ok((n,if last==total{0}else{last}))
    };
    for n in [1,513,2048]{
        let s=snapshot::scan::<128>(16,read(n));
        assert_eq!(s.complete().unwrap().len(),n as usize);
    }
    assert_eq!(snapshot::scan::<128>(16,read(2049)).complete(),Err(Incomplete::PageLimit));
}
#[derive(Default)]struct Sink(Vec<Order>);
impl CommandSink<Order> for Sink{fn submit(&mut self,_:ActorId,a:&Order)->bool{self.0.push(*a);true}}
fn id(session:u64,raw:i64)->ActorId{ActorId{session,native:raw,incarnation:session*100+raw as u64}}
fn maker(session:u64,raw:i64,at:i64,ready:bool)->Asset{
    Asset{id:id(session,raw),ty:70,role:Role::Maker(80),cell:CellKey(at),ready,radar:false}
}
fn yard(session:u64,raw:i64,at:i64,ready:bool)->Asset{
    Asset{id:id(session,raw),ty:80,role:Role::Yard,cell:CellKey(at),ready,radar:false}
}
fn frame(now:u64,session:u64,a:Vec<Asset>)->HostSnapshot{
    let mut f=HostSnapshot{
        stamp:snapshot::SnapshotStamp{tick:now,revision:now,host_generation:Fact::Unknown},
        own_handles:a.iter().map(|a|a.id.native).collect(),own_types:a.iter().map(|a|(a.id,a.ty)).collect(),
        auxiliary:AuxiliaryLines::default(),native_land:None,defense:Default::default(),
        aux_production:Default::default(),own_pages:1,autonomous:true,power:Some(0),now,
        auth:Authority{epoch:session,allowed:a.iter().flat_map(|a|[(a.id,Domain::Forces),(a.id,Domain::Production)]).collect()},
        assets:a,offers:vec![],cash:0,line:Line::Empty,site:None,front:None,district:None,
    };
    for a in &f.assets{if let Role::Maker(into)=a.role{
        f.aux_production.initial_sites.push(InitialSite{tick:now,actor:a.id,from:a.ty,into,at:a.cell,origins:[Some(a.cell),Some(CellKey(a.cell.0-1))]});
    }}
    f
}
#[test]
fn deploy_requires_both_grants_complete_census_and_current_quote(){
    for mode in 0..4{
        let mut f=frame(1,1,vec![maker(1,9,100,true)]);
        match mode{
            0=>{f.auth.allowed.remove(&(id(1,9),Domain::Production));}
            1=>{f.auth.allowed.remove(&(id(1,9),Domain::Forces));}
            2=>f.own_pages=0,
            _=>f.aux_production.initial_sites[0].tick=0,
        }
        let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
        r.advance(&f,&mut s);assert!(s.0.is_empty());
    }
}
#[test]
fn deployment_observes_fallback_across_rearm_and_rejects_wrong_site(){
    let mut r=Runtime::new(1,1,1);let mut s=Sink::default();
    assert_eq!(r.advance(&frame(1,1,vec![maker(1,9,100,true)]),&mut s),Report::Submitted);
    assert!(matches!(s.0.as_slice(),[Order::Deploy{..}]));
    // Witness native fallback only before continuity is interrupted.
    assert_ne!(r.advance(&frame(2,1,vec![maker(1,9,125,false)]),&mut s),Report::Observed);
    let pending=r.suspend_production();
    let mut r=Runtime::new(3,2,2);r.restore_production(pending);
    // No new actor authority from the suspended order, no second deployment.
    assert_ne!(r.advance(&frame(3,2,vec![yard(2,15,900,true)]),&mut s),Report::Observed);
    let mut partial=frame(4,2,vec![yard(2,16,124,true)]);partial.own_pages=0;
    assert_ne!(r.advance(&partial,&mut s),Report::Observed);
    let mut raw_still_present=frame(5,2,vec![yard(2,16,124,true)]);raw_still_present.own_handles.push(9);
    assert_ne!(r.advance(&raw_still_present,&mut s),Report::Observed);
    assert_ne!(r.advance(&frame(6,2,vec![yard(2,16,124,false)]),&mut s),Report::Observed);
    assert_ne!(r.advance(&frame(7,2,vec![yard(2,16,124,true),yard(2,17,125,true)]),&mut s),Report::Observed);
    assert_eq!(r.advance(&frame(8,2,vec![yard(2,16,124,true)]),&mut s),Report::Observed);
    assert_eq!(s.0.len(),1);
}
#[test]
fn unresolved_actor_scope_blocks_new_incarnation_until_exact_effect(){
    let old=id(1,9);let fresh=id(2,9);
    let auth=Authority{epoch:1,allowed:[(old,Domain::Forces)].into()};
    let mut l2=Coordinator::default();
    let task=l2.assign(TaskSpec{actor:old,domain:Domain::Forces,goal:70,claims:vec![],deadline:100,no_progress_limit:100},&auth,1).unwrap();
    let mut g=Gateway::new(1);
    struct Count(usize);
    impl CommandSink<i32> for Count{fn submit(&mut self,_:ActorId,_:&i32)->bool{self.0+=1;true}}
    let mut s=Count(0);let scope=CommandScope::Deployment(9);
    assert_eq!(g.submit_guarded(scope,&l2,&auth,1,Proposal{task,revision:1,actor:old,domain:Domain::Forces,action:70},&mut s),Submit::Submitted);
    g.time_out(scope);g.retain_unresolved();
    let auth=Authority{epoch:2,allowed:[(fresh,Domain::Forces)].into()};
    let mut l2=Coordinator::default();
    let new=l2.assign(TaskSpec{actor:fresh,domain:Domain::Forces,goal:71,claims:vec![],deadline:100,no_progress_limit:100},&auth,2).unwrap();
    let p=Proposal{task:new,revision:1,actor:fresh,domain:Domain::Forces,action:71};
    assert_eq!(g.submit(&l2,&auth,2,p.clone(),&mut s),Submit::Deferred);
    assert!(!g.effect(scope,task,&71,3));assert!(!g.effect(scope,task,&70,1));
    assert!(g.effect(scope,task,&70,3));
    assert_eq!(g.submit(&l2,&auth,4,p,&mut s),Submit::Submitted);
    assert_eq!(s.0,2);
}
