//! M06 native projection and last-mile recheck. The policy cannot call SDK.
//! Ordinary surface ships and finite-ammo airport aircraft only. Amphibious
//! ferry movement is admitted only when every aboard actor is positively own.
use super::*;
use skylyn::ra2::{l0::{combat::{DirectFire,WeaponMatch},plan_policy::BuildPlanItem as Item},
    runtime::{mobility::{self as m,Action,Choice,Contact,Convoy,Frame,Intent,Kind,Native,Pad,TargetDomain,Unit},
        front::{rotation::Post,tactical::Ring}}};
use vera20k_sdk::Layer;
use aux_production::{name,flag,integer,direct_match};

const FLOOR:i32=195_000;
const PAIRS:usize=6;
const ACTORS:usize=3;
const ACTIVE_REVIEW:usize=6;
use skylyn::ra2::runtime::specialist::group::{Mode as GroupMode,Plan};
use skylyn::ra2::runtime::aux_production::Contact as SeaMemory;

pub(super) fn post(c:Cell)->Post{Post{cell:CellKey(c.0),xy:(c.x(),c.y())}}
fn ordinary(n:&str)->Option<bool>{
    if integer(n,"TurretCount",0)?>0{return Some(false);}
    for k in ["Gunner","DeployFire","DeployToFire","IsGattling","OpenTopped","Suicide","Spawned"]{
        if flag(n,k,false)?{return Some(false);}
    }
    Some(rule(n,"Spawns")?.is_empty()&&rule(n,"DeploysInto")?.is_empty()
        &&rule(n,"Enslaves")?.is_empty()&&rule(n,"MovementRestrictedTo")?.is_empty())
}
pub(super) fn mode(ty:i64)->Option<Kind>{
    let t=TypeRef(ty);
    let cat=client::get(t,Prop::Category).ok()?;
    if cat!=Category::Vehicle as i64&&cat!=Category::Aircraft as i64{return None;}
    let n=name(ty)?;
    if !ordinary(&n)?{return None;}
    if cat==Category::Aircraft as i64&&flag(&n,"AirportBound",false)?
        &&integer(&n,"Ammo",-1)?>0&&integer(&n,"Passengers",0)?==0
        &&!flag(&n,"Carryall",false)?&& !flag(&n,"AirTransport",false)?{
        return Some(Kind::Sortie);
    }
    if cat!=Category::Vehicle as i64||!flag(&n,"Naval",false)?{return None;}
    let underwater=flag(&n,"Underwater",false)?;
    let speed=rule(&n,"SpeedType")?.to_ascii_lowercase();
    let zone=rule(&n,"MovementZone")?.to_ascii_lowercase();
    if speed=="float"&&zone=="water"&&integer(&n,"Passengers",0)?==0
        &&matches!(integer(&n,"NavalTargeting",0)?,0..=6){return Some(Kind::Sea);}
    if underwater{return None;}
    if ((speed=="floatbeach"&&zone=="waterbeach")||(speed=="amphibious"&&zone=="amphibious"))
        &&integer(&n,"Passengers",0)?>0&&rule(&n,"Primary")?.is_empty()&&rule(&n,"Secondary")?.is_empty(){
        return Some(Kind::Ferry);
    }
    None
}
pub(super) fn route(ty:i64,c:Cell)->Option<(Prop,Prop,i64)>{
    let n=name(ty)?;
    let (z,p)=match (rule(&n,"MovementZone")?.to_ascii_lowercase().as_str(),
        rule(&n,"SpeedType")?.to_ascii_lowercase().as_str()){
        ("water","float")=>(Prop::Zone_Water,Prop::Passable_Float),
        ("waterbeach","floatbeach")=>(Prop::Zone_WaterBeach,Prop::Passable_FloatBeach),
        ("amphibious","amphibious")=>(Prop::Zone_Amphibious,Prop::Passable_Amphibious),
        _=>return None,
    };
    let id=client::get(c,z).ok()?;
    (id>0&&client::get(c,p)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)).then_some((z,p,id))
}
pub(super) fn read_native(u:Techno,ty:i64,kind:Kind,at:Post)->Option<Native>{
    if client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::Transport)!=Ok(NO_HANDLE)
        ||client::get(u,Prop::Parasite)!=Ok(NO_HANDLE)||client::get(u,Prop::Deployed)!=Ok(0)
        ||client::get(u,Prop::OnBridge)!=Ok(0)||!unselected(u){return None;}
    let mission=client::get(u,Prop::Mission).ok()?;
    let intent=if idle(u){Intent::Idle}else if mission==Mission::Attack as i64{Intent::Attack}
        else if mission==Mission::Move as i64{Intent::Move}
        else if [Mission::Enter as i64,Mission::Return as i64].contains(&mission){Intent::Return}
        else{Intent::Other};
    let layer=client::get(u,Prop::Layer).ok()?;
    let landed=[Layer::Ground as i64,Layer::Surface as i64].contains(&layer);
    let n=name(ty)?;
    let capacity=if kind==Kind::Sortie{i64::from(integer(&n,"Ammo",-1)?)}else{0};
    let ammo=if kind==Kind::Sortie{client::get(u,Prop::Ammo).ok()?}else{0};
    let hp=client::get(u,Prop::HealthPercent).ok()?;
    let passengers=client::get(u,Prop::PassengerCount).ok()?;
    Some(Native{intent,target:client::get(u,Prop::Target).ok()?,destination:client::get(u,Prop::Destination).ok()?,
        landed,ammo,capacity,ready:client::get(u,Prop::WeaponReady)==Ok(1)
            &&client::get(u,Prop::DisableWeapons)==Ok(0),hp:u16::try_from(hp).ok()?,
        passengers,zone:if kind==Kind::Sortie{0}else{route(ty,Cell(at.cell.0)).map_or(0,|(_,_,z)|z)}})
}
// Only rule-known real docks on own ready airfields. Distance is proximity,
// not free-pad reservation; native aircraft mission owns recovery/rearm.
fn compatible_dock(ty:i64,pad_ty:i64)->Option<bool>{
    let n=name(ty)?;
    let docks=rule(&n,"Dock")?;
    let building=name(pad_ty)?;
    Some(!docks.is_empty()&&docks.split(',').any(|s|s.trim().eq_ignore_ascii_case(&building))
        &&integer(&building,"NumberOfDocks",1)?>0)
}
fn airports(u:Post,ty:i64,assets:&[Asset],radius:u16,powered:bool)->Vec<Pad>{
    let mut rows:Vec<_>=assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Aircraft))
        .filter_map(|a|{
            let at=post(Cell(a.cell.0));
            (m::distance(u,at)<=radius).then_some(Pad{id:a.id,ty:a.ty,at})
        }).collect();
    rows.sort_by_key(|p|(m::distance(u,p.at),p.id));
    rows.into_iter().take(12).filter(|p|client::budget_left()>=FLOOR
        &&compatible_dock(ty,p.ty)==Some(true)&&(!powered||client::get(Techno(p.id.native),Prop::Online)==Ok(1))).collect()
}
fn dock(u:Post,ty:i64,assets:&[Asset])->Option<Pad>{airports(u,ty,assets,4,false).into_iter().next()}
/// Every raster sample on an air leg must be positively revealed and
/// accessible to Winged movement. Ground obstruction is irrelevant to flight.
fn air_leg_known(from:Post,to:Post,floor:i32)->bool{
    if m::distance(from,to)>48{return false;}
    let (mut x,mut y)=(i32::from(from.xy.0),i32::from(from.xy.1));
    let (gx,gy)=(i32::from(to.xy.0),i32::from(to.xy.1));
    let dx=(gx-x).abs();let dy=-(gy-y).abs();
    let sx=(gx-x).signum();let sy=(gy-y).signum();let mut err=dx+dy;
    loop{
        if client::budget_left()<floor{return false;}
        let (Ok(cx),Ok(cy))=(u16::try_from(x),u16::try_from(y))else{return false;};
        let cell=Cell::at(cx,cy);
        if client::get(cell,Prop::Revealed)!=Ok(1)||client::get(cell,Prop::Passable_Winged)!=Ok(1){return false;}
        if x==gx&&y==gy{return true;}
        let e=2*err;if e>=dy{err+=dy;x+=sx;}if e<=dx{err+=dx;y+=sy;}
    }
}
pub(super) fn exact_cargo(me:House,grant:Delegation,u:Techno,count:i64)->Option<Vec<(i64,i64)>>{
    if !(1..=8).contains(&count)||client::budget_left()<FIND_RESERVE{return None;}
    // Use own-only query, including off-map rows. A missing/filtered native
    // passenger enumeration is not proof of empty or transferable cargo.
    let scan=pages::<16>(Find::objects().owned_by(me).where_prop(Prop::Transport,Op::Eq,u.0),1);
    let rows=scan.complete().ok()?;
    if rows.len()!=count as usize{return None;}
    let mut cargo=Vec::new();
    for raw in rows{
        let p=Techno(raw);
        if raw==u.0||client::get(p,Prop::Owner)!=Ok(me.0)||client::get(p,Prop::Transport)!=Ok(u.0)
            ||client::get(p,Prop::OnMap)!=Ok(0)||!client::get(p,Prop::HealthPercent).is_ok_and(|h|h>0)
            ||!grant.allows_entity(Domain::Forces,grouped(p)){return None;}
        cargo.push((raw,client::get(p,Prop::Type).ok()?));
    }
    cargo.sort_unstable();cargo.dedup();
    (cargo.len()==count as usize).then_some(cargo)
}
// Last-mile exact counts and every observed aboard handle are re-read;
 // no second expensive Find or guessed enumeration at the writer.
