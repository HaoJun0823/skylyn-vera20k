//! M07 native projection; no commands are issued here. All observations are
//! bounded, current, and specific to the caller's actual seat.
use super::*;
use aux_production::{name,flag,integer};
use skylyn::ra2::{l0::plan_policy::BuildPlanItem as Item,
    runtime::{specialist as s,mobility as m,front::rotation::Post}};
use vera20k_sdk::{Layer,Relation};
const FLOOR:i32=195_000;
#[path="specialist/group.rs"]
mod group;
fn kind(ty:i64)->Option<s::Kind>{
    let n=name(ty)?;
    let cat=client::get(TypeRef(ty),Prop::Category).ok()?;
    if cat==Category::Infantry as i64{
        if front::ground(TypeRef(ty))?.1!=Prop::Passable_Foot
            ||integer(&n,"Size",1)?!=1||flag(&n,"C4",false)?||flag(&n,"Suicide",false)?
            ||flag(&n,"Agent",false)?&& !flag(&n,"Infiltrate",false)?
            ||!rule(&n,"DeploysInto")?.is_empty(){return None;}
        if flag(&n,"Engineer",false)?{return Some(s::Kind::Engineer);}
        if flag(&n,"Infiltrate",false)?{return (flag(&n,"Agent",false)?&&flag(&n,"CanDisguise",false)?).then_some(s::Kind::Spy);}
        if reinforce::profile(TypeRef(ty)).is_some_and(|p|p.0==Product::Infantry)
            {return Some(s::Kind::Infantry);}
    }else if cat==Category::Vehicle as i64&&front::ground(TypeRef(ty)).is_some()
        &&reinforce::profile(TypeRef(ty)).is_some_and(|p|p.0==Product::Armor){
        return Some(s::Kind::Wounded);
    }
    None
}
fn read_actor(me:House,who:s::Identity)->Option<s::Actor>{
    let u=Techno(who.id.native);
    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(who.ty)
        ||client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::Transport)!=Ok(NO_HANDLE)
        ||client::get(u,Prop::PassengerCount)!=Ok(0)||client::get(u,Prop::Parasite)!=Ok(NO_HANDLE)
        ||client::get(u,Prop::OnBridge)!=Ok(0)||client::get(u,Prop::Deployed)!=Ok(0)
        ||!unselected(u)||!client::get(u,Prop::Layer).is_ok_and(|l|
            l==Layer::Ground as i64||l==Layer::Surface as i64){return None;}
    let k=kind(who.ty)?;
    let hp=u16::try_from(client::get(u,Prop::HealthPercent).ok()?).ok()?;
    let raw=client::get(u,Prop::Cell).ok()?;
    if hp==0||hp>100||raw==NO_HANDLE{return None;}
    let mission=client::get(u,Prop::Mission).ok()?;
    let intent=if idle(u){s::Intent::Idle}else{
        match mission{
            x if x==Mission::Capture as i64=>s::Intent::Capture,
            x if x==Mission::Enter as i64=>s::Intent::Enter,
            x if x==Mission::Move as i64=>s::Intent::Move,
            x if x==Mission::Unload as i64=>s::Intent::Unload,
            _=>s::Intent::Other,
        }
    };
    Some(s::Actor{who,at:mobility::post(Cell(raw)),kind:k,intent,
        target:client::get(u,Prop::Target).ok()?,destination:client::get(u,Prop::Destination).ok()?,hp})
}
fn offset(p:Post,dx:i32,dy:i32)->Option<Post>{
    Some(mobility::post(Cell::at(u16::try_from(i32::from(p.xy.0)+dx).ok()?,
        u16::try_from(i32::from(p.xy.1)+dy).ok()?)))
}
fn foot(p:Post)->Option<i64>{
    let c=Cell(p.cell.0);let z=client::get(c,Prop::Zone_Infantry).ok()?;
    (z>0&&client::get(c,Prop::Passable_Foot)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)
        &&client::get(c,Prop::Revealed)==Ok(1)).then_some(z)
}
fn landing(p:Post)->bool{
    let Some(z)=foot(p)else{return false;};
    [(0,-1),(-1,0),(1,0),(0,1)].into_iter().all(|(dx,dy)|offset(p,dx,dy)
        .is_some_and(|q|foot(q)==Some(z)&&client::get(Cell(q.cell.0),Prop::Obstructed)==Ok(0)))
}
fn read_carrier(me:House,grant:Delegation,who:s::Identity,tracked:Option<s::Trip>)->Option<s::Carrier>{
    let u=Techno(who.id.native);let ty=who.ty;
    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(ty)
        ||mobility::mode(ty)!=Some(m::Kind::Ferry){return None;}
    let raw=client::get(u,Prop::Cell).ok()?;if raw==NO_HANDLE{return None;}
    let at=mobility::post(Cell(raw));
    let n=mobility::read_native(u,ty,m::Kind::Ferry,at)?;
    let nm=name(ty)?;
    if !n.landed||n.zone<=0||integer(&nm,"Passengers",0)?<1||integer(&nm,"SizeLimit",0)?<1{return None;}
    let passenger=tracked.filter(|t|t.carrier.id.native==who.id.native&&t.carrier.ty==who.ty&&n.passengers==1
        &&mobility::cargo_matches(me,grant,u,1,&[(t.passenger.id.native,t.passenger.ty)]))
        .map(|t|t.passenger);
    Some(s::Carrier{who,at,idle:n.intent==m::Intent::Idle&&n.target==0&&n.destination==0,
        hp:n.hp,count:n.passengers,space:client::get(u,Prop::TransportSpaceLeft).ok()?,
        passenger,landing:landing(at)})
}
fn target(me:House,raw:i64,ty:i64,k:s::TargetKind,own:Option<ActorId>)->Option<s::Target>{
    let u=Techno(raw);
    if client::get(u,Prop::Type)!=Ok(ty)||client::get(u,Prop::OnMap)!=Ok(1)
        ||client::get(u,Prop::Category)!=Ok(Category::Building as i64){return None;}
    let owner=client::get(u,Prop::Owner).ok()?;
    if owner==0||(own.is_some()!=(owner==me.0)){return None;}
    // Foreign rows originate exclusively in the current visible Find;
    // Visible is a query predicate, not a direct seen-object ACL property.
    if client::get(u,Prop::UnderConstruction)!=Ok(0){return None;}
    if own.is_some()&&(client::get(u,Prop::UnderConstruction)!=Ok(0)
        ||client::get(u,Prop::Mission)==Ok(Mission::Selling as i64)){return None;}
    let at=client::get(u,Prop::Cell).ok()?;if at==NO_HANDLE{return None;}
    let hp=client::get(u,Prop::Health).ok()?;let strength=client::get(u,Prop::Strength).ok()?;
    if !(1..=strength).contains(&hp){return None;}
    Some(s::Target{raw,ty,owner,at:mobility::post(Cell(at)),hp,strength,kind:k,own})
}
fn capture_rule(t:s::Target)->bool{
    let Some(n)=name(t.ty)else{return false;};
    let Some(v)=rule("General","EngineerCaptureLevel")else{return false;};
    let ratio=if v.is_empty(){Some(1.0)}else if let Some(s)=v.strip_suffix('%'){s.trim().parse::<f64>().ok().map(|n|n/100.)}
        else{v.parse::<f64>().ok()};
    let relation=match t.kind{
        s::TargetKind::Capture=>client::get(House(t.owner),Prop::IsCivilian)==Ok(1)
            &&integer(&n,"TechLevel",0).is_some_and(|v|v<0)
            &&rule(&n,"UndeploysInto").is_some_and(|v|v.is_empty()),
        // Enemy relationship is established by the same-frame visible enemy
        // scan in project/recruit. The writer rechecks the exact quoted owner.
        s::TargetKind::EnemyCapture=>client::get(House(t.owner),Prop::IsCivilian)==Ok(0),
        _=>false,
    };
    relation&&flag(&n,"Capturable",false)==Some(true)&&flag(&n,"CanBeOccupied",false)==Some(false)
        &&flag(&n,"BridgeRepairHut",false)==Some(false)
        &&ratio.is_some_and(|v|v.is_finite()&&v>=0.&&v<=1.&&t.hp as f64/t.strength as f64<=v)
}
fn repair_rule(t:s::Target)->bool{
    name(t.ty).is_some_and(|n|flag(&n,"Repairable",true)==Some(true)&&flag(&n,"EngineerRepairable",true)==Some(true)
        &&flag(&n,"CanBeOccupied",false)==Some(true)&&flag(&n,"Hospital",false)==Some(false)
        &&flag(&n,"BridgeRepairHut",false)==Some(false)&&t.hp<t.strength)
}
fn spy_rule(t:s::Target)->bool{
    name(t.ty).is_some_and(|n|flag(&n,"Spyable",false)==Some(true))
}
// A positive rule profile estimates the objective's operational value, not
// its remaining cash, active superweapon charge, or a guaranteed spy effect.
fn target_priority(t:s::Target)->u64{
    let base=match t.kind{
        s::TargetKind::Capture=>600,s::TargetKind::EnemyCapture=>650,s::TargetKind::Repair=>500,
        s::TargetKind::Spy=>400,s::TargetKind::Depot=>200,s::TargetKind::Garrison=>550,
    };
    let Some(n)=name(t.ty)else{return base;};
    let factory=rule(&n,"Factory").unwrap_or_default();
    let production=matches!(factory.to_ascii_lowercase().as_str(),"unittype"|"infantrytype"|"buildingtype"|"aircrafttype");
    let cash=integer(&n,"Storage",0).is_some_and(|v|v>0)||integer(&n,"ProduceCashAmount",0).is_some_and(|v|v>0);
    let power=integer(&n,"Power",0).is_some_and(|v|v>0);
    let superweapon=rule(&n,"SuperWeapon").is_some_and(|v|!v.is_empty());
    let tech=flag(&n,"Hospital",false)==Some(true)||flag(&n,"Radar",false)==Some(true);
    if t.kind==s::TargetKind::Spy{
        if flag(&n,"SpyEffect.Custom",false)==Some(true){return base+40;}
        if superweapon{return base+170;}
        if production{return base+160;}
        if cash{return base+120;}
        if power{return base+100;}
        if tech{return base+80;}
    }else if matches!(t.kind,s::TargetKind::Capture|s::TargetKind::EnemyCapture){
        if factory.eq_ignore_ascii_case("BuildingType"){return base+220;}
        if cash{return base+180;}
        if production{return base+140;}
        if tech||superweapon{return base+100;}
        if power{return base+60;}
    }
    base
}
fn depot_rule(t:s::Target)->bool{
    name(t.ty).is_some_and(|n|flag(&n,"UnitRepair",false)==Some(true))
}
fn hazards(contacts:&m::Frame,ty:i64)->Option<Vec<(Post,i32)>>{
    if !contacts.complete{return None;}
    let mut out=vec![];
    for &c in &contacts.contacts{
        if client::budget_left()<FLOOR{return None;}
        let r=mobility::danger(c,ty,false)?;if r>0{out.push((c.at,r));}
    }
    Some(out)
}
fn facts(a:s::Actor)->Option<(Prop,Prop,i64)>{
    let (z,p)=front::ground(TypeRef(a.who.ty))?;
    let c=Cell(a.at.cell.0);let id=client::get(c,z).ok()?;
    (id>0&&client::get(c,p)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)).then_some((z,p,id))
}
fn footprint(t:s::Target)->Option<(i32,i32)>{
    let n=name(t.ty)?;let s=rule(&n,"Foundation")?.to_ascii_lowercase();
    let (w,h)=s.split_once('x')?;let (w,h):(i32,i32)=(w.parse().ok()?,h.parse().ok()?);
    if !(1..=4).contains(&w)||!(1..=4).contains(&h){return None;}
    // Rules.Get cannot supply art foundations. Explicit values must also
    // match positive current building obstruction; otherwise use only NW
    // exterior witnesses, never assume 1x1 or certify a far edge.
    (0..w).all(|x|(0..h).all(|y|offset(t.at,x,y).is_some_and(|p|{
        let c=Cell(p.cell.0);
        client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::Obstructed)==Ok(1)
            &&client::get(c,Prop::Overlay)==Ok(0)&&client::get(c,Prop::BridgeDeck)==Ok(0)
    }))).then_some((w,h))
}
fn perimeter(t:s::Target)->Vec<Post>{
    let Some((w,h))=footprint(t)else{
        return [offset(t.at,-1,0),offset(t.at,0,-1)].into_iter().flatten().collect();
    };
    let mut out=vec![];
    for x in 0..w{for y in [-1,h]{if let Some(p)=offset(t.at,x,y){out.push(p);}}}
    for y in 0..h{for x in [-1,w]{if let Some(p)=offset(t.at,x,y){out.push(p);}}}
    out
}
fn open(p:Post,f:(Prop,Prop,i64))->bool{
    let c=Cell(p.cell.0);
    client::get(c,f.0)==Ok(f.2)&&client::get(c,f.1)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)
        &&client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::Obstructed)==Ok(0)
}
fn target_choice(a:s::Actor,t:s::Target,h:&[(Post,i32)])->Option<s::Choice>{
    let f=facts(a)?;
    let expected=match t.kind{
        s::TargetKind::Capture|s::TargetKind::EnemyCapture|s::TargetKind::Repair=>s::Kind::Engineer,
        s::TargetKind::Spy=>s::Kind::Spy,s::TargetKind::Depot=>s::Kind::Wounded,s::TargetKind::Garrison=>s::Kind::Infantry,
    };
    let priority=target_priority(t);
    if a.kind!=expected||m::distance(a.at,t.at)>24
        ||if a.kind==s::Kind::Wounded{a.hp>55}else{a.hp<80}{return None;}
    let mut ps=perimeter(t);ps.sort_by_key(|&p|(m::distance(a.at,p),p.cell.0));
    if ps.contains(&a.at){
        if !open(a.at,f)||!mobility::risk_clear(a.at,t.at,h){return None;}
        let action=match t.kind{
            s::TargetKind::Capture|s::TargetKind::EnemyCapture=>s::Action::Capture{target:t},
            s::TargetKind::Repair=>s::Action::Repair{target:t},
            s::TargetKind::Spy=>s::Action::Infiltrate{target:t},
            s::TargetKind::Depot|s::TargetKind::Garrison=>return None, // staging only, not an unquoted paid service
        };
        return Some(s::Choice{who:a.who,at:a.at,action,utility:priority+100});
    }
    let goal=ps.into_iter().find(|&p|open(p,f)&&mobility::risk_clear(a.at,p,h))?;
    let dx=(i32::from(goal.xy.0)-i32::from(a.at.xy.0)).signum();
    let dy=(i32::from(goal.xy.1)-i32::from(a.at.xy.1)).signum();
    for l in [4,2,1]{
        if client::budget_left()<FLOOR{return None;}
        let Some(p)=offset(a.at,dx*l,dy*l)else{continue;};
        if m::distance(p,goal)>=m::distance(a.at,goal)||!open(p,f)||!mobility::risk_clear(a.at,p,h)
            ||!engagement::clear_segment(f,Cell(a.at.cell.0),Cell(p.cell.0),&mut BTreeMap::new(),FLOOR){continue;}
        return Some(s::Choice{who:a.who,at:a.at,action:s::Action::Stage{target:t,post:p},utility:priority});
    }
    None
}
fn ready(a:s::Actor)->bool{a.intent==s::Intent::Idle&&a.target==0&&a.destination==0}
fn adjacent(a:Post,b:Post)->bool{
    u32::from(a.xy.0.abs_diff(b.xy.0))+u32::from(a.xy.1.abs_diff(b.xy.1))==1&&foot(a).is_some_and(|z|foot(b)==Some(z))
}
pub(super) fn has_actor(own:&[(ActorId,i64)],assets:&[Asset])->bool{
    let mut seen=std::collections::BTreeSet::new();
    let depot=assets.iter().any(|a|a.ready&&a.role==Role::Building(Item::Repair));
    for &(_,ty) in own{
        if client::budget_left()<255_000||seen.len()>=48{break;}
        if seen.insert(ty)&&(matches!(kind(ty),Some(s::Kind::Engineer|s::Kind::Spy))
            ||depot&&kind(ty)==Some(s::Kind::Wounded)||kind(ty)==Some(s::Kind::Infantry)&&name(ty).is_some_and(|n|flag(&n,"Occupier",false)==Some(true))||mobility::mode(ty)==Some(m::Kind::Ferry)){return true;}
    }
    false
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own:&[(ActorId,i64)],auth:&mut Authority,
    contacts:&m::Frame,interests:&[i64],tracked:Option<s::Trip>,trip:Option<s::Trip>,pending:&[s::Target],
    blocked:&[i64],events:bool,spy_events:bool,plans:&[s::group::Plan],group_sites:&[s::group::Site],now:u64)->s::Frame{
    let mut f=s::Frame{at:now,complete:contacts.complete,..Default::default()};
    let mut rows=own.to_vec();rows.sort_by_key(|(id,_)|(!interests.contains(&id.native),*id));
    let n=rows.iter().take_while(|(id,_)|interests.contains(&id.native)).count();
    if n<rows.len(){let len=rows.len()-n;rows[n..].rotate_left(((now/120) as usize).wrapping_mul(24)%len);}
    // Observation-only callbacks do not enumerate unrelated candidates or
    // run the foreign target/route scans below.
    let review_limit=if contacts.complete{n.max(36)}else{n};
    for &(id,ty) in rows.iter().take(review_limit){
        if client::budget_left()<FLOOR{f.complete=false;break;}
        if !grant.allows_entity(Domain::Forces,grouped(Techno(id.native))){continue;}
        let who=s::Identity{id,ty};
        if f.carriers.len()<2{
            if let Some(c)=read_carrier(me,grant,who,tracked){f.carriers.push(c);auth.allowed.insert((id,Domain::Forces));continue;}
        }
        if f.actors.len()<8{
            if let Some(a)=read_actor(me,who){
                if !interests.contains(&id.native){
                    if a.kind==s::Kind::Wounded&&(a.hp>55||f.actors.iter().filter(|v|v.kind==s::Kind::Wounded).count()>=2){continue;}
                    if a.kind==s::Kind::Infantry&&f.actors.iter().filter(|v|v.kind==s::Kind::Infantry).count()>=3{continue;}
                }
                f.actors.push(a);auth.allowed.insert((id,Domain::Forces));
            }
        }
    }
    // A previously foreign building can be checked only through the fresh
    // own census. No probing a remembered hidden enemy handle.
    for t in pending{
        if client::budget_left()<FLOOR{break;}
        if let Some(&(id,ty))=own.iter().find(|(id,ty)|id.native==t.raw&&*ty==t.ty)
            &&let Some(current)=target(me,id.native,ty,t.kind,Some(id)){f.targets.push(current);}
    }
    // Group observations are independently useful even without a full tactical scan.
    if events{
        group::project(me,grant,assets,own,auth,contacts,plans,group_sites,blocked,tracked,&mut f);
    }
    if !f.complete{return f;}
    if f.actors.iter().any(|a|a.kind==s::Kind::Engineer){
        let scan=pages::<16>(Find::objects().seen_by(me).where_prop(Prop::Category,Op::Eq,Category::Building as i64)
            .where_prop(Prop::Relation,Op::Eq,Relation::Neutral as i64).where_prop(Prop::Visible,Op::Eq,1)
            .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::HealthPercent,Op::Gt,0),1);
        for raw in scan.handles.into_iter().take(8){
            if client::budget_left()<FLOOR{f.complete=false;return f;}
            if let Ok(ty)=client::get(Techno(raw),Prop::Type)
                &&let Some(t)=target(me,raw,ty,s::TargetKind::Capture,None)
                &&capture_rule(t){f.targets.push(t);}
        }
        for c in contacts.contacts.iter().filter(|c|c.building).take(8){
            if client::budget_left()<FLOOR{f.complete=false;return f;}
            if let Some(t)=target(me,c.id,c.ty,s::TargetKind::EnemyCapture,None)&&capture_rule(t){f.targets.push(t);}
        }
        for &(id,ty) in rows.iter().take(48){
            if client::budget_left()<FLOOR{f.complete=false;return f;}
            if let Some(t)=target(me,id.native,ty,s::TargetKind::Repair,Some(id))
                &&repair_rule(t)&&!f.targets.contains(&t){f.targets.push(t);}
        }
    }
    if spy_events&&f.actors.iter().any(|a|a.kind==s::Kind::Spy){
        for c in contacts.contacts.iter().filter(|c|c.building).take(8){
            if client::budget_left()<FLOOR{f.complete=false;return f;}
            if let Some(t)=target(me,c.id,c.ty,s::TargetKind::Spy,None)&&spy_rule(t){f.targets.push(t);}
        }
    }
    if f.actors.iter().any(|a|a.kind==s::Kind::Wounded){
        for a in assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Repair)).take(4){
            if let Some(t)=target(me,a.id.native,a.ty,s::TargetKind::Depot,Some(a.id))&&depot_rule(t){f.targets.push(t);}
        }
    }
    if events{
        if let Some(t)=trip{
            if let Some(c)=f.carriers.iter().find(|c|c.who==t.carrier&&c.idle&&c.at==t.anchor.at
                &&c.count==1&&c.passenger==Some(t.passenger)&&c.landing)
                &&hazards(contacts,c.who.ty).is_some_and(|h|mobility::risk_clear(c.at,c.at,&h))
                &&hazards(contacts,t.passenger.ty).is_some_and(|h|mobility::risk_clear(c.at,c.at,&h)){
                f.choices.push(s::Choice{who:c.who,at:c.at,action:s::Action::Unload{passenger:t.passenger,anchor:t.anchor},utility:2000});
            }
        }else if tracked.is_none(){
            for c in f.carriers.iter().filter(|c|c.idle&&c.hp>=80&&c.count==0&&c.space>=1&&!blocked.contains(&c.who.id.native)){
                if client::budget_left()<FLOOR{break;}
                let Some(h)=hazards(contacts,c.who.ty)else{continue;};
                for a in f.actors.iter().filter(|a|a.kind==s::Kind::Infantry&&a.hp>=80&&ready(**a)&&adjacent(a.at,c.at)){
                    let Some(ih)=hazards(contacts,a.who.ty)else{continue;};
                    if !mobility::risk_clear(a.at,c.at,&ih){continue;}
                    if let Some(anchor)=mobility::anchors(assets,c.at,c.who.ty,false).into_iter()
                        .find(|p|(8..=32).contains(&m::distance(c.at,p.at))&&landing(p.at)
                            &&mobility::risk_clear(p.at,p.at,&ih)&&mobility::risk_clear(c.at,p.at,&h)
                            &&mobility::best_step(c.who.ty,c.at,p.at,None,&h).is_some()){
                        f.choices.push(s::Choice{who:a.who,at:a.at,action:s::Action::Board{carrier:c.who,anchor},utility:1000});
                        break;
                    }
                }
            }
        }
    }
    for &a in &f.actors{
        if client::budget_left()<FLOOR{break;}
        if a.kind==s::Kind::Infantry||!ready(a)||blocked.contains(&a.who.id.native){continue;}
        let Some(h)=hazards(contacts,a.who.ty)else{continue;};
        let mut ts:Vec<_>=f.targets.iter().copied().filter(|t|match a.kind{
            s::Kind::Engineer=>matches!(t.kind,s::TargetKind::Capture|s::TargetKind::EnemyCapture|s::TargetKind::Repair),
            s::Kind::Spy=>t.kind==s::TargetKind::Spy,s::Kind::Wounded=>t.kind==s::TargetKind::Depot,
            _=>false}).filter(|t|m::distance(a.at,t.at)<=24).collect();
        // Key computed once; distant expensive assets cannot preempt local
        // ready objectives or cause unbounded route reviews.
        ts.sort_by_cached_key(|t|(std::cmp::Reverse(target_priority(*t).saturating_sub(u64::from(m::distance(a.at,t.at))*12)),t.raw));
        for t in ts.into_iter().take(6){
            // Pending effect rows do not automatically provide a new target.
            if !match t.kind{
                s::TargetKind::Capture|s::TargetKind::EnemyCapture=>t.own.is_none()&&capture_rule(t),
                s::TargetKind::Spy=>t.own.is_none()&&spy_rule(t),
                s::TargetKind::Repair=>t.own.is_some()&&repair_rule(t),
                s::TargetKind::Depot=>t.own.is_some()&&depot_rule(t),
                s::TargetKind::Garrison=>false, // group projection owns these choices
            }{continue;}
            if let Some(q)=target_choice(a,t,&h){f.choices.push(q);break;}
        }
    }
    f
}
pub(super) fn admit(me:House,grant:Delegation,ledger:&IdentityLedger,who:s::Identity,at:CellKey,
    action:s::Action,frame:Option<&s::Frame>)->bool{
    let Some(f)=frame else{return false;};
    if !f.complete||u64::try_from(client::frame())!=Ok(f.at)
        ||!f.choices.iter().any(|q|q.who==who&&q.at.cell==at&&q.action==action){return false;}
    if let s::Action::GroupBoard{q}|s::Action::GroupUnload{q}=action{
        return group::admit(me,grant,ledger,who,at,q,matches!(action,s::Action::GroupBoard{..}),f);
    }
    if let s::Action::Unload{passenger,anchor}=action{
        let Some(c)=f.carriers.iter().find(|c|c.who==who&&c.at==anchor.at)else{return false;};
        let trip=s::Trip{carrier:who,passenger,anchor,boarded:f.at};
        return c.idle&&c.count==1&&c.landing&&c.passenger==Some(passenger)
            &&mobility::current_pad(me,anchor,false,ledger)&&read_carrier(me,grant,who,Some(trip))==Some(*c);
    }
    let Some(a)=f.actors.iter().find(|a|a.who==who&&a.at.cell==at)else{return false;};
    if !ready(*a)||read_actor(me,who)!=Some(*a){return false;}
    if let s::Action::Board{carrier,anchor}=action{
        let Some(c)=f.carriers.iter().find(|c|c.who==carrier)else{return false;};
        return ledger.own(carrier.id.native).is_some_and(|o|o.id==carrier.id&&o.ty==carrier.ty)
            &&grant.allows_entity(Domain::Forces,grouped(Techno(carrier.id.native)))
            &&c.idle&&c.count==0&&c.space>=1&&adjacent(a.at,c.at)&&landing(anchor.at)
            &&read_carrier(me,grant,carrier,None)==Some(*c)&&mobility::current_pad(me,anchor,false,ledger)
            &&mobility::route(carrier.ty,Cell(c.at.cell.0)).is_some_and(|(z,p,id)|
                client::get(Cell(anchor.at.cell.0),z)==Ok(id)&&client::get(Cell(anchor.at.cell.0),p)==Ok(1)
                &&client::get(Cell(anchor.at.cell.0),Prop::Obstructed)==Ok(0));
    }
    let Some(t)=action.target()else{return false;};
    if target(me,t.raw,t.ty,t.kind,t.own)!=Some(t)
        ||t.own.is_some_and(|id|!ledger.own(id.native).is_some_and(|o|o.id==id&&o.ty==t.ty)){return false;}
    if !match t.kind{
        s::TargetKind::Capture|s::TargetKind::EnemyCapture=>capture_rule(t),
        s::TargetKind::Spy=>spy_rule(t),
        s::TargetKind::Repair=>repair_rule(t),
        s::TargetKind::Depot=>depot_rule(t),
        s::TargetKind::Garrison=>matches!(action,s::Action::Stage{..})&&group::occupier(*a)&&group::garrison_rule(t.ty)
            &&f.groups.sites.iter().any(|s|s.raw==t.raw&&s.ty==t.ty&&s.at==t.at&&s.owner==t.owner),
    }{return false;}
    match action{
        s::Action::Stage{post,..}=>facts(*a).is_some_and(|f|open(post,f)&&engagement::clear_segment(f,
            Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000)),
        s::Action::Capture{..}|s::Action::Repair{..}|s::Action::Infiltrate{..}=>perimeter(t).contains(&a.at)
            &&facts(*a).is_some_and(|f|open(a.at,f)),
        _=>false,
    }
}
/// One current quote for an existing native specialist objective. No generic
/// recruit is inserted in the ordinary fighting-strength roster.
pub(super) fn recruit(me:House,own:&[(ActorId,i64)],now:u64,allow_engineer:bool,allow_spy:bool)->Option<s::Recruit>{
    let mut types=std::collections::BTreeSet::new();
    let (mut engineer,mut spy)=(false,false);
    for &(_,ty) in own{
        if client::budget_left()<FLOOR||types.len()>=64{return None;}
        if types.insert(ty){
            match kind(ty){Some(s::Kind::Engineer)=>engineer=true,Some(s::Kind::Spy)=>spy=true,_=>{}}
        }
    }
    let want_engineer=allow_engineer&&!engineer;
    let want_spy=allow_spy&&!spy;
    let mut objective=None;
    if want_engineer{
        let scan=pages::<16>(Find::objects().seen_by(me).where_prop(Prop::Category,Op::Eq,Category::Building as i64)
            .where_prop(Prop::Relation,Op::Eq,Relation::Neutral as i64).where_prop(Prop::Visible,Op::Eq,1)
            .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::HealthPercent,Op::Gt,0),1);
        for raw in scan.handles.into_iter().take(8){
            if client::budget_left()<FLOOR{return None;}
            if let Ok(ty)=client::get(Techno(raw),Prop::Type)
                &&let Some(t)=target(me,raw,ty,s::TargetKind::Capture,None)&&capture_rule(t){
                objective=Some((s::Kind::Engineer,t));break;
            }
        }
        if objective.is_none(){
            let scan=pages::<16>(Find::objects().seen_by(me).where_prop(Prop::Category,Op::Eq,Category::Building as i64)
                .where_prop(Prop::Relation,Op::Eq,Relation::Enemy as i64).where_prop(Prop::Visible,Op::Eq,1)
                .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::HealthPercent,Op::Gt,0),1);
            for raw in scan.handles.into_iter().take(8){
                if client::budget_left()<FLOOR{return None;}
                if let Ok(ty)=client::get(Techno(raw),Prop::Type)
                    &&let Some(t)=target(me,raw,ty,s::TargetKind::EnemyCapture,None)&&capture_rule(t){
                    if objective.is_none_or(|(_,old)|target_priority(t)>target_priority(old)){objective=Some((s::Kind::Engineer,t));}
                }
            }
        }
        if objective.is_none(){
            for &(id,ty) in own.iter().take(32){
                if client::budget_left()<FLOOR{return None;}
                if let Some(t)=target(me,id.native,ty,s::TargetKind::Repair,Some(id))&&repair_rule(t){
                    objective=Some((s::Kind::Engineer,t));break;
                }
            }
        }
    }
    if objective.is_none()&&want_spy{
        let scan=pages::<16>(Find::objects().seen_by(me).where_prop(Prop::Category,Op::Eq,Category::Building as i64)
            .where_prop(Prop::Relation,Op::Eq,Relation::Enemy as i64).where_prop(Prop::Visible,Op::Eq,1)
            .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::HealthPercent,Op::Gt,0),1);
        for raw in scan.handles.into_iter().take(8){
            if client::budget_left()<FLOOR{return None;}
            if let Ok(ty)=client::get(Techno(raw),Prop::Type)
                &&let Some(t)=target(me,raw,ty,s::TargetKind::Spy,None)&&spy_rule(t){
                if objective.is_none_or(|(_,old)|target_priority(t)>target_priority(old)){objective=Some((s::Kind::Spy,t));}
            }
        }
    }
    let (wanted,objective)=objective?;
    let rows=pages::<16>(Find::types(TypeRef::any(NameKind::TechnoType)).seen_by(me)
        .where_prop(Prop::Buildable,Op::Eq,1).where_prop(Prop::Category,Op::Eq,Category::Infantry as i64),2).complete().ok()?;
    let mut best=None;
    for ty in rows{
        if client::budget_left()<FLOOR{return None;}
        if kind(ty)!=Some(wanted){continue;}
        let cost=client::get(TypeRef(ty),Prop::Cost).ok()?;
        if cost>0&&best.as_ref().is_none_or(|q:&s::Recruit|(cost,ty)<(q.cost,q.ty)){
            best=Some(s::Recruit{at:now,kind:wanted,ty,cost,objective});
        }
    }
    best
}
pub(super) fn is_specialist(ty:i64)->bool{matches!(kind(ty),Some(s::Kind::Engineer|s::Kind::Spy))}
pub(super) fn recruit_admit(me:House,ty:i64,q:Option<s::Recruit>)->bool{
    q.is_some_and(|q|q.ty==ty&&u64::try_from(client::frame())==Ok(q.at)&&kind(ty)==Some(q.kind)
        &&client::get(TypeRef(ty),Prop::Cost)==Ok(q.cost)
        &&target(me,q.objective.raw,q.objective.ty,q.objective.kind,q.objective.own)==Some(q.objective)
        &&match q.objective.kind{
            s::TargetKind::Capture|s::TargetKind::EnemyCapture=>capture_rule(q.objective),s::TargetKind::Repair=>repair_rule(q.objective),
            s::TargetKind::Spy=>spy_rule(q.objective),s::TargetKind::Depot|s::TargetKind::Garrison=>false,
        })
}
