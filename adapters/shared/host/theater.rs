//! M08 native theater projection. Current contacts are shared with M05-07;
//! no new enemy/hidden-handle enumeration. Model cohort, not entire engine army.
use super::*;
use skylyn::ra2::runtime::{theater::{self as t,Core,Fighter,Frame,Support},mobility::{self as m,TargetDomain,Contact,Kind},front::rotation::Post};
const FLOOR:i32=290_000;
const LIMIT:usize=96;
const TYPE_LIMIT:usize=48;
pub(super) fn domain(ty:i64)->Option<TargetDomain>{
    if reinforce::profile(TypeRef(ty)).is_some()&&front::ground(TypeRef(ty)).is_some(){return Some(TargetDomain::Land);}
    match mobility::mode(ty)?{Kind::Sea=>Some(TargetDomain::Sea),Kind::Sortie=>Some(TargetDomain::Air),Kind::Ferry=>None}
}
pub(super) fn fighter(me:House,id:ActorId,ty:i64,domain:TargetDomain)->Option<Fighter>{
    let u=Techno(id.native);
    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(ty)||client::get(u,Prop::OnMap)!=Ok(1){return None;}
    let hp=client::get(u,Prop::Health).ok()?;
    let strength=client::get(TypeRef(ty),Prop::Strength).ok()?;
    let cost=client::get(TypeRef(ty),Prop::Cost).ok()?;
    let at=mobility::post(Cell(client::get(u,Prop::Cell).ok()?));
    if hp<=0||strength<=0||cost<=0||at.cell.0==NO_HANDLE{return None;}
    let mission=client::get(u,Prop::Mission).ok()?;
    let free=idle(u)&&unselected(u)&&client::get(u,Prop::Target)==Ok(NO_HANDLE)
        &&client::get(u,Prop::PassengerCount)==Ok(0)&&client::get(u,Prop::Transport)==Ok(NO_HANDLE)
        &&client::get(u,Prop::Parasite)==Ok(NO_HANDLE)&&client::get(u,Prop::OnBridge)==Ok(0)
        &&client::get(u,Prop::Deployed)==Ok(0);
    Some(Fighter{id,ty,at,domain,hp:(hp.saturating_mul(1000)/strength).clamp(1,1000) as u16,cost,
        idle:free,attacking:unselected(u)&&(mission==Mission::Attack as i64||mission==Mission::AttackMove as i64)})
}
pub(super) fn core_live(me:House,c:Core)->bool{
    let u=Techno(c.id.native);
    client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(c.ty)&&client::get(u,Prop::OnMap)==Ok(1)
        &&client::get(u,Prop::UnderConstruction)==Ok(0)&&client::get(u,Prop::HealthPercent).is_ok_and(|h|h>0)
        &&client::get(u,Prop::Cell)==Ok(c.at.cell.0)&&classify(TypeRef(c.ty))==Some(c.role)
}
pub(super) fn hazard_rows(frame:&Frame,ty:i64,floor:i32)->Option<Vec<(Post,i32)>>{
    if !frame.contacts_complete{return None;}
    let mut h=vec![];
    for &c in &frame.contacts{
        if client::budget_left()<floor{return None;}
        let r=mobility::danger(c,ty,false)?;
        if r>0{h.push((c.at,r));}
    }
    Some(h)
}
pub(super) fn route(ty:i64,from:Post)->Option<(Prop,Prop,i64)>{
    let (zone,pass)=front::ground(TypeRef(ty))?;
    let c=Cell(from.cell.0);let id=client::get(c,zone).ok()?;
    (id>0&&client::get(c,Prop::BridgeDeck)==Ok(0)&&client::get(c,Prop::Revealed)==Ok(1)).then_some((zone,pass,id))
}
pub(super) fn step(frame:&Frame,u:Fighter,d:Core,floor:i32)->Option<Post>{
    let facts=route(u.ty,u.at)?;let h=hazard_rows(frame,u.ty,floor)?;
    let mut memo=BTreeMap::new(); let mut posts=vec![];
    for (dx,dy) in [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)]{
        for n in [4,2,1]{
            if let (Ok(x),Ok(y))=(u16::try_from(i32::from(u.at.xy.0)+dx*n),u16::try_from(i32::from(u.at.xy.1)+dy*n)){
                let p=mobility::post(Cell::at(x,y));
                if m::distance(p,d.at)<m::distance(u.at,d.at){posts.push(p);}
            }
        }
    }
    posts.sort_by_key(|&p|(m::distance(p,d.at),p.cell.0));
    posts.into_iter().find(|&p|client::budget_left()>=floor
        &&mobility::risk_clear(u.at,p,&h)&&engagement::clear_segment(facts,Cell(u.at.cell.0),Cell(p.cell.0),&mut memo,floor))
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own:&[(ActorId,i64)],auth:&mut Authority,
    scan:&(Vec<skylyn::ra2::runtime::front::Contact>,bool,Vec<Contact>,Vec<skylyn::ra2::runtime::aux_production::Contact>),
    now:u64,review:bool,priority:&[ActorId],relief:Option<t::Relief>)->Frame{
    use skylyn::ra2::l0::plan_policy::BuildPlanItem as Item;
    let (land,complete,air,sea)=scan;
    let mut f=Frame{at:now,contacts_complete:*complete,relief,..Default::default()};
    f.contacts.extend(land.iter().map(|c|Contact{id:c.target,ty:c.ty,hp:c.hp,at:Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Land,building:c.building}));
    f.contacts.extend(air.iter().copied());
    f.contacts.extend(sea.iter().filter(|c|c.seen==now).map(|c|Contact{id:c.id,ty:c.ty,hp:i64::try_from(c.hp).unwrap_or(i64::MAX),
        at:Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Sea,building:false}));
    f.contacts.sort_by_key(|c|(c.id,c.ty));f.contacts.dedup_by_key(|c|(c.id,c.ty));
    f.cores=assets.iter().filter(|a|a.ready&&matches!(a.role,Role::Yard|Role::Building(Item::Refinery|Item::Weapons)))
        .map(|a|Core{id:a.id,ty:a.ty,at:mobility::post(Cell(a.cell.0)),role:a.role}).collect();
    if !review&&priority.is_empty(){return f;}
    let mut rows=own.to_vec();rows.sort_by_key(|(id,_)|(!priority.contains(id),*id));
    let mut types=BTreeMap::new();let mut complete=true;
    for (id,ty) in rows{
        if client::budget_left()<FLOOR||f.fighters.len()>=LIMIT{complete=false;break;}
        if !types.contains_key(&ty){
            if types.len()>=TYPE_LIMIT{complete=false;break;}
            types.insert(ty,domain(ty));
        }
        let Some(kind)=types[&ty]else{continue;};
        let Some(u)=fighter(me,id,ty,kind)else{complete=false;continue;};
        if grant.allows_entity(Domain::Forces,grouped(Techno(id.native))){auth.allowed.insert((id,Domain::Forces));}
        f.fighters.push(u);
    }
    f.fighters_complete=complete;
    if let Some(t::Focus{target,threatened:Some(destination)})=f.defense(){
        for (donor,actor) in f.donors(destination).into_iter().filter(|(_,u)|auth.permits(u.id,Domain::Forces)).take(3){
            if client::budget_left()<FLOOR{break;}
            if let Some(post)=step(&f,actor,destination,FLOOR){
                f.support.push(Support{actor,donor,destination,threat:target,post});break;
            }
        }
    }
    f
}
pub(super) fn admit(me:House,grant:Delegation,ledger:&IdentityLedger,s:Support,frame:Option<&Frame>)->bool{
    let Some(f)=frame.filter(|f|u64::try_from(client::frame()).ok()==Some(f.at)&&f.support.contains(&s)&&f.admits(s))else{return false;};
    if ![s.donor,s.destination].into_iter().all(|c|core_live(me,c)&&ledger.own(c.id.native).is_some_and(|a|a.id==c.id&&a.ty==c.ty)){return false;}
    let u=Techno(s.actor.id.native);
    if !grant.allows_entity(Domain::Forces,grouped(u))||fighter(me,s.actor.id,s.actor.ty,TargetDomain::Land)!=Some(s.actor)
        ||domain(s.actor.ty)!=Some(TargetDomain::Land){return false;}
    // Re-witness at least two independent idle reserves at the donor.
    let reserves=f.fighters.iter().filter(|a|a.id!=s.actor.id&&a.domain==TargetDomain::Land&&a.hp>=800&&a.idle
            &&m::distance(a.at,s.donor.at)<=12&&m::distance(a.at,s.destination.at)>18)
        .filter(|a|client::budget_left()>=MIN_BUDGET+20_000&&ledger.own(a.id.native).is_some_and(|r|r.id==a.id&&r.ty==a.ty)
            &&fighter(me,a.id,a.ty,TargetDomain::Land)==Some(**a)).take(2).count();
    if reserves<2{return false;}
    // Current contact snapshot same native tick; no read of a hidden handle.
    let facts=match route(s.actor.ty,s.actor.at){Some(r)=>r,None=>return false};
    let Some(h)=hazard_rows(f,s.actor.ty,MIN_BUDGET+20_000)else{return false;};
    mobility::risk_clear(s.actor.at,s.post,&h)
        &&engagement::clear_segment(facts,Cell(s.actor.at.cell.0),Cell(s.post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+20_000)
}
