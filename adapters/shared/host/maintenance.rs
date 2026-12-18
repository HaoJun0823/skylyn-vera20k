//! Conservative native UnitRepair=yes Enter path. Radio contact capacity is
//! not exposed; positive unobstructed apron and local occupancy are only
//! admission preflight. The native Enter receiver remains authoritative.
use super::*;
use skylyn::ra2::{l0::plan_policy::BuildPlanItem as Item,runtime::{maintenance::{self as m,Frame,Quote,Observation},
    specialist::Identity,front::rotation::Post,mobility::distance,theater::Frame as Theater}};
fn name(ty:i64)->Option<String>{
    let mut b=[0;128];Some(client::name_of(NameKind::TechnoType,TypeRef(ty).id(),&mut b).ok()?.to_owned())
}
fn yes(n:&str,k:&str)->bool{rule(n,k).is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),"yes"|"true"|"1"))}
fn no(n:&str,k:&str)->bool{rule(n,k).is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),""|"no"|"false"|"0"))}
fn post(u:Techno)->Option<Post>{
    let c=Cell(client::get(u,Prop::Cell).ok()?);
    (c.0!=NO_HANDLE).then_some(Post{cell:CellKey(c.0),xy:(c.x(),c.y())})
}
fn own(me:House,i:Identity)->bool{
    let u=Techno(i.id.native);
    client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(i.ty)
        &&client::get(u,Prop::OnMap)==Ok(1)&&client::get(u,Prop::Health).is_ok_and(|v|v>0)
}
fn facility(me:House,i:Identity)->Option<Post>{
    let n=name(i.ty)?;let u=Techno(i.id.native);
    if !own(me,i)||client::get(TypeRef(i.ty),Prop::Category)!=Ok(Category::Building as i64)
        ||!yes(&n,"UnitRepair")||!["Grinding","Hospital","Armory","Bunker","UnitReload"].iter().all(|k|no(&n,k))
        ||client::get(u,Prop::UnderConstruction)!=Ok(0)||client::get(u,Prop::Online)!=Ok(1){return None;}
    post(u)
}
fn percent(raw:&str)->Option<i64>{
    let p=if let Some(s)=raw.strip_suffix('%'){s.trim().parse::<f64>().ok()?/100.0}else{raw.parse::<f64>().ok()?};
    (p.is_finite()&&p>0.0&&p<=1.0).then_some((p*10000.0).ceil() as i64)
}
fn bound(i:Identity,depot:Identity,strength:i64)->Option<i64>{
    let n=name(depot.ty)?;
    // Modded Phobos service prices/steps are not interpolated. Only the
    // positively readable stock price and step enter this bounded policy.
    if !["Units.RepairStep","Units.RepairPercent","Units.UseRepairCost","Units.RepairRate"].iter().all(|k|rule(&n,k).is_some_and(|v|v.is_empty())){return None;}
    let step=rule("General","RepairStep")?.parse::<i64>().ok()?;
    let price=client::get(TypeRef(i.ty),Prop::Cost).ok()?;
    let rate=rule("General","URepairRate")?.parse::<f64>().ok()?;
    if !rate.is_finite()||rate<=0.0{return None;}
    m::repair_reserve(strength,price,step,percent(&rule("General","RepairPercent")?)?)
}
fn patient(me:House,i:Identity)->Option<(Post,i64,i64)>{
    let u=Techno(i.id.native);let n=name(i.ty)?;
    if !own(me,i)||client::get(TypeRef(i.ty),Prop::Category)!=Ok(Category::Vehicle as i64)
        ||!no(&n,"Naval")||!no(&n,"PoweredUnit")||!rule(&n,"DeploysInto")?.is_empty()
        ||!rule(&n,"Enslaves")?.is_empty()||!idle(u)||client::get(u,Prop::Storage)!=Ok(0)
        ||client::get(u,Prop::Transport)!=Ok(NO_HANDLE)||client::get(u,Prop::PassengerCount)!=Ok(0)
        ||client::get(u,Prop::Deployed)!=Ok(0){return None;}
    let hp=client::get(u,Prop::Health).ok()?;let strength=client::get(u,Prop::Strength).ok()?;
    if hp<=0||strength<=0||hp.saturating_mul(5)>strength.saturating_mul(3){return None;}
    Some((post(u)?,hp,strength))
}
fn safe(t:&Theater,from:Post,location:Post)->bool{
    t.contacts_complete&&t.contacts.iter().all(|c|distance(c.at,from)>18&&distance(c.at,location)>18)
}
fn access(i:Identity,from:Post,location:Post)->bool{
    let Some(z)=service::zone(TypeRef(i.ty))else{return false;};
    let source=Cell(from.cell.0);
    let Ok(zone)=client::get(source,z)else{return false;};
    if zone<=0||client::get(source,Prop::BridgeDeck)!=Ok(0){return false;}
    // Known neighboring apron, not a guessed reservation of the dock.
    for (dx,dy) in [(0,1),(1,0),(0,-1),(-1,0),(0,2),(2,0),(2,2),(1,2),(2,1)]{
        let (x,y)=(i32::from(location.xy.0)+dx,i32::from(location.xy.1)+dy);
        let (Ok(x),Ok(y))=(u16::try_from(x),u16::try_from(y))else{continue;};
        let c=Cell::at(x,y);
        if client::get(c,Prop::Obstructed)==Ok(0)&&client::get(c,Prop::BridgeDeck)==Ok(0)
            &&client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,z)==Ok(zone){return true;}
    }
    false
}
fn vacant(me:House,q:Quote)->bool{
    let result=pages::<32>(Find::objects().owned_by(me).near(Cell(q.location.cell.0),3*256)
        .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::Category,Op::Eq,Category::Vehicle as i64),2);
    result.complete().is_ok_and(|v|v.iter().all(|r|*r==q.patient.id.native))
}
fn backup_miner(assets:&[Asset],i:Identity)->Option<Option<Identity>>{
    if classify(TypeRef(i.ty))!=Some(Role::Truck){return Some(None);}
    assets.iter().find(|a|a.role==Role::Truck&&a.id!=i.id&&client::get(Techno(a.id.native),Prop::Mission)==Ok(Mission::Harvest as i64))
        .map(|a|Some(Identity{id:a.id,ty:a.ty}))
}
fn observe(me:House,q:Quote,own_types:&[(ActorId,i64)],now:u64)->Option<Observation>{
    let actor=|i:Identity|own_types.iter().find(|(id,ty)|id.native==i.id.native&&*ty==i.ty)
        .map(|(id,ty)|Identity{id:*id,ty:*ty});
    let i=actor(q.patient)?;let depot=actor(q.depot)?;
    if !own(me,i)||facility(me,depot)!=Some(q.location){return None;}
    let u=Techno(i.id.native);
    Some(Observation{tick:now,patient:i,depot,at:post(u)?,hp:client::get(u,Prop::Health).ok()?,
        strength:client::get(u,Prop::Strength).ok()?,entering:client::get(u,Prop::Mission).ok()?==Mission::Enter as i64,
        directed:client::get(u,Prop::Destination).ok()?==depot.id.native})
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own_types:&[(ActorId,i64)],auth:&mut Authority,
    theater:Option<&Theater>,interest:Option<Quote>,blocked:&[i64],now:u64)->Option<Frame>{
    let mut f=Frame{at:now,..Default::default()};
    if let Some(q)=interest{f.observation=observe(me,q,own_types,now);return Some(f);}
    if !grant.production||!grant.forces||client::budget_left()<FIND_RESERVE+60_000{return None;}
    let t=theater.filter(|t|t.at==now&&t.contacts_complete)?;
    for a in assets.iter().filter(|a|a.role==Role::Building(Item::Repair)&&a.ready).take(3){
        if !auth.permits(a.id,Domain::Production)||blocked.contains(&a.id.native){continue;}
        let depot=Identity{id:a.id,ty:a.ty};let Some(location)=facility(me,depot)else{continue;};
        for &(id,ty) in own_types.iter().take(96){
            if client::budget_left()<FIND_RESERVE+35_000{return None;}
            if blocked.contains(&id.native)||!grant.allows_entity(Domain::Forces,grouped(Techno(id.native))){continue;}
            if classify(TypeRef(ty))!=Some(Role::Truck)&&!reinforce::profile(TypeRef(ty)).is_some_and(|p|p.0==Product::Armor){continue;}
            let i=Identity{id,ty};let Some(backup)=backup_miner(assets,i)else{continue;};
            let Some((from,hp,strength))=patient(me,i)else{continue;};
            if !(1..=6).contains(&distance(from,location))||!safe(t,from,location)||!access(i,from,location){continue;}
            let Some(reserve)=bound(i,depot,strength)else{continue;};
            let q=Quote{tick:now,patient:i,from,hp,strength,depot,location,reserve,backup};
            if !vacant(me,q){continue;}
            auth.allowed.insert((id,Domain::Forces));
            f.quote=Some(q);return Some(f);
        }
    }
    None
}
pub(super) fn admit(me:House,grant:Delegation,q:Quote,frame:Option<&Frame>,t:Option<&Theater>,ledger:&IdentityLedger)->bool{
    grant.production&&grant.forces&&grant.allows_entity(Domain::Production,grouped(Techno(q.depot.id.native)))
        &&frame.is_some_and(|f|f.at==q.tick&&f.quote==Some(q))
        &&u64::try_from(client::frame()).ok()==Some(q.tick)
        &&ledger.own(q.depot.id.native).is_some_and(|v|v.id==q.depot.id&&v.ty==q.depot.ty)
        &&t.is_some_and(|t|t.at==q.tick&&safe(t,q.from,q.location))
        &&facility(me,q.depot)==Some(q.location)&&patient(me,q.patient)==Some((q.from,q.hp,q.strength))
        &&(classify(TypeRef(q.patient.ty))!=Some(Role::Truck)||q.backup.is_some_and(|b|
            b.id!=q.patient.id&&ledger.own(b.id.native).is_some_and(|v|v.id==b.id&&v.ty==b.ty)
            &&own(me,b)&&classify(TypeRef(b.ty))==Some(Role::Truck)&&client::get(Techno(b.id.native),Prop::Mission)==Ok(Mission::Harvest as i64)))
        &&bound(q.patient,q.depot,q.strength)==Some(q.reserve)&&access(q.patient,q.from,q.location)&&vacant(me,q)
}
