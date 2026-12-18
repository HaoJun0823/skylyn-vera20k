//! M17 exact manifest diversion and escort fixtures (mock sink).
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
use skylyn::ra2::runtime::{mobility as m,specialist::group::Diversion};
fn remove_yard(f:&mut HostSnapshot){
    let a=anchor().id;f.assets.retain(|x|x.id!=a);f.own_types.retain(|(id,_)|*id!=a);
    f.own_handles.retain(|&raw|raw!=a.native);f.auth.allowed.retain(|(id,_)|*id!=a);
}
fn alternate()->Pad{Pad{id:id(1),ty:1,at:p(4,10)}}
fn sailing()->(HostSnapshot,Runtime,Sink){
    let mut f=convoy();let mut r=rt();let mut s=Sink::default();fill(&mut f,&mut r,&mut s,Mode::Ferry);
    assert!(r.group_plans()[0].travel);(f,r,s)
}
fn diversion(f:&mut HostSnapshot)->Diversion{
    let site=sf(f).groups.sites[0];Diversion{site,from:anchor(),to:alternate(),manifest:manifest(&[20,21])}
}
fn native()->m::Native{m::Native{intent:m::Intent::Idle,target:0,destination:0,landed:true,ammo:0,capacity:0,
    ready:true,hp:100,passengers:0,zone:7}}
#[test]
fn positive_destroyed_yard_diversion_preserves_exact_group(){
    let (mut f,mut r,mut s)=sailing();let old=r.group_plans()[0];remove_yard(&mut f);
    tick(&mut f,120);let q=diversion(&mut f);sf(&mut f).groups.diversions=vec![q];
    r.advance(&f,&mut s);
    let new=r.group_plans()[0];assert_eq!(new.anchor,Some(alternate()));
    assert_eq!(new.members,old.members);assert_eq!(new.started,old.started);assert!(new.travel);
    assert_eq!(r.mobility_ferry_goals(),vec![(id(90),alternate())]);assert_eq!(s.0.len(),2);
}
#[test]
fn diversion_needs_complete_observation_original_loss_and_exact_manifest(){
    let (mut f,r,_)=sailing();let t=r.group_plans()[0];let q=diversion(&mut f);
    assert!(!q.admissible(&f,t,q.site));remove_yard(&mut f);assert!(q.admissible(&f,t,q.site));
    let wrong=Diversion{manifest:manifest(&[20]),..q};assert!(!wrong.admissible(&f,t,q.site));
    f.own_pages=0;assert!(!q.admissible(&f,t,q.site));
}
fn carrier()->m::Unit{
    let mut n=native();n.passengers=2;
    m::Unit{id:id(90),ty:190,at:p(9,10),kind:m::Kind::Ferry,native:n,pad:None,
        cargo_complete:true,cargo:manifest(&[20,21]).rows(),choices:vec![]}
}
#[test]
fn lost_anchor_cannot_fall_back_to_generic_ferry_choice(){
    let (mut f,mut r,mut s)=sailing();remove_yard(&mut f);tick(&mut f,120);
    let mut v=carrier();v.choices.push(m::Choice{action:m::Action::Ferry{anchor:alternate(),post:p(5,10)},utility:100});
    f.aux_production.operations=Some(m::Frame{observed_at:f.now,complete:true,contacts:vec![],units:vec![v]});
    r.advance(&f,&mut s);assert_eq!(s.0.len(),2);assert_eq!(r.group_plans()[0].anchor,Some(anchor()));
}
#[test]
fn escort_moves_only_hull_for_current_exact_traveling_convoy(){
    let (mut f,mut r,mut s)=sailing();tick(&mut f,120);
    let v=carrier();let c=m::Convoy{id:v.id,ty:v.ty,at:v.at,anchor:anchor()};
    let a=m::Unit{id:id(30),ty:130,at:p(1,10),kind:m::Kind::Sea,native:native(),pad:None,
        cargo_complete:false,cargo:vec![],choices:vec![m::Choice{action:m::Action::Escort{convoy:c,post:p(5,10)},utility:600}]};
    f.own_handles.push(30);f.own_types.push((a.id,a.ty));f.auth.allowed.insert((a.id,Domain::Forces));
    f.aux_production.operations=Some(m::Frame{observed_at:f.now,complete:true,contacts:vec![],units:vec![v,a]});
    r.advance(&f,&mut s);assert_eq!(s.0.len(),3);
    assert!(matches!(s.0[2],(actor,Order::Mobility{action:m::Action::Escort{..},..}) if actor==id(30)));
    assert_eq!(r.group_plans()[0].manifest(),manifest(&[20,21]));
}
#[test]
fn partial_specialist_scan_cannot_install_diversion(){
    let (mut f,mut r,mut s)=sailing();remove_yard(&mut f);tick(&mut f,120);
    let q=diversion(&mut f);sf(&mut f).groups.diversions=vec![q];sf(&mut f).complete=false;
    r.advance(&f,&mut s);assert_eq!(r.group_plans()[0].anchor,Some(anchor()));
}
