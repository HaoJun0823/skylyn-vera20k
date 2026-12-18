//! M08–M09 ordinary no-money paradrop or unarmed stock reconnaissance. The native launch remains the
//! authority for legal activation; a cleared apron is not a landing oracle.
use super::*;
use skylyn::ra2::runtime::{ability::{Charge,Frame,Quote,Kind},theater::{Frame as Theater,Focus},mobility as m,front::rotation::Post};
const FLOOR:i32=270_000;
#[path="ability/area.rs"]
mod area;
use skylyn::ra2::runtime::ability::area as ar;
use std::collections::BTreeSet;
use skylyn::ra2::runtime::seat;
// The current Runtime still routes strategic launches through Domain::Abilities.
// Until the strategic domain is separated end-to-end, conservatively require
// both the ordinary ability and the native strategic super-weapon claim.
fn granted(me:House)->bool{client::get(me,Prop::ControlDomains).ok().and_then(seat::delegation).is_some_and(|g|g.abilities&&g.super_weapons)}
fn charge(me:House,raw:i64,ty:i64)->Option<Charge>{
    // Ref wrappers carry the raw tagged reference; Super is not an object.
    let r=Techno(raw);
    if client::get(r,Prop::Owner)!=Ok(me.0)||client::get(r,Prop::Type)!=Ok(ty){return None;}
    let ready=client::get(r,Prop::Ready).ok()?;
    let percent=client::get(r,Prop::ChargePercent).ok()?;
    if ![0,1].contains(&ready)||!(0..=100).contains(&percent){return None;}
    Some(Charge{raw,ty,ready:ready==1,percent})
}
fn name(ty:i64)->Option<String>{
    let mut b=[0;128];Some(client::name_of(NameKind::SuperWeapon,TypeRef(ty).id(),&mut b).ok()?.to_owned())
}
fn recon_rules(n:&str)->bool{
    let configured=rule(n,"SpyPlane.Type");
    let count=rule(n,"SpyPlane.Count");
    let mission=rule(n,"SpyPlane.Mission");
    if !configured.is_some_and(|s|s.is_empty()||s.eq_ignore_ascii_case("SPYP"))
        ||!count.is_some_and(|s|s.is_empty()||s.parse::<u32>().ok()==Some(1))||!mission.is_some_and(|s|s.is_empty()){return false;}
    let Ok(id)=client::lookup(NameKind::TechnoType,"SPYP")else{return false;};
    let ty=TypeRef::new(NameKind::TechnoType,id);
    let Some(infantry)=rule("General","AllyParaDropInf")else{return false;};
    let Some(counts)=rule("General","AllyParaDropNum")else{return false;};
    let inf:Vec<_>=infantry.split(',').map(str::trim).collect();
    let nums:Vec<_>=counts.split(',').map(str::trim).collect();
    // Native stock SPYP uses its camera "weapon" Range and Damage as
    // distance and reveal radius, never as a fired attack in these missions.
    let Ok(camera_id)=client::lookup(NameKind::Weapon,"SpyCameraWeapon")else{return false;};
    let camera=TypeRef::new(NameKind::Weapon,camera_id);
    !infantry.is_empty()&&!counts.is_empty()&&inf.len()==nums.len()&&inf.iter().all(|s|!s.is_empty())
        &&nums.iter().all(|s|s.parse::<u32>().is_ok_and(|n|n>0))
        &&client::get(ty,Prop::Category)==Ok(Category::Aircraft as i64)
        &&rule("SPYP","Primary").is_some_and(|s|s.eq_ignore_ascii_case("SpyCameraWeapon"))
        &&client::get(camera,Prop::Range).is_ok_and(|r|r>0)
        &&client::get(camera,Prop::Damage).is_ok_and(|radius|(1..=20).contains(&radius))
        &&["Secondary","ElitePrimary","EliteSecondary"].into_iter().all(|k|rule("SPYP",k).is_some_and(|s|s.is_empty()||s.eq_ignore_ascii_case("none")))
        &&rule("SPYP","FlyBy").is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),"yes"|"true"|"1"))
        &&["Landable","Selectable"].into_iter().all(|k|rule("SPYP",k).is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),"no"|"false"|"0")))
}
fn recon_target(me:House,q:Quote)->bool{
    let u=Techno(q.threat.id);let c=Cell(q.target.cell.0);
    q.target==q.threat.at&&m::distance(q.core.at,q.target)<=18
        &&client::get(c,Prop::Revealed)==Ok(1)&&client::get(u,Prop::OnMap)==Ok(1)
        &&client::get(u,Prop::Type)==Ok(q.threat.ty)&&client::get(u,Prop::Cell)==Ok(q.target.cell.0)
        &&client::get(u,Prop::Owner).is_ok_and(|h|h!=me.0&&h!=NO_HANDLE)
        &&client::get(u,Prop::Health).is_ok_and(|hp|hp>0)
}
fn allowed(ty:i64)->Option<(String,Kind)>{
    let n=name(ty)?;
    let kind=match rule(&n,"Type")?.to_ascii_lowercase().as_str(){
        "paradrop"|"amerparadrop"=>Kind::Paradrop,
        "spyplane" if recon_rules(&n)=>Kind::Recon,
        _=>return None,
    };
    let money=rule(&n,"Money.Amount")?;
    if !money.is_empty()&&money.parse::<i64>().ok()!=Some(0){return None;}
    for k in ["UseWeeds","UseWeed","ManualControl","UseChargeDrain","PreClick","PostClick","SW.AutoFire","SW.UseAITargeting"]{
        if !matches!(rule(&n,k)?.to_ascii_lowercase().as_str(),""|"no"|"false"|"0"){return None;}
    }
    Some((n,kind))
}
fn provider(me:House,grant:Delegation,raw:i64,ty:i64,n:&str)->bool{
    let u=Techno(raw);
    let Some(b)=aux_production::name(ty)else{return false;};
    client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(ty)
        &&client::get(u,Prop::OnMap)==Ok(1)&&client::get(u,Prop::UnderConstruction)==Ok(0)
        &&client::get(u,Prop::HealthPercent).is_ok_and(|h|h>0)&&grant.allows_entity(Domain::Abilities,grouped(u))
        &&["SuperWeapon","SuperWeapon2"].into_iter().any(|k|rule(&b,k).is_some_and(|s|s.eq_ignore_ascii_case(n)))
}
fn offset(p:Post,dx:i32,dy:i32)->Option<Post>{
    Some(mobility::post(Cell::at(u16::try_from(i32::from(p.xy.0)+dx).ok()?,u16::try_from(i32::from(p.xy.1)+dy).ok()?)))
}
fn apron(p:Post)->bool{
    let id=client::get(Cell(p.cell.0),Prop::Zone_Infantry).ok();
    if !id.is_some_and(|z|z>0){return false;}
    (-1..=1).all(|dx|(-1..=1).all(|dy|offset(p,dx,dy).is_some_and(|q|{
        let c=Cell(q.cell.0);
        client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::Obstructed)==Ok(0)
            &&client::get(c,Prop::BridgeDeck)==Ok(0)&&client::get(c,Prop::Passable_Foot)==Ok(1)
            &&client::get(c,Prop::Zone_Infantry).ok()==id
    })))
}
fn funded(me:House)->bool{
    client::get(me,Prop::PowerOutput).ok().zip(client::get(me,Prop::PowerDrain).ok()).is_some_and(|(a,b)|a>=b)
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],auth:&mut Authority,theater:Option<&Theater>,
    own:&[(ActorId,i64)],interest:Option<(i64,i64)>,watches:&[ar::WatchRequest],blocked:&BTreeSet<i64>,hazards:&[ar::Hazard],
    recon_avoid:&[Post],enabled:bool,now:u64)->Option<Frame>{
    let mut f=Frame{at:now,..Default::default()};
    let t=theater.filter(|t|t.at==now&&t.contacts_complete);
    f.samples=area::samples(me,own,t,watches,now);
    if let Some(t)=t{f.core_health=area::health(me,t);}
    if let Some((raw,ty))=interest{if let Some(c)=charge(me,raw,ty){f.charge.push(c);}return Some(f);}
    // Preserve samples even when no enabled ability or current target exists.
    if !grant.abilities||!grant.super_weapons||!granted(me)||!enabled{return (!watches.is_empty()).then_some(f);}
    let Some(t)=t else{return (!watches.is_empty()).then_some(f);};
    if client::budget_left()<FLOOR+50_000||!funded(me){return Some(f);}
    let Ok(rows)=pages::<16>(Find::super_weapons().owned_by(me).where_prop(Prop::Ready,Op::Eq,1),2).complete()else{return Some(f);};
    let mut best:Option<(i64,Quote,Charge,Option<ar::Proof>)>=None;
    for raw in rows{
        if client::budget_left()<FLOOR{break;}
        let Ok(ty)=client::get(Techno(raw),Prop::Type)else{continue;};
        let Some(c)=charge(me,raw,ty).filter(|c|c.ready&&c.percent==100)else{continue;};
        if let Some((n,p))=area::profile(ty){
            let Some(a)=assets.iter().filter(|a|a.ready&&matches!(a.role,Role::Building(_))&&!blocked.contains(&a.id.native))
                .find(|a|provider(me,grant,a.id.native,a.ty,&n)&&unselected(Techno(a.id.native)))else{continue;};
            if let Some((score,q,proof))=area::candidate(me,grant,t,own,blocked,&f.core_health,a,c,p,now){
                if q.kind==Kind::Reveal&&!proof.unseen.iter().any(|&p|!skylyn::ra2::runtime::long_game::near(recon_avoid,p)){continue;}
                if hazards.iter().any(|h|m::distance(h.center,q.target)<=h.radius.saturating_add(if q.kind.destructive(){proof.profile.guard}else{0})){continue;}
                if best.as_ref().is_none_or(|(s,_,_,_)|score>*s){best=Some((score,q,c,Some(proof)));}
            }
            continue;
        }
        let Some((n,kind))=allowed(ty)else{continue;};
        let Some(Focus{target:threat,threatened:Some(core)})=t.defense()else{continue;};
        let Some(a)=assets.iter().filter(|a|a.ready&&matches!(a.role,Role::Building(_))&&!blocked.contains(&a.id.native))
            .find(|a|provider(me,grant,a.id.native,a.ty,&n)&&unselected(Techno(a.id.native)))else{continue;};
        let mut q=Quote{kind,at:now,provider:a.id,provider_ty:a.ty,raw,ty,type_id:TypeRef(ty).id(),core,threat,target:threat.at};
        let score=if kind==Kind::Recon{
            if !recon_target(me,q){continue;}350
        }else{
            let Some(target)=[(-8,0),(8,0),(0,-8),(0,8),(-8,-8),(-8,8),(8,-8),(8,8)].into_iter().filter_map(|(dx,dy)|offset(core.at,dx,dy))
                .find(|p|client::budget_left()>=FLOOR&&t.contacts.iter().all(|c|m::distance(c.at,*p)>8)
                    &&hazards.iter().all(|h|m::distance(h.center,*p)>h.radius)&&apron(*p))else{continue;};
            q.target=target;10_000
        };
        if hazards.iter().any(|h|m::distance(h.center,q.target)<=h.radius){continue;}
        if best.as_ref().is_none_or(|(s,_,_,_)|score>*s){best=Some((score,q,c,None));}
    }
    if let Some((_,q,c,proof))=best{
        if matches!(q.kind,Kind::Delivery|Kind::Paradrop){
            // Include limbo/cargo too; a previously owned off-map passenger
            // returning is not a newly delivered object.
            if client::budget_left()>=FIND_RESERVE+30_000{
                f.arrival_baseline=pages::<128>(Find::objects().owned_by(me),4).complete().ok()
                    .filter(|v|own.iter().all(|(id,_)|v.contains(&id.native)));
            }
            if q.kind==Kind::Delivery&&f.arrival_baseline.is_none(){return Some(f);}
        }
        if q.kind==Kind::Recon{
            f.reveal_probe=area::unseen(q.target,3);
            if !f.reveal_probe.is_empty()&&f.reveal_probe.iter().all(|&p|skylyn::ra2::runtime::long_game::near(recon_avoid,p)){
                f.reveal_probe.clear();return Some(f);
            }
        }
        auth.allowed.insert((q.provider,Domain::Abilities));
        if q.kind==Kind::Curtain{if let Some(p)=&proof{
            for r in p.rows.iter().filter(|r|m::distance(r.at,q.target)<=1&&r.mech){
                if let Some(id)=r.own{auth.allowed.insert((id,Domain::Forces));}
            }
        }}
        f.charge.push(c);f.quote=Some(q);f.proof=proof;
    }
    Some(f)
}
pub(super) fn debit(q:Quote,frame:Option<&Frame>)->Option<i64>{
    let f=frame.filter(|f|f.at==q.at&&f.quote==Some(q))?;
    if q.kind.area(){f.proof.as_ref().filter(|p|p.profile.kind==q.kind&&p.profile.valid()).map(|p|p.profile.debit)}else{Some(0)}
}
pub(super) fn admit(me:House,grant:Delegation,q:Quote,frame:Option<&Frame>,t:Option<&Theater>,blocked:&BTreeSet<i64>)->bool{
    let Some(f)=frame.filter(|f|f.at==q.at&&f.quote==Some(q)&&u64::try_from(client::frame()).ok()==Some(q.at))else{return false;};
    let Some(t)=t.filter(|t|t.at==q.at&&t.contacts_complete)else{return false;};
    let ready=Charge{raw:q.raw,ty:q.ty,ready:true,percent:100};
    if !grant.abilities||!grant.super_weapons||!granted(me)||!funded(me)||blocked.contains(&q.provider.native)
        ||!f.charge.contains(&ready)||charge(me,q.raw,q.ty)!=Some(ready)
        ||client::get(Techno(q.core.id.native),Prop::Owner)!=Ok(me.0)
        ||client::get(Techno(q.core.id.native),Prop::Type)!=Ok(q.core.ty)
        ||client::get(Techno(q.core.id.native),Prop::Cell)!=Ok(q.core.at.cell.0)
        ||client::get(Techno(q.core.id.native),Prop::UnderConstruction)!=Ok(0)
        ||client::get(Techno(q.core.id.native),Prop::Health).ok().is_none_or(|hp|hp<=0){return false;}
    if q.kind.area(){return (q.kind!=Kind::Delivery||f.arrival_baseline.is_some())&&area::admit(me,grant,q,f,t,blocked);}
    let Some((n,kind))=allowed(q.ty)else{return false;};
    kind==q.kind&&provider(me,grant,q.provider.native,q.provider_ty,&n)
        &&t.defense()==Some(Focus{target:q.threat,threatened:Some(q.core)})
        &&match kind{Kind::Paradrop=>t.contacts.iter().all(|c|m::distance(c.at,q.target)>8)&&apron(q.target),
            Kind::Recon=>recon_target(me,q),_=>false}
}

