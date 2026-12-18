//! Current native ground observations. Only the existing visible Front can
//! authorize a hostile reference; projectile enumeration is not implemented
//! by this engine's Objects scan, so no ballistic prediction is claimed.
use super::*;
use skylyn::ra2::{l0::combat::WeaponMatch,runtime::{
    front::{Contact,Front,Unit,rotation::Post,tactical::{Ring,Victim}},ground_ops as g}};
use vera20k_sdk::Layer;
const FLOOR:i32=145_000;

fn name(ty:i64)->Option<String>{aux_production::name(ty)}
fn flag(n:&str,k:&str)->Option<bool>{aux_production::flag(n,k,false)}
fn integer(n:&str,k:&str,default:i32)->Option<i32>{aux_production::integer(n,k,default)}
fn bool_prop(u:Techno,p:Prop)->Option<bool>{match client::get(u,p).ok()?{0=>Some(false),1=>Some(true),_=>None}}
fn intent(v:i64)->g::Intent{
    use g::Intent::*;
    if v==Mission::Guard as i64||v==Mission::AreaGuard as i64{Guard}
    else if v==Mission::Sleep as i64||v==255{Sleep}
    else if v==Mission::Move as i64{Move}
    else if v==Mission::AttackMove as i64{AttackMove}
    else if v==Mission::Attack as i64{Attack}
    else if v==Mission::Unload as i64{Transition}
    else{Other}
}
fn live_row(me:House,grant:Delegation,id:ActorId,ty:i64)->Option<g::Actor>{
    let u=Techno(id.native);
    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::OnMap)!=Ok(1)
        ||client::get(u,Prop::Type)!=Ok(ty){return None;}
    let at=Cell(client::get(u,Prop::Cell).ok()?);if at.0==NO_HANDLE{return None;}
    let hp=u16::try_from(client::get(u,Prop::HealthPercent).ok()?).ok()?.min(100)*10;
    if hp==0{return None;}
    let deployed=bool_prop(u,Prop::Deployed)?;
    let controllable=grant.allows_entity(Domain::Forces,grouped(u))&&unselected(u)
        &&client::get(u,Prop::IgnoreOrders)==Ok(0)&&client::get(u,Prop::PassengerCount)==Ok(0)
        &&client::get(u,Prop::Transport)==Ok(NO_HANDLE)&&client::get(u,Prop::Parasite)==Ok(NO_HANDLE)
        &&client::get(u,Prop::OnBridge)==Ok(0)
        &&client::get(u,Prop::Layer).is_ok_and(|v|v==Layer::Ground as i64||v==Layer::Surface as i64);
    let pose_capable=pose_weapon(ty,client::get(u,Prop::Rank).ok()?).is_some();
    Some(g::Actor{id,ty,at:Post{cell:CellKey(at.0),xy:(at.x(),at.y())},hp,
        mission:intent(client::get(u,Prop::Mission).ok()?),target:client::get(u,Prop::Target).ok()?,
        destination:client::get(u,Prop::Destination).ok()?,moving:bool_prop(u,Prop::Moving)?,
        deployed,controllable,pose_capable,deploy_target:None,quiet:false})
}
// Only ordinary infantry with a distinct direct deploy-fire slot. No
// radiation, area fire, suicide, garrison, vehicle conversion or special gun.
fn pose_weapon(ty:i64,rank:i64)->Option<String>{
    if client::get(TypeRef(ty),Prop::Category)!=Ok(Category::Infantry as i64)||!matches!(rank,0..=2){return None;}
    let n=name(ty)?;
    if !flag(&n,"Deployer")?||!flag(&n,"DeployFire")?||flag(&n,"DeployToFire")?
        ||flag(&n,"Suicide")?||flag(&n,"IsGattling")?||flag(&n,"Gunner")?||flag(&n,"C4")?
        ||!rule(&n,"DeploysInto")?.is_empty()||!rule(&n,"Enslaves")?.is_empty()
        ||!rule(&n,"Spawns")?.is_empty()||integer(&n,"TurretCount",0)?>0{return None;}
    let slot=integer(&n,"DeployFireWeapon",1)?;
    let (base,elite)=match slot{0=>("Primary","ElitePrimary"),1=>("Secondary","EliteSecondary"),_=>return None};
    let mut w=rule(&n,base)?;
    if rank==2{let q=rule(&n,elite)?;if !q.is_empty(){w=q;}}
    if w.is_empty()||flag(&w,"AreaFire")?||flag(&w,"Suicide")?||flag(&w,"Spawner")?
        ||integer(&w,"RadLevel",0)?>0{return None;}
    let wh=rule(&w,"Warhead")?;if wh.is_empty(){return None;}
    for k in ["MindControl","Temporal","IsLocomotor","Parasite","IvanBomb","BombDisarm"]{if flag(&wh,k)?{return None;}}
    let spread=rule(&wh,"CellSpread")?;
    if !spread.is_empty(){let v=spread.parse::<f64>().ok()?;if !v.is_finite()||!(0.0..=1.0).contains(&v){return None;}}
    Some(w)
}
fn deployed_ring(row:g::Actor,c:Contact)->Option<Ring>{
    let u=Techno(row.id.native);
    if client::get(u,Prop::DisableWeapons)!=Ok(0)||!engagement::type_ground(c.ty,c.building)?{return None;}
    let unit=name(row.ty)?;
    let capacity=integer(&unit,"Ammo",-1)?;
    if capacity>=0&&!client::get(u,Prop::Ammo).is_ok_and(|v|v>0){return None;}
    let w=pose_weapon(row.ty,client::get(u,Prop::Rank).ok()?)?;
    let WeaponMatch::Direct(q)=aux_production::direct_match(&w,c.ty,false)?else{return None;};
    let ring=Ring{minimum:q.minimum_range_leptons,maximum:q.range_leptons,volley:q.volley_milli,rate90:q.output90_milli};
    engagement::adjusted(ring,(client::get(u,Prop::WeaponRangeMultiplier).ok()?,client::get(u,Prop::WeaponRangeExtra).ok()?),false)
}
fn add_scene(row:&mut g::Actor,front:Option<&Front>,complete:bool){
    let Some(f)=front else{return;};
    row.quiet=complete&&f.complete&&f.contacts.iter().all(|c|distance(row.at.xy,c.xy)>12);
    if !row.pose_capable||row.deployed||!row.idle()||!row.controllable||row.hp<=600{return;}
    // A visible match may justify digging in even with incomplete distant
    // contacts. No target handle from cache, no speculative deployed shot.
    let origin=row.at.xy;
    for c in f.contacts.iter().copied().filter(|c|distance(origin,c.xy)<=10).take(12){
        if client::budget_left()<FLOOR{return;}
        if deployed_ring(*row,c).is_some_and(|r|r.contains(row.at.xy,c.xy)){
            row.deploy_target=Some(Victim{contact:c,ty:c.ty});return;
        }
    }
}
fn distance(a:(u16,u16),b:(u16,u16))->u16{a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))}
// Rule envelope, independent of hidden native rank/immunity/target. Union of
// rookie and elite slots. Unsupported complex modes deny the whole review.
fn envelope(c:Contact)->Option<Option<g::Hazard>>{
    let n=name(c.ty)?;
    if !engagement::type_ground(c.ty,c.building)?||integer(&n,"TurretCount",0)?>0
        ||integer(&n,"Passengers",0)?>0||integer(&n,"MaxNumberOccupants",0)?>0
        ||flag(&n,"CanBeOccupied")?||flag(&n,"OpenTopped")?||flag(&n,"Gunner")?
        ||flag(&n,"IsGattling")?||!rule(&n,"Spawns")?.is_empty()||!rule(&n,"DeploysInto")?.is_empty()
        ||!rule(&n,"SuperWeapon")?.is_empty()||!rule(&n,"SuperWeapon2")?.is_empty(){return None;}
    let mut special=flag(&n,"Suicide")?||flag(&n,"C4")?;
    let mut radius=if special{3}else{0};
    for k in ["Primary","Secondary","ElitePrimary","EliteSecondary"]{
        let w=rule(&n,k)?;if w.is_empty(){continue;}
        if flag(&w,"Spawner")?{return None;}
        let wh=rule(&w,"Warhead")?;if wh.is_empty(){return None;}
        let mut unusual=flag(&w,"AreaFire")?||flag(&w,"Suicide")?||integer(&w,"RadLevel",0)?>0;
        for key in ["MindControl","Temporal","IsLocomotor","Parasite","IvanBomb"]{unusual|=flag(&wh,key)?;}
        let spread=rule(&wh,"CellSpread")?;
        let spread=if spread.is_empty(){0.0}else{spread.parse::<f64>().ok()?};
        if !spread.is_finite()||!(0.0..=16.0).contains(&spread){return None;}
        let range=client::get(aux_production::weapon(&w)?,Prop::Range).ok()?;
        if range<0||range>64*256{return None;}
        radius=radius.max(u16::try_from((range+255)/256).ok()?.saturating_add(spread.ceil() as u16).saturating_add(2));
        special|=unusual;
    }
    if radius==0{return Some(None);}
    Some(Some(g::Hazard{contact:c,radius,special}))
}
fn enemy_same(c:Contact)->bool{
    let u=Techno(c.target);
    client::get(u,Prop::Type)==Ok(c.ty)&&client::get(u,Prop::Cell)==Ok(c.cell.0)
        &&client::get(u,Prop::OnMap)==Ok(1)&&client::get(u,Prop::Health).is_ok_and(|hp|hp>0)
}
pub(super) fn project(me:House,grant:Delegation,own:&[(ActorId,i64)],front:Option<&Front>,complete:bool,
    auth:&mut Authority,interests:&[g::PoseQuote],priority:&[ActorId],now:u64)->g::Frame{
    let mut out=g::Frame{at:now,scene:front.is_some(),..Default::default()};
    // Pending observations are first and do not acquire new authority.
    for q in interests.iter().take(32){
        if client::budget_left()<MIN_BUDGET+25_000{break;}
        if let Some(&(id,ty))=own.iter().find(|(id,ty)|id.native==q.actor.native&&*ty==q.ty)
            &&let Some(a)=live_row(me,grant,id,ty){out.actors.push(a);}
    }
    let Some(f)=front else{return out;};
    if !grant.forces||client::budget_left()<FLOOR{return out;}
    let mut units:Vec<&Unit>=f.units.iter().collect();
    units.sort_by_key(|u|(!priority.contains(&u.id),u.interruptible,u.tactical.is_none(),u.id));
    // Fixed reserve for priority plus rotating remainder, bounded to 12.
    let split=units.iter().take_while(|u|priority.contains(&u.id)||!u.interruptible).count().min(6);
    if units.len()>split{let len=units.len()-split;units[split..].rotate_left((now/30) as usize%len);}
    for unit in units.iter().take(12){
        if client::budget_left()<FLOOR{break;}
        if let Some(row)=out.actors.iter_mut().find(|a|a.id==unit.id){add_scene(row,Some(f),complete);continue;}
        if let Some(mut row)=live_row(me,grant,unit.id,unit.ty){
            add_scene(&mut row,Some(f),complete);
            if row.controllable{auth.allowed.insert((row.id,Domain::Forces));}
            out.actors.push(row);
        }
    }
    if !complete||!f.complete||f.contacts.len()>24||client::budget_left()<FLOOR+20_000{return out;}
    let mut hazards=vec![];
    for &c in &f.contacts{
        if client::budget_left()<FLOOR{return out;}
        let Some(h)=envelope(c)else{return out;};
        if let Some(h)=h{hazards.push(h);}
    }
    if !hazards.iter().any(|h|h.special){return out;}
    // At most two local evasions reviewed per callback; no route if
    // unknown/missing contact, terrain or native actor state.
    for u in units.into_iter().filter(|u|u.interruptible).take(8){
        if out.danger.len()>=2||client::budget_left()<FLOOR{break;}
        let Some(row)=out.actor(u.id,u.ty)else{continue;};
        if !row.controllable||row.deployed||!hazards.iter().any(|h|h.special&&distance(row.at.xy,h.contact.xy)<=h.radius){continue;}
        let posts=engagement::posts(u);
        if posts.is_empty(){continue;}
        out.danger.push(g::DangerReview{actor:u.id,ty:u.ty,origin:row.at,hazards:hazards.clone(),posts});
    }
    out
}
fn same_native(a:g::Actor,b:g::Actor)->bool{
    a.id==b.id&&a.ty==b.ty&&a.at==b.at&&a.hp==b.hp&&a.mission==b.mission
        &&a.target==b.target&&a.destination==b.destination&&a.moving==b.moving
        &&a.deployed==b.deployed&&a.controllable==b.controllable&&a.pose_capable==b.pose_capable
}
pub(super) fn admit_pose(me:House,grant:Delegation,q:g::PoseQuote,frame:Option<&g::Frame>,front:Option<&Front>)->bool{
    let (Some(g),Some(f))=(frame,front)else{return false;};
    if g.at!=q.tick||u64::try_from(client::frame()).ok()!=Some(q.tick){return false;}
    let Some(row)=g.actor(q.actor,q.ty)else{return false;};
    let Some(mut fresh)=live_row(me,grant,q.actor,q.ty)else{return false;};
    if !same_native(row,fresh){return false;}
    // Quiet is a same-callback complete survey fact. Revalidate each
    // currently seen contact; never reinterpret an omitted scan as quiet.
    if q.desired(){
        let Some(v)=q.target else{return false;};
        if !f.contacts.contains(&v.contact)||!enemy_same(v.contact)
            ||!deployed_ring(fresh,v.contact).is_some_and(|r|r.contains(fresh.at.xy,v.contact.xy)){return false;}
        fresh.deploy_target=Some(v);
    }else{
        if !row.quiet||!f.complete||!f.contacts.iter().all(|c|enemy_same(*c)&&distance(fresh.at.xy,c.xy)>12){return false;}
        fresh.quiet=true;
    }
    q.consistent(row)&&q.consistent(fresh)
}
pub(super) fn admit_guard(me:House,grant:Delegation,id:ActorId,ty:i64,at:CellKey,before:g::Intent,target:i64,destination:i64,frame:Option<&g::Frame>,front:Option<&Front>)->bool{
    let (Some(f),Some(scene))=(frame,front)else{return false;};let Some(row)=f.actor(id,ty)else{return false;};
    u64::try_from(client::frame()).ok()==Some(f.at)&&row.at.cell==at&&row.mission==before&&row.target==target&&row.destination==destination
        &&f.scene&&scene.complete&&row.quiet&&scene.contacts.iter().all(|c|enemy_same(*c)&&distance(row.at.xy,c.xy)>12)
        &&row.guardable()&&live_row(me,grant,id,ty).is_some_and(|a|same_native(row,a)&&a.guardable())
        &&(row.mission!=g::Intent::Attack||client::get(Techno(id.native),Prop::CanFireAtTarget)==Ok(0))
}
pub(super) fn admit_evade(me:House,grant:Delegation,id:ActorId,ty:i64,at:CellKey,source:Contact,post:Post,
    frame:Option<&g::Frame>,front:Option<&Front>)->bool{
    let (Some(g),Some(f))=(frame,front)else{return false;};
    if u64::try_from(client::frame()).ok()!=Some(g.at)||!f.complete{return false;}
    let Some(row)=g.actor(id,ty)else{return false;};
    if row.at.cell!=at||!row.controllable||row.deployed||!live_row(me,grant,id,ty).is_some_and(|a|same_native(row,a)){return false;}
    let Some(review)=g.danger.iter().find(|d|d.actor==id&&d.ty==ty&&d.origin==row.at)else{return false;};
    Cell::at(post.xy.0,post.xy.1).0==post.cell.0&&review.legal(source,post)&&f.contacts.contains(&source)&&f.contacts.iter().all(|c|enemy_same(*c))
        &&!f.units.iter().any(|a|a.id!=id&&a.cell==post.cell)
        &&engagement::route_facts(TypeRef(ty),Cell(at.0)).is_some_and(|facts|
            engagement::clear_segment(facts,Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000))
}