pub(super) fn cargo_matches(me:House,grant:Delegation,u:Techno,count:i64,cargo:&[(i64,i64)])->bool{
    (1..=8).contains(&count)&&cargo.len()==count as usize
        &&client::get(u,Prop::PassengerCount)==Ok(count)
        &&cargo.iter().all(|&(raw,ty)|{
            if client::budget_left()<MIN_BUDGET+10_000{return false;}
            let p=Techno(raw);
            raw!=u.0&&client::get(p,Prop::Owner)==Ok(me.0)&&client::get(p,Prop::Type)==Ok(ty)
                &&client::get(p,Prop::Transport)==Ok(u.0)&&client::get(p,Prop::OnMap)==Ok(0)
                &&client::get(p,Prop::HealthPercent).is_ok_and(|h|h>0)
                &&grant.allows_entity(Domain::Forces,grouped(p))
        })
}
fn ring(f:DirectFire)->Ring{Ring{minimum:f.minimum_range_leptons,maximum:f.range_leptons,
    volley:f.volley_milli,rate90:f.output90_milli}}
fn gun(n:&str,slot:usize,rank:i64)->Option<String>{
    let base=if slot==0{"Primary"}else{"Secondary"};
    if rank==2{
        let e=rule(n,&format!("Elite{base}"))?;
        if !e.is_empty(){return Some(e);}
    }
    rule(n,base)
}
fn fire(u:Techno,ty:i64,kind:Kind,c:Contact)->Option<Ring>{
    let n=name(ty)?;
    let t=name(c.ty)?;
    if c.domain==TargetDomain::Air||flag(&t,"JumpJet",false)?||flag(&t,"BalloonHover",false)?{return None;}
    if flag(&t,"Underwater",false)?&&(kind!=Kind::Sea||c.domain!=TargetDomain::Sea
        ||!matches!(integer(&n,"NavalTargeting",0)?,1|2)){return None;}
    if c.domain==TargetDomain::Sea&&(!rule(&t,"SpeedType")?.eq_ignore_ascii_case("Float")
        ||client::get(Techno(c.id),Prop::OnBridge)!=Ok(0)){return None;}
    if c.domain==TargetDomain::Land&&(!engagement::type_ground(c.ty,c.building)?
        ||client::get(Techno(c.id),Prop::OnBridge)!=Ok(0)){return None;}
    if kind==Kind::Sea&&c.domain==TargetDomain::Sea{
        let cell=Cell(client::get(u,Prop::Cell).ok()?);
        let (zone,pass,id)=route(ty,cell)?;
        let target_cell=Cell(c.at.cell.0);
        if client::get(target_cell,zone)!=Ok(id)||client::get(target_cell,pass)!=Ok(1){return None;}
    }
    let rank=client::get(u,Prop::Rank).ok()?;
    if !matches!(rank,0..=2){return None;}
    let slot=if kind==Kind::Sea{
        aux_production::naval_slot(&n,&t)??
    }else{
        // Fixed-wing alternate modes are deferred; only an ordinary single
        // attack gun is admitted, not a mixed AA/AG or special mode guess.
        if !gun(&n,1,rank)?.is_empty(){return None;}0
    };
    let WeaponMatch::Direct(f)=direct_match(&gun(&n,slot,rank)?,c.ty,false)? else{return None;};
    let mods=(client::get(u,Prop::WeaponRangeMultiplier).ok()?,client::get(u,Prop::WeaponRangeExtra).ok()?);
    if mods.0<=0{return None;}
    engagement::adjusted(ring(f),mods,false)
}
pub(super) fn danger(c:Contact,own:i64,airborne:bool)->Option<i32>{
    let n=name(c.ty)?;
    if !ordinary(&n)?||integer(&n,"Passengers",0)?>0||integer(&n,"MaxNumberOccupants",0)?>0
        ||flag(&n,"CanBeOccupied",false)?||flag(&n,"C4",false)?
        ||!rule(&n,"SuperWeapon")?.is_empty()||!rule(&n,"SuperWeapon2")?.is_empty(){return None;}
    let mut radius=0;
    // Foreign rank and live range modifiers cannot be read. Union of both
    // ordinary static ranks/slots, with additional margin, not a fire oracle.
    for rank in [0,2]{for slot in [0,1]{
        let w=gun(&n,slot,rank)?;
        if w.is_empty(){continue;}
        match direct_match(&w,own,airborne)?{
            WeaponMatch::Direct(f)=>radius=radius.max(ring(f).threat_reach().saturating_add(4)),
            WeaponMatch::Incompatible=>{},
            WeaponMatch::Unmodeled(_)=>return None,
        }
    }}
    Some(radius)
}
fn hazards(frame:&Frame,ty:i64,kind:Kind)->Option<Vec<(Post,i32)>>{
    if !frame.complete{return None;}
    let mut out=Vec::new();
    for &c in &frame.contacts{
        if client::budget_left()<FLOOR{return None;}
        let r=danger(c,ty,kind==Kind::Sortie)?;
        if r>0{out.push((c.at,r));}
    }
    Some(out)
}
pub(super) fn risk_clear(from:Post,to:Post,h:&[(Post,i32)])->bool{
    !h.iter().any(|&(p,r)|m::intersects(from,to,p,r))
}
pub(super) fn best_step(ty:i64,from:Post,goal:Post,desired:Option<Ring>,h:&[(Post,i32)])->Option<Post>{
    let facts=route(ty,Cell(from.cell.0))?;
    let mut memo=BTreeMap::new();
    let mut best=None;
    for len in [4i32,2,1]{for (dx,dy) in [(0,-1),(-1,0),(1,0),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)]{
        if client::budget_left()<FLOOR{return best.map(|(_,p)|p);}
        let (Ok(x),Ok(y))=(u16::try_from(i32::from(from.xy.0)+len*dx),
            u16::try_from(i32::from(from.xy.1)+len*dy))else{continue;};
        let p=post(Cell::at(x,y));
        let d=m::distance(p,goal);
        if d>=m::distance(from,goal)||!risk_clear(from,p,h)
            ||!engagement::clear_segment(facts,Cell(from.cell.0),Cell(p.cell.0),&mut memo,FLOOR){continue;}
        let key=(std::cmp::Reverse(desired.is_some_and(|r|m::fire_ring(r,p,goal))),d,p.cell.0);
        if best.as_ref().is_none_or(|(k,_)|key<*k){best=Some((key,p));}
    }}
    best.map(|(_,p)|p)
}
pub(super) fn anchors(assets:&[Asset],from:Post,ty:i64,committed:bool)->Vec<Pad>{
    let Some((z,p,id))=route(ty,Cell(from.cell.0))else{return vec![];};
    let mut out=vec![];
    let origin_land=if !committed&&client::get(Cell(from.cell.0),Prop::Passable_Foot)==Ok(1){
        client::get(Cell(from.cell.0),Prop::Zone_Infantry).ok().filter(|&v|v>0)
    }else{None};
    // Only actual friendly ready construction yards, with a positively
    // walkable land-side cell connected to this amphibious component.
    for a in assets.iter().filter(|a|a.role==Role::Yard&&a.ready).take(4){
        let base=Cell(a.cell.0);
        for (dx,dy) in [(0i32,-4i32),(-4,0),(4,0),(0,4)]{
            if client::budget_left()<FLOOR{return out;}
            let (Ok(x),Ok(y))=(u16::try_from(i32::from(base.x())+dx),u16::try_from(i32::from(base.y())+dy))
                else{continue;};
            let c=Cell::at(x,y);let at=post(c);
            if m::distance(from,at)>32||client::get(c,Prop::Revealed)!=Ok(1)
                ||client::get(c,Prop::Obstructed)!=Ok(0)||client::get(c,Prop::BridgeDeck)!=Ok(0)
                ||client::get(c,Prop::Passable_Foot)!=Ok(1)||client::get(c,p)!=Ok(1)
                ||client::get(c,z)!=Ok(id)
                ||!client::get(c,Prop::Zone_Infantry).is_ok_and(|n|n>0&&origin_land!=Some(n)){continue;}
            out.push(Pad{id:a.id,ty:a.ty,at});
        }
    }
    out.sort_by_key(|p|(m::distance(from,p.at),p.id,p.at.cell.0));out
}
fn choices(u:Techno,unit:&Unit,frame:&Frame,assets:&[Asset],goal:Option<Pad>,focus:Option<(i64,i64)>,
    patrol:Option<Post>,recent:&[Post],memories:&[SeaMemory],plans:&[Plan],now:u64)->Vec<Choice>{
    let mut out=vec![];
    let n=unit.native;
    if n.intent!=Intent::Idle||n.destination!=0||n.target!=0{return out;}
    if unit.kind==Kind::Sortie&&(!n.landed||unit.pad.is_none()){
        // A missing dock lookup is not proof of an orphan at a nearby base.
        if n.landed&&assets.iter().any(|a|a.role==Role::Building(Item::Aircraft)
            &&m::distance(unit.at,post(Cell(a.cell.0)))<=4){return out;}
        if n.hp>=25&&n.capacity>0&&n.passengers==0&&let Some(h)=hazards(frame,unit.ty,unit.kind){
            for pad in airports(unit.at,unit.ty,assets,48,true).into_iter().take(4){
                if m::escape_clear(unit.at,pad.at,&h)&&air_leg_known(unit.at,pad.at,FLOOR){
                    out.push(Choice{action:Action::Recover{pad},utility:1000-u64::from(m::distance(unit.at,pad.at))});break;
                }
            }
        }
        return out;
    }
    if !n.landed||n.hp<60{return out;}
    if unit.kind==Kind::Ferry{
        let h=hazards(frame,unit.ty,unit.kind);
        if !unit.cargo_complete||n.passengers<=0{return out;}
        if let Some(h)=h{
            let a=anchors(assets,unit.at,unit.ty,goal.is_some());
            // A committed anchor is preserved across legs. New tickets
            // require a separated own foothold; never move to a hidden goal.
            for anchor in a.into_iter().filter(|a|goal.map_or(m::distance(unit.at,a.at)>=8,|g|g==*a)).take(2){
                if let Some(post)=best_step(unit.ty,unit.at,anchor.at,None,&h){
                    out.push(Choice{action:Action::Ferry{anchor,post},utility:100});break;
                }
            }
        }
        return out;
    }
    let mut targets=frame.contacts.clone();
    targets.sort_by_key(|c|(focus!=Some((c.id,c.ty)),m::distance(unit.at,c.at),c.id));
    let mut candidates=Vec::new();
    for target in targets.into_iter().filter(|c|c.domain!=TargetDomain::Air).take(PAIRS){
        if client::budget_left()<FLOOR{break;}
        if let Some(r)=fire(u,unit.ty,unit.kind,target){
            if unit.kind==Kind::Sea&&n.ready&&m::fire_ring(r,unit.at,target.at){
                out.push(Choice{action:Action::Fire{target},utility:10_000+r.rate90.min(100_000)/1000});
            }else{candidates.push((target,r));}
        }
    }
    if !out.is_empty(){return out;}
    let h=hazards(frame,unit.ty,unit.kind);
    for (target,r) in candidates{
        if client::budget_left()<FLOOR{break;}
        let d=m::distance(unit.at,target.at);
        match unit.kind{
            Kind::Sea=>{
                if target.domain==TargetDomain::Sea{
                    let Some((z,_,id))=route(unit.ty,Cell(unit.at.cell.0))else{continue;};
                    if client::get(Cell(target.at.cell.0),z)!=Ok(id){continue;}
                }
                if d<=24&&let Some(h)=&h
                    &&let Some(post)=best_step(unit.ty,unit.at,target.at,Some(r),h){
                    out.push(Choice{action:Action::Sail{target,post},utility:1000+u64::from(24-d)});
                }
            }
            Kind::Sortie=>{
                if n.hp>=80&&n.ready&&n.capacity>0&&n.ammo==n.capacity&&d<=32
                    &&let (Some(pad),Some(h))=(unit.pad,&h)
                    &&client::get(Techno(pad.id.native),Prop::Online)==Ok(1)
                    &&risk_clear(pad.at,target.at,h)&&risk_clear(unit.at,target.at,h)
                    &&air_leg_known(unit.at,target.at,FLOOR)&&air_leg_known(target.at,pad.at,FLOOR){
                    out.push(Choice{action:Action::Launch{target,pad},utility:5000+r.volley.min(100_000)/1000});
                }
            }
            Kind::Ferry=>{}
        }
    }
    if out.is_empty()&&unit.kind==Kind::Sea&&n.hp>=80&&n.passengers==0&&let Some(h)=h{
        for t in plans.iter().filter(|t|t.site.mode==GroupMode::Ferry&&t.travel){
            let (Some(id),Some(anchor))=(t.site.own,t.anchor)else{continue;};
            let Some(v)=frame.units.iter().find(|v|v.id==id&&v.ty==t.site.ty&&v.kind==Kind::Ferry
                &&v.cargo_complete&&v.native.passengers>0&&v.cargo==t.manifest().rows())else{continue;};
            if !(6..=24).contains(&m::distance(unit.at,v.at))
                ||!route(unit.ty,Cell(unit.at.cell.0)).is_some_and(|(z,p,id)|
                    client::get(Cell(v.at.cell.0),z)==Ok(id)&&client::get(Cell(v.at.cell.0),p)==Ok(1))
                ||!assets.iter().any(|a|a.id==anchor.id&&a.ty==anchor.ty&&a.ready&&a.role==Role::Yard){continue;}
            let convoy=Convoy{id,ty:v.ty,at:v.at,anchor};
            if let Some(post)=best_step(unit.ty,unit.at,v.at,None,&h)
                &&m::distance(post,v.at)>=3{
                out.push(Choice{action:Action::Escort{convoy,post},utility:600});break;
            }
        }
        if out.is_empty(){
            let goals=patrol_candidates(unit,patrol,recent,memories,frame,now,&h);
            for goal in goals.into_iter().take(3){
                if let Some(post)=best_step(unit.ty,unit.at,goal,None,&h){
                    out.push(Choice{action:Action::Patrol{goal,post},utility:80});break;
                }
            }
        }
    }
    out
}
fn patrol_candidates(unit:&Unit,committed:Option<Post>,recent:&[Post],memories:&[SeaMemory],frame:&Frame,now:u64,h:&[(Post,i32)])->Vec<Post>{
    let Some((z,p,id))=route(unit.ty,Cell(unit.at.cell.0))else{return vec![];};
    let valid=|goal:Post|{
        let cell=Cell(goal.cell.0);
        (2..=24).contains(&m::distance(unit.at,goal))
            &&!recent.iter().any(|&v|m::distance(v,goal)<=3)
            &&client::get(cell,Prop::Revealed)==Ok(1)&&client::get(cell,p)==Ok(1)
            &&client::get(cell,z)==Ok(id)&&client::get(cell,Prop::BridgeDeck)==Ok(0)
            &&risk_clear(goal,goal,h)
    };
    if let Some(g)=committed{return if valid(g){vec![g]}else{vec![]};}
    let mut candidates=vec![];
    // Memories contribute coordinates only. No lookup of a remembered raw,
    // and no attack target is ever synthesized from a past sighting.
    for c in memories.iter().filter(|c|c.seen<now&&now-c.seen<=900
        &&!frame.contacts.iter().any(|t|t.id==c.id&&t.ty==c.ty)).take(8){
        if client::budget_left()<FLOOR{break;}
        let g=Post{cell:c.cell,xy:c.xy};
        if valid(g){candidates.push((0,m::distance(unit.at,g),g));}
    }
    for len in [8i32,12,16]{for (dx,dy) in [(0,-1),(-1,0),(1,0),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)]{
        if client::budget_left()<FLOOR{break;}
        let (Ok(x),Ok(y))=(u16::try_from(i32::from(unit.at.xy.0)+len*dx),
            u16::try_from(i32::from(unit.at.xy.1)+len*dy))else{continue;};
        let g=post(Cell::at(x,y));if !valid(g){continue;}
        let fringe=[(-1i32,0),(1,0),(0,-1),(0,1)].into_iter().any(|(dx,dy)|{
            let (Ok(x),Ok(y))=(u16::try_from(i32::from(x)+dx),u16::try_from(i32::from(y)+dy))else{return false;};
            client::get(Cell::at(x,y),Prop::Revealed)==Ok(0)
        });
        candidates.push((if fringe{1}else{2},m::distance(unit.at,g),g));
    }}
    candidates.sort_by_key(|(rank,d,g)|(*rank,*d,g.cell.0));candidates.into_iter().map(|(_,_,g)|g).collect()
}
/// Avoid taking ground-director time when no positive maritime/air type
/// exists in the complete own census. Cheap category and cached naval flag.
pub(super) fn has_actor(own:&[(ActorId,i64)])->bool{
    let mut types=std::collections::BTreeSet::new();
    for &(_,ty) in own{
        if client::budget_left()<255_000||types.len()>=64{break;}
        if !types.insert(ty){continue;}
        let Ok(kind)=client::get(TypeRef(ty),Prop::Category)else{continue;};
        if kind==Category::Aircraft as i64||kind==Category::Vehicle as i64&&aux_production::sea_type(ty)==Some(true){
            return true;
        }
    }
    false
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own:&[(ActorId,i64)],auth:&mut Authority,
    mut frame:Frame,priorities:&[ActorId],goals:&[(ActorId,Pad)],tracked:Option<skylyn::ra2::runtime::specialist::Trip>,
    focus:Option<(i64,i64)>,watch:&[ActorId],patrols:&[(ActorId,Post)],recent:&[Post],memories:&[SeaMemory],
    plans:&[Plan],allow_new:bool,now:u64)->Frame{
    // Reserve observation slots independent of the three new actors. Group
    // ferries and orphan witnesses precede rotated ordinary candidates.
    let mut rows=own.to_vec();
    let priority=|id:&ActorId|if priorities.contains(id){0}else if plans.iter().any(|t|t.site.own==Some(*id)&&t.site.mode==GroupMode::Ferry)
        ||goals.iter().any(|(a,_)|a==id){1}else if watch.contains(id){2}else{3};
    rows.sort_by_key(|(id,_)|(priority(id),*id));
    let pinned=rows.iter().take_while(|(id,_)|priority(id)<3).count();
    if rows.len()>pinned{let len=rows.len()-pinned;rows[pinned..].rotate_left(((now/60) as usize).wrapping_mul(32)%len);}
    let (mut checked,mut active,mut fresh)=(0,0,0);
    for (id,ty) in rows{
        if client::budget_left()<FLOOR{break;}
        let existing=priorities.contains(&id);
        if existing{if active>=ACTIVE_REVIEW{continue;}}else{
            if !allow_new||fresh>=ACTORS||checked>=32{break;}
            checked+=1;
        }
        let Some(kind)=mode(ty)else{continue;};let u=Techno(id.native);
        if !grant.allows_entity(Domain::Forces,grouped(u))||client::get(u,Prop::Owner)!=Ok(me.0)
            ||client::get(u,Prop::Type)!=Ok(ty){continue;}
        let Ok(raw)=client::get(u,Prop::Cell)else{continue;};
        if raw==NO_HANDLE{continue;}
        let at=post(Cell(raw));
        let Some(native)=read_native(u,ty,kind,at)else{continue;};
        let pad=if kind==Kind::Sortie&&native.landed{dock(at,ty,assets)}else{None};
        let cargo=if kind==Kind::Ferry{
            if native.passengers==0{Some(vec![])}
            else if let Some(t)=tracked.filter(|t|t.carrier.id==id&&t.carrier.ty==ty){
                let cargo=vec![(t.passenger.id.native,t.passenger.ty)];
                (native.passengers==1&&cargo_matches(me,grant,u,native.passengers,&cargo)).then_some(cargo)
            }else if let Some(t)=plans.iter().find(|t|t.site.own==Some(id)&&t.site.ty==ty&&t.site.mode==GroupMode::Ferry){
                let cargo=t.manifest().rows();
                // If manifest changed, still attempt fresh exact observation.
                if cargo_matches(me,grant,u,native.passengers,&cargo){Some(cargo)}
                else{exact_cargo(me,grant,u,native.passengers)}
            }else{exact_cargo(me,grant,u,native.passengers)}
        }else{None};
        auth.allowed.insert((id,Domain::Forces));
        frame.units.push(Unit{id,ty,at,kind,native,pad,cargo_complete:cargo.is_some(),
            cargo:cargo.unwrap_or_default(),choices:vec![]});
        if existing{active+=1;}else{fresh+=1;}
    }
    if allow_new{
        // First read all own actors, then quote (escort needs the live convoy).
        for i in 0..frame.units.len(){
            let unit=&frame.units[i];let id=unit.id;
            if priorities.contains(&id)||client::budget_left()<FLOOR{continue;}
            let mut goal=goals.iter().find(|(a,_)|*a==id).map(|(_,p)|*p);
            if let Some(t)=plans.iter().find(|t|t.site.raw==id.native&&t.site.mode==GroupMode::Ferry){
                if !t.travel||t.site.own!=Some(id)||t.site.ty!=unit.ty||t.anchor.is_none_or(|p|
                    !assets.iter().any(|a|a.id==p.id&&a.ty==p.ty&&a.role==Role::Yard&&a.ready)){continue;}
                goal=t.anchor;
            }
            if let Some(t)=tracked.filter(|t|t.carrier.id.native==id.native){
                if t.carrier.id!=id||t.carrier.ty!=unit.ty{continue;}
                goal=Some(t.anchor);
            }
            let result=choices(Techno(id.native),unit,&frame,assets,goal,focus,
                patrols.iter().find(|(a,_)|*a==id).map(|(_,p)|*p),recent,memories,plans,now);
            frame.units[i].choices=result;
        }
    }
    frame
}
pub(super) fn current_pad(me:House,p:Pad,airport:bool,ledger:&IdentityLedger)->bool{
    let u=Techno(p.id.native);
    ledger.own(p.id.native).is_some_and(|o|o.id==p.id&&o.ty==p.ty)
        &&client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(p.ty)
        &&client::get(u,Prop::OnMap)==Ok(1)&&client::get(u,Prop::UnderConstruction)==Ok(0)
        &&client::get(u,Prop::HealthPercent).is_ok_and(|hp|hp>0)
        &&if airport{client::get(u,Prop::Cell)==Ok(p.at.cell.0)&&classify(TypeRef(p.ty))==Some(Role::Building(Item::Aircraft))}
          else{classify(TypeRef(p.ty))==Some(Role::Yard)&&client::get(u,Prop::Cell).is_ok_and(|c|m::distance(post(Cell(c)),p.at)<=4)}
}
pub(super) fn admit(me:House,grant:Delegation,ledger:&IdentityLedger,u:Techno,ty:i64,at:CellKey,
    action:Action,frame:Option<&Frame>)->bool{
    let Some(frame)=frame else{return false;};
    let Some(unit)=frame.units.iter().find(|a|a.id.native==u.0&&a.ty==ty&&a.at.cell==at)else{return false;};
    if u64::try_from(client::frame())!=Ok(frame.observed_at)||client::get(u,Prop::Cell)!=Ok(at.0)
        ||mode(ty)!=Some(unit.kind)||read_native(u,ty,unit.kind,unit.at)!=Some(unit.native)
        ||!unit.admissible(frame,action)||!unit.choices.iter().any(|q|q.action==action){return false;}
    if let Some(c)=action.target(){
        let t=Techno(c.id);
        // Same-tick sighting from the one existing visible-enemy query.
        if client::get(t,Prop::OnMap)!=Ok(1)||client::get(t,Prop::Type)!=Ok(c.ty)
            ||client::get(t,Prop::Cell)!=Ok(c.at.cell.0)||!client::get(t,Prop::Health).is_ok_and(|hp|hp>0)
            ||fire(u,ty,unit.kind,c).is_none(){return false;}
    }
    match action{
        Action::Fire{target}=>fire(u,ty,unit.kind,target).is_some_and(|r|m::fire_ring(r,unit.at,target.at)),
        Action::Launch{pad,target}=>current_pad(me,pad,true,ledger)
            &&compatible_dock(ty,pad.ty)==Some(true)
            &&client::get(Techno(pad.id.native),Prop::Online)==Ok(1)
            &&air_leg_known(unit.at,target.at,MIN_BUDGET+10_000)&&air_leg_known(target.at,pad.at,MIN_BUDGET+10_000),
        Action::Recover{pad}=>current_pad(me,pad,true,ledger)
            &&compatible_dock(ty,pad.ty)==Some(true)
            &&client::get(Techno(pad.id.native),Prop::Online)==Ok(1)&&air_leg_known(unit.at,pad.at,MIN_BUDGET+10_000),
        Action::Patrol{goal,post}=>route(ty,Cell(at.0)).is_some_and(|facts|{
            let cell=Cell(goal.cell.0);
            client::get(cell,Prop::Revealed)==Ok(1)&&client::get(cell,facts.0)==Ok(facts.2)
                &&client::get(cell,facts.1)==Ok(1)&&client::get(cell,Prop::BridgeDeck)==Ok(0)
                &&engagement::clear_segment(facts,Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000)
        }),
        Action::Escort{convoy,post}=>{
            let Some(v)=frame.units.iter().find(|v|v.id==convoy.id&&v.ty==convoy.ty&&v.at==convoy.at)else{return false;};
            let carrier=Techno(convoy.id.native);
            ledger.own(carrier.0).is_some_and(|o|o.id==v.id&&o.ty==v.ty)
                &&client::get(carrier,Prop::Owner)==Ok(me.0)&&client::get(carrier,Prop::Type)==Ok(v.ty)
                &&client::get(carrier,Prop::Cell)==Ok(v.at.cell.0)
                &&grant.allows_entity(Domain::Forces,grouped(carrier))
                &&read_native(carrier,v.ty,Kind::Ferry,v.at)==Some(v.native)
                &&cargo_matches(me,grant,carrier,v.native.passengers,&v.cargo)
                &&current_pad(me,convoy.anchor,false,ledger)
                &&route(ty,Cell(at.0)).is_some_and(|facts|
                    client::get(Cell(v.at.cell.0),facts.0)==Ok(facts.2)
                        &&client::get(Cell(v.at.cell.0),facts.1)==Ok(1)
                        &&engagement::clear_segment(facts,Cell(at.0),Cell(post.cell.0),
                            &mut BTreeMap::new(),MIN_BUDGET+10_000))
        },
        Action::Sail{target,post}=>{
            route(ty,Cell(at.0)).is_some_and(|facts|{
                (target.domain!=TargetDomain::Sea||client::get(Cell(target.at.cell.0),facts.0)==Ok(facts.2))
                &&engagement::clear_segment(facts,Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000)
            })
        }
        Action::Ferry{anchor,post}=>current_pad(me,anchor,false,ledger)
            &&cargo_matches(me,grant,u,unit.native.passengers,&unit.cargo)
            &&route(ty,Cell(at.0)).is_some_and(|facts|{
                let landing=Cell(anchor.at.cell.0);
                client::get(landing,Prop::Passable_Foot)==Ok(1)
                    &&client::get(landing,Prop::BridgeDeck)==Ok(0)
                    &&client::get(landing,Prop::Obstructed)==Ok(0)
                    &&client::get(landing,facts.0)==Ok(facts.2)
                    &&engagement::clear_segment(facts,Cell(at.0),Cell(post.cell.0),
                        &mut BTreeMap::new(),MIN_BUDGET+10_000)
            }),
    }
}