/// Advisory exclusion for new native commands. Existing autonomous movement,
/// pathfinder detours and hidden hazards cannot be controlled by this filter.
pub(super) fn avoids(hazards:&[ar::Hazard],u:Techno,cmd:Request)->bool{
    if hazards.is_empty(){return true;}
    let cell=|c:CellKey|mobility::post(Cell(c.0));
    let from=match client::get(u,Prop::Cell){Ok(r) if r!=NO_HANDLE=>mobility::post(Cell(r)),_=>return false};
    use skylyn::ra2::runtime::{mobility::Action as M,specialist::Action as S};
    let mut attack=false;
    let to=match cmd{
        Request::Advance{goal,..}|Request::Attack{goal,..}=>{attack=true;cell(goal.cell)}
        Request::Engage{victim,..}=>{attack=true;cell(victim.contact.cell)}
        Request::Mobility{action,..}=>match action{
            M::Fire{target}|M::Launch{target,..}=>{attack=true;target.at},
            M::Sail{target,post}=>{
                if hazards.iter().any(|h|m::distance(h.center,target.at)<=h.radius){return false;}post
            }
            M::Recover{pad}=>pad.at,
            M::Patrol{post,..}|M::Escort{post,..}|M::Ferry{post,..}=>post,
        },
        Request::CombatMove{post,victim,..}=>{
            if hazards.iter().any(|h|m::distance(h.center,cell(victim.contact.cell))<=h.radius){return false;}post
        }
        Request::FallBack{post,..}|Request::EvadeGround{post,..}|Request::ReconMove{post,..}=>post,
        Request::Scout{cell:c,..}|Request::Harvest{cell:c,..}|Request::RecoverHarvest{cell:c,..}=>cell(c),
        Request::Expansion{a}=>{if a.post.is_none(){attack=true;}a.post.unwrap_or(a.plot.goal)},
        Request::Hospital{q}=>q.location,
        Request::HospitalApproach{a}=>a.q.from,
        Request::RepairVehicle{q}=>q.location,
        Request::RegionalSupport{s}=>s.post,
        Request::Regroup{q}=>q.post,
        Request::Specialist{action,..}=>match action{
            S::Stage{post,..}=>post,S::Capture{target}|S::Repair{target}|S::Infiltrate{target}=>{attack=true;target.at},
            S::Board{anchor,..}|S::Unload{anchor,..}=>{attack=true;anchor.at},
            S::GroupBoard{q}|S::GroupUnload{q}=>{attack=true;q.site.at},
        },
        Request::Place(_,c)|Request::PlaceDefense(_,c)|Request::Deploy{at:c,..}=>{
            // Placement may cover multiple cells around the anchor.
            return hazards.iter().all(|h|m::distance(h.center,cell(c))>h.radius.saturating_add(4));
        }
        Request::Ability{q}=>return hazards.iter().all(|h|m::distance(h.center,q.target)>h.radius),
        Request::GuardGround{..}|Request::InfantryPose{..}=>return hazards.iter().all(|h|m::distance(h.center,from)>h.radius),
        Request::Queue(_)|Request::QueueDefense(_)|Request::Train(..)|Request::Collect(..)=>return true,
    };
    hazards.iter().all(|h|!(attack&&m::distance(h.center,from)<=h.radius)&&!h.conflicts(from,to))
}