pub(super) fn regional_ore(me:House,assets:&[Asset],auth:&Authority,offers:&[Offer],now:u64)
    ->Option<m::RegionalOre>{
    if !native_mineral_view_available() { return None; }
    let bays:Vec<_>=assets.iter().filter(|a|a.role==Role::Building(Item::Refinery)&&a.ready).collect();
    if bays.is_empty(){return None;}
    let mut bay_ids:Vec<_>=bays.iter().map(|a|a.id).collect();bay_ids.sort_unstable();
    let offer=offers.iter().filter(|o|o.item==Item::Refinery&&o.cost>0).min_by_key(|o|(o.cost,o.product))?;
    // Footing is an actual existing construction yard, outside the nearby
    // refinery service area. This is a separate positive regional sample,
    // not a merge into the old complete local stock/haul estimate.
    for yard in assets.iter().filter(|a|a.role==Role::Yard&&a.ready&&auth.permits(a.id,Domain::Production)).take(4){
        let home=post(Cell(yard.cell.0));
        if client::budget_left()<FLOOR+120_000{return None;}
        if bays.iter().any(|b|m::distance(post(Cell(b.cell.0)),home)<=24){continue;}
        let mut miners=Vec::new();
        let mut facts=None;
        for a in assets.iter().filter(|a|a.role==Role::Truck&&auth.permits(a.id,Domain::Forces)){
            let at=Cell(a.cell.0);
            if m::distance(post(at),home)>12{continue;}
            let Some((zone,pass))=front::ground(TypeRef(a.ty))else{continue;};
            let Ok(id)=client::get(at,zone)else{continue;};
            if id<=0||client::get(at,Prop::BridgeDeck)!=Ok(0)||client::get(at,pass)!=Ok(1){continue;}
            if facts.is_none(){facts=Some((zone,pass,id));}
            if facts==Some((zone,pass,id)){miners.push(a.id);}
        }
        if miners.len()<2{continue;}
        let (zone,pass,id)=facts?;
        let site=super::site(me,offer.product,Cell(yard.cell.0))?;
        if !super::placeable(me,offer.product,site){continue;}
        let raw=pages::<128>(Find::cells().near(Cell(yard.cell.0),12*256)
            .seen_by(me).where_prop(Prop::Ore,Op::Gt,0),2);
        let rows=raw.complete().ok()?;
        let mut stock=0u32;
        for raw in rows{
            if client::budget_left()<FLOOR{return None;}
            let c=Cell(raw);
            if client::get(c,Prop::Ore).ok()?>0&&client::get(c,Prop::Obstructed).ok()?==0
                &&client::get(c,Prop::BridgeDeck).ok()?==0&&client::get(c,zone).ok()?==id
                &&client::get(c,pass).ok()?==1
                &&m::distance(post(c),post(Cell(site.0)))<=14
                &&bays.iter().all(|b|m::distance(post(c),post(Cell(b.cell.0)))>18){
                stock=stock.saturating_add(1);
            }
        }
        if stock>=55{return Some(m::RegionalOre{at:now,yard:yard.id,yard_ty:yard.ty,product:offer.product,site,
            miners,bays:bay_ids,lower_stock:stock,complete:true});}
    }
    None
}
