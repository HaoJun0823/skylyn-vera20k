//! Bounded host interpretation for actor-local ground battles. All enemy
//! references originate in this callback's existing seen_by/Visible/enemy
//! query; never read a remembered hidden unit. Rules facts may be cached,
//! while live health, range modifiers, target, and mission never are.
use super::*;
use skylyn::ra2::{
    l0::combat::{DirectFire, WeaponMatch},
    runtime::front::{Contact, Front, Unit, rotation::Post, tactical::{Incoming, Mission as LocalMission,
        NativeIntent, Pair, Ring, Slice, Victim}},
};
use vera20k_sdk::Layer;

const LOCAL_FLOOR: i32 = 145_000;
const MAX_PAIRS: usize = 8;
const MAX_ACTORS: usize = 4;

#[derive(Clone, Copy, Debug)]
struct RulePair {
    own: Option<Ring>,
    danger: Option<Ring>,
    single: bool,
}
thread_local! {
    static PAIRS: std::cell::RefCell<BTreeMap<(i64,i64,i64), RulePair>> = Default::default();
    static DANGER: std::cell::RefCell<BTreeMap<(i64,i64),Incoming>> = Default::default();
    static GROUND: std::cell::RefCell<BTreeMap<i64,bool>> = Default::default();
}
pub(super) fn invalidate() { PAIRS.with(|c| c.borrow_mut().clear()); DANGER.with(|c|c.borrow_mut().clear()); GROUND.with(|c|c.borrow_mut().clear()); }

// The native Engage property needs an object viewpoint; the current SDK's
// public client getter and House-valued seen_by do not supply that contract.
// Only ordinary rule modes are estimated here; do not pass a Techno as House.
fn plain_pair(attacker: i64, target: i64, rank: i64) -> Option<RulePair> {
    let key = (attacker, target, rank);
    if let Some(p) = PAIRS.with(|c|c.borrow().get(&key).copied()) { return Some(p); }
    let n = aux_production::name(attacker)?;
    use aux_production::{flag, integer};
    if !matches!(rank, 0..=2) || integer(&n,"TurretCount",0)? > 0 { return None; }
    let deploy_fire=flag(&n,"DeployFire",false)?;
    if deploy_fire&&(client::get(TypeRef(attacker),Prop::Category)!=Ok(Category::Infantry as i64)||!flag(&n,"Deployer",false)?||!matches!(integer(&n,"DeployFireWeapon",1)?,0|1)){return None;}
    for k in ["Gunner","DeployToFire","IsGattling","OpenTopped",
        "Suicide","Spawned","Naval","Underwater"] {
        if flag(&n,k,false)? { return None; }
    }
    if !rule(&n,"Spawns")?.is_empty() || !rule(&n,"DeploysInto")?.is_empty()
        || !rule(&n,"Enslaves")?.is_empty() { return None; }
    let mut primary = rule(&n,"Primary")?;
    let mut secondary = rule(&n,"Secondary")?;
    if rank == 2 {
        let elite = rule(&n,"ElitePrimary")?;
        if !elite.is_empty() { primary = elite; }
        let elite = rule(&n,"EliteSecondary")?;
        if !elite.is_empty() { secondary = elite; }
    }
    // A missing/unknown rules projection is not an unarmed enemy.
    let mut guns = 0;
    let mut matches = Vec::new();
    for (slot,name) in [primary, secondary].into_iter().enumerate() {
        if name.is_empty() { continue; }
        guns += 1;
        match aux_production::direct_match(&name,target,false)? {
            WeaponMatch::Direct(f) => matches.push((slot,f)),
            WeaponMatch::Incompatible => {},
            WeaponMatch::Unmodeled(_) => return None,
        }
    }
    let to_ring = |f:DirectFire| Ring{minimum:f.minimum_range_leptons,maximum:f.range_leptons,
        volley:f.volley_milli,rate90:f.output90_milli};
    let mut own:Option<Ring> = None;
    let mut danger:Option<Ring> = None;
    for (slot,f) in matches.into_iter().map(|(slot,f)|(slot,to_ring(f))) {
        // Alternative slots are not simultaneous. The own ring is the
        // intersection; the danger radius is the upper envelope.
        if !deploy_fire||slot==0 {own = Some(match own {
            None=>f,
            Some(p)=>Ring{minimum:p.minimum.max(f.minimum),maximum:p.maximum.min(f.maximum),
                volley:p.volley.min(f.volley),rate90:p.rate90.min(f.rate90)},
        });}
        danger = Some(match danger {
            None=>f,
            Some(p)=>Ring{minimum:p.minimum.min(f.minimum),maximum:p.maximum.max(f.maximum),
                volley:p.volley.max(f.volley),rate90:p.rate90.max(f.rate90)},
        });
    }
    let p = RulePair{own:own.filter(|r|r.minimum<r.maximum),danger,single:guns==1&&!deploy_fire};
    PAIRS.with(|c|{let mut c=c.borrow_mut();if c.len()<2048 {c.insert(key,p);}});
    Some(p)
}

fn bool_prop(u: Techno, p: Prop) -> Option<bool> {
    match client::get(u,p).ok()? {0=>Some(false),1=>Some(true),_=>None}
}
/// Cheap intent for the complete friendly roster. Only sampled actors
/// need the expensive fire predicate; omission means Unknown, not false.
pub(super) fn native_basic(u:Techno)->Option<NativeIntent>{
    let raw=client::get(u,Prop::Mission).ok()?;
    let destination=client::get(u,Prop::Destination).ok()?;
    let target=client::get(u,Prop::Target).ok()?;
    let mission=match raw{
        x if [Mission::Guard as i64,Mission::AreaGuard as i64,Mission::Sleep as i64,255].contains(&x)
            &&destination==NO_HANDLE&&client::get(u,Prop::Moving)==Ok(0)=>LocalMission::Idle,
        x if x==Mission::Attack as i64=>LocalMission::Attack,
        x if x==Mission::Move as i64=>LocalMission::Move,
        x if x==Mission::AttackMove as i64=>LocalMission::AttackMove,
        _=>LocalMission::Other,
    };
    Some(NativeIntent{mission,target,destination,weapon_ready:None,target_in_range:None,can_fire:None})
}
fn enrich(u:Techno,mut n:NativeIntent)->NativeIntent{
    n.weapon_ready=bool_prop(u,Prop::WeaponReady);
    if n.target!=0{
        n.target_in_range=bool_prop(u,Prop::TargetInRange);
        n.can_fire=bool_prop(u,Prop::CanFireAtTarget);
    }
    n
}
pub(super) fn native(u:Techno,idle:bool)->Option<NativeIntent>{
    let n=native_basic(u)?;
    if (n.mission==LocalMission::Idle)!=idle{return None;}
    Some(enrich(u,n))
}
fn land(u:Techno)->bool{
    client::get(u,Prop::Layer).is_ok_and(|v|v==Layer::Ground as i64||v==Layer::Surface as i64)
        && client::get(u,Prop::OnBridge)==Ok(0)
}
pub(super) fn interruptible(u:Techno)->bool{
    unselected(u) && client::get(u,Prop::Deployed)==Ok(0)
        && client::get(u,Prop::PassengerCount)==Ok(0)
        && client::get(u,Prop::Transport)==Ok(NO_HANDLE)
        && client::get(u,Prop::Parasite)==Ok(NO_HANDLE) && land(u)
}
fn range_mod(u:Techno)->Option<(i64,i64)>{
    let factor=client::get(u,Prop::WeaponRangeMultiplier).ok()?;
    let extra=client::get(u,Prop::WeaponRangeExtra).ok()?;
    (factor>0).then_some((factor,extra))
}
pub(super) fn adjusted(r:Ring, mods:(i64,i64), upper:bool)->Option<Ring>{
    let product=i128::from(r.maximum)*i128::from(mods.0);
    let scale=i128::from(vera20k_sdk::FIXED_ONE);
    let radius=(if upper {(product+scale-1)/scale}else{product/scale})+i128::from(mods.1);
    let maximum=i32::try_from(radius).ok()?;
    (maximum>r.minimum).then_some(Ring{maximum,..r})
}
fn visible_land(ty:i64,c:Contact)->Option<bool>{
    // Only properties the client may read on a *seen* foreign object.
    if client::get(Techno(c.target),Prop::OnBridge).ok()?!=0 {return Some(false);}
    if let Some(v)=GROUND.with(|memo|memo.borrow().get(&ty).copied()){return Some(v);}
    let v=type_ground(ty,c.building)?;
    GROUND.with(|memo|{let mut memo=memo.borrow_mut();if memo.len()<2048{memo.insert(ty,v);}});
    Some(v)
}
pub(super) fn type_ground(ty:i64,building:bool)->Option<bool>{
    let n=aux_production::name(ty)?;
    if aux_production::flag(&n,"Naval",false)?||aux_production::flag(&n,"Underwater",false)?
        ||aux_production::flag(&n,"JumpJet",false)?||aux_production::flag(&n,"BalloonHover",false)?
        ||aux_production::flag(&n,"Aircraft",false)?{return Some(false);}
    if building{return Some(true);}
    let speed=rule(&n,"SpeedType")?.to_ascii_lowercase();
    let infantry=client::get(TypeRef(ty),Prop::Category).ok()?==Category::Infantry as i64;
    Some(matches!(speed.as_str(),"foot"|"wheel"|"track") || speed.is_empty()&&infantry)
}
fn seen_danger(ty:i64, own_ty:i64)->Option<Incoming>{
    if let Some(v)=DANGER.with(|c|c.borrow().get(&(ty,own_ty)).copied()){return Some(v);}
    let result=seen_danger_rules(ty,own_ty)?;
    DANGER.with(|c|{let mut c=c.borrow_mut();if c.len()<2048{c.insert((ty,own_ty),result);}});
    Some(result)
}
fn seen_danger_rules(ty:i64,own_ty:i64)->Option<Incoming>{
    // Foreign Rank, Target, PassengerCount, live range and immunity flags
    // are owner-only. Account for the union of ordinary rookie/elite guns;
    // possible garrison, transport, deployed or special modes stay unknown.
    let n=aux_production::name(ty)?;
    if aux_production::integer(&n,"Passengers",0)?>0
        ||aux_production::integer(&n,"MaxNumberOccupants",0)?>0
        ||aux_production::flag(&n,"CanBeOccupied",false)?
        ||aux_production::flag(&n,"C4",false)?
        ||!rule(&n,"SuperWeapon")?.is_empty()||!rule(&n,"SuperWeapon2")?.is_empty(){return None;}
    let a=plain_pair(ty,own_ty,0)?.danger;
    let b=plain_pair(ty,own_ty,2)?.danger;
    Some(match (a,b){
        (None,None)=>Incoming::None,
        (Some(r),None)|(None,Some(r))=>Incoming::Direct(r),
        (Some(a),Some(b))=>Incoming::Direct(Ring{minimum:a.minimum.min(b.minimum),
            maximum:a.maximum.max(b.maximum),volley:a.volley.max(b.volley),rate90:a.rate90.max(b.rate90)}),
    })
}
fn pair(own:&Unit, rank:i64, mods:(i64,i64), answer_allowed:bool, c:Contact,ground:Option<bool>)->Option<(Pair,bool)>{
    // The front scan has already lawfully captured these current facts.
    // They are re-read at the unique writer before any native order.
    let (ty,hp)=(c.ty,c.hp);
    if ty==NO_HANDLE||hp<=0{return None;}
    let victim=Victim{contact:c,ty};
    // Directed fire is not observable through the client seen-object ACL.
    let shooting_me=false;
    if ground!=Some(true) {
        return Some((Pair{victim,hp,answer:None,incoming:Incoming::Unknown,shooting_me},false));
    }
    let model=plain_pair(own.ty,ty,rank);
    // No hidden enemy invulnerability read. Positive direct rule estimates
    // are attempts, not proof of native damage; the engine may refuse.
    let answer=if answer_allowed {model.and_then(|m|m.own).and_then(|r|adjusted(r,mods,false))}else{None};
    let incoming=seen_danger(ty,own.ty).unwrap_or(Incoming::Unknown);
    Some((Pair{victim,hp,answer,incoming,shooting_me},model.is_some_and(|m|m.single)))
}

fn cell_ok(c:Cell, pass:Prop, zone:Prop, id:i64)->bool{
    client::get(c,Prop::Revealed)==Ok(1) && client::get(c,Prop::BridgeDeck)==Ok(0)
        && client::get(c,Prop::Obstructed)==Ok(0) && client::get(c,pass)==Ok(1)
        && client::get(c,zone)==Ok(id)
}
// The SDK supplies component/passability, not a per-actor route certificate.
// Witness a short clear straight segment, including diagonal corners.
pub(super) fn route_facts(t:TypeRef, from:Cell)->Option<(Prop,Prop,i64)>{
    let (zone,pass)=super::front::ground(t)?;
    let id=client::get(from,zone).ok()?;
    (id>0 && client::get(from,Prop::BridgeDeck)==Ok(0)).then_some((zone,pass,id))
}
pub(super) fn clear_segment(facts:(Prop,Prop,i64), from:Cell, to:Cell, memo:&mut BTreeMap<i64,bool>, floor:i32)->bool{
    let (zone,pass,id)=facts;
    let dx=i32::from(to.x())-i32::from(from.x());
    let dy=i32::from(to.y())-i32::from(from.y());
    let len=dx.abs().max(dy.abs());
    if !(1..=4).contains(&len)||(dx!=0&&dy!=0&&dx.abs()!=dy.abs()){return false;}
    let mut good=|x:i32,y:i32|{
        let (Ok(x),Ok(y))=(u16::try_from(x),u16::try_from(y))else{return false;};
        let c=Cell::at(x,y);
        if let Some(v)=memo.get(&c.0){return *v;}
        if client::budget_left()<floor{return false;}
        let v=cell_ok(c,pass,zone,id);
        memo.insert(c.0,v);
        v
    };
    let (sx,sy)=(dx.signum(),dy.signum());
    for i in 1..=len{
        let x=i32::from(from.x())+sx*i;let y=i32::from(from.y())+sy*i;
        if !good(x,y) || sx!=0&&sy!=0&&(!good(x-sx,y)||!good(x,y-sy)){return false;}
    }
    true
}
pub(super) fn posts(unit:&Unit)->Vec<Post>{
    let mut out=vec![];
    let mut memo=BTreeMap::new();
    let from=Cell(unit.cell.0);
    let Some(facts)=route_facts(TypeRef(unit.ty),from)else{return out;};
    for len in [1i32,2,4]{
        for (dx,dy) in [(0,-1),(-1,0),(1,0),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)]{
            if client::budget_left()<LOCAL_FLOOR{return out;}
            let (Ok(x),Ok(y))=(u16::try_from(i32::from(from.x())+len*dx),
                u16::try_from(i32::from(from.y())+len*dy))else{continue;};
            let to=Cell::at(x,y);
            if clear_segment(facts,from,to,&mut memo,LOCAL_FLOOR){out.push(Post{cell:CellKey(to.0),xy:(x,y)});}
        }
    }
    out
}
fn slice(unit:&Unit, contacts:&[Contact], complete:bool, now:u64,goal:Option<i64>,want_recon:bool,ground_memo:&mut BTreeMap<i64,Option<bool>>)->Option<Slice>{
    let native=unit.native?;
    let u=Techno(unit.id.native);
    if !unit.interruptible || client::budget_left()<LOCAL_FLOOR{return None;}
    // Finite-ammo units need positive live ammo; keep their retreat facts
    // even when the weapon is disabled or empty.
    let capacity=aux_production::name(unit.ty).and_then(|n|aux_production::integer(&n,"Ammo",-1));
    let answer_allowed=client::get(u,Prop::DisableWeapons)==Ok(0)
        && capacity.is_some_and(|n|n<0||client::get(u,Prop::Ammo).is_ok_and(|v|v>0));
    let rank=client::get(u,Prop::Rank).ok()?;
    let mods=range_mod(u)?;
    let mut candidates=contacts.to_vec();
    candidates.sort_by_key(|c|(c.target!=native.target,Some(c.target)!=goal,
        skylyn::ra2::l0::site_risk::cell_distance(unit.xy,c.xy),c.target));
    let mut hazards_complete=complete;
    let mut pairs=Vec::new();
    let mut extra_threats=Vec::new();
    let mut single=true;
    for (index,c) in candidates.into_iter().enumerate(){
        if client::budget_left()<LOCAL_FLOOR{hazards_complete=false;break;}
        let ground=*ground_memo.entry(c.target).or_insert_with(||visible_land(c.ty,c));
        if index<MAX_PAIRS{
            match pair(unit,rank,mods,answer_allowed,c,ground){
                Some((p,s))=>{single&=s;hazards_complete&=p.incoming!=Incoming::Unknown;pairs.push(p);},
                None=>{hazards_complete=false;},
            }
        }else{
            // The attack-pair window is not the hazard window. Review
            // all remaining seen rows (scan itself capped at 48). An
            // unknown, even far away, cannot be assumed harmless.
            let incoming=if ground==Some(true){
                seen_danger(c.ty,unit.ty).unwrap_or(Incoming::Unknown)
            }else{Incoming::Unknown};
            hazards_complete&=incoming!=Incoming::Unknown;
            if let Some(h)= (Pair{victim:Victim{contact:c,ty:c.ty},hp:c.hp,answer:None,incoming,shooting_me:false}).threat(){
                // Only retain direct envelopes which could cover the
                // current actor or one of its maximum four-cell steps.
                if skylyn::ra2::l0::site_risk::cell_distance(unit.xy,c.xy)<=h.reach.saturating_add(4){
                    extra_threats.push(h);
                }
            }
        }
    }
    // Positive attack evidence survives a partial survey; movement still
    // requires a complete modeled visible hazard review.
    let posts=if hazards_complete && (!contacts.is_empty()||want_recon){posts(unit)}else{vec![]};
    Some(Slice{observed_at:now,origin:unit.cell,single_weapon:single,hazards_complete,pairs,extra_threats,posts})
}
pub(super) fn project(units:&mut[Unit], contacts:&[Contact], complete:bool, now:u64, active:&[ActorId],
    objectives:&[(ActorId,i64)],want_recon:bool,ground_review:bool){
    // Current managed/readiness actors first, then objective members,
    // then unassigned actors; a slot remains for unassigned if possible.
    // No scheduling class itself grants authority.
    let mut priority=vec![];let mut assigned=vec![];let mut others=vec![];
    for (i,u) in units.iter().enumerate().filter(|(_,u)|u.interruptible&&u.native.is_some()){
        if active.contains(&u.id){priority.push(i);}
        else if objectives.iter().any(|(id,_)|*id==u.id){assigned.push(i);}
        else{others.push(i);}
    }
    let rotate=|v:&mut Vec<usize>|{
        v.sort_by_key(|&i|units[i].id);
        let n=v.len();if n>0{v.rotate_left((now/30) as usize%n);}
    };
    rotate(&mut priority);rotate(&mut assigned);rotate(&mut others);
    let mut indices:Vec<_>=priority.iter().copied().take(2).collect();
    if let Some(i)=assigned.first(){indices.push(*i);}
    if let Some(i)=others.first(){indices.push(*i);}
    for i in priority.into_iter().chain(assigned).chain(others){
        if indices.len()>=MAX_ACTORS{break;}
        if !indices.contains(&i){indices.push(i);}
    }
    let mut ground_memo=BTreeMap::new();
    for i in indices.into_iter().take(if ground_review{2}else{MAX_ACTORS}){
        if client::budget_left()<LOCAL_FLOOR{break;}
        let Some(basic)=units[i].native else{continue;};
        let n=enrich(Techno(units[i].id.native),basic);
        units[i].native=Some(n);
        units[i].target=(n.target_in_range==Some(true)&&contacts.iter().any(|c|c.target==n.target)).then_some(n.target);
        units[i].firing=n.can_fire==Some(true)&&units[i].target.is_some();
        if ground_review{continue;} // dedicated M14 pose/escape/Guard survey budget
        let goal=objectives.iter().find(|(id,_)|*id==units[i].id).map(|(_,g)|*g);
        let sample=slice(&units[i],contacts,complete,now,goal,want_recon,&mut ground_memo);
        units[i].tactical=sample;
    }
}

/// Recheck the exact current actor and visible victim; L2/Gateway already
/// checked ownership of the actor's lease, this is native preflight only.
pub(super) fn admit(u:Techno,t:TypeRef,at:CellKey,victim:Victim,
    movement:Option<(Post,skylyn::ra2::runtime::front::tactical::Maneuver)>,
    frame:Option<&Front>)->bool{
    use skylyn::ra2::runtime::front::tactical::Maneuver;
    let Some(frame)=frame else{return false;};
    let Some(unit)=frame.units.iter().find(|a|a.id.native==u.0&&a.ty==t.0&&a.cell==at)else{return false;};
    let Some(s)=unit.tactical.as_ref()else{return false;};
    let Some(n)=unit.native else{return false;};
    let Ok(now)=u64::try_from(client::frame())else{return false;};
    if !s.current(now,at) || !frame.contacts.contains(&victim.contact)
        || client::get(u,Prop::Cell)!=Ok(at.0) || !interruptible(u)
        || native(u,super::idle(u))!=Some(n){return false;}
    let target=Techno(victim.contact.target);
    if client::get(target,Prop::Type)!=Ok(victim.ty)
        || client::get(target,Prop::Cell)!=Ok(victim.contact.cell.0)
        || client::get(target,Prop::OnMap)!=Ok(1)
        || !client::get(target,Prop::Health).is_ok_and(|hp|hp>0){return false;}
    let Some(&p)=s.pair(victim)else{return false;};
    match movement{
        None=>p.ready(unit.xy,n) && matches!(n.mission,LocalMission::Idle|LocalMission::Move|LocalMission::AttackMove)
            && client::get(u,Prop::DisableWeapons)==Ok(0),
        Some((post,style))=>{
            let eligible=|q:Post|q==post&&!frame.units.iter().any(|other|other.id!=unit.id&&other.cell==q.cell);
            let walking=matches!(n.mission,LocalMission::Idle|LocalMission::Move|LocalMission::AttackMove);
            let expected=match style{
                Maneuver::Close=>if walking{s.approach_where(unit,p,eligible)}else{None},
                Maneuver::Kite=>s.kite_where(unit,p,eligible),
                Maneuver::Retreat=>s.retreat_where(unit,&frame.bases,eligible).filter(|(q,_)|q.victim==victim).map(|(_,post)|post),
                Maneuver::Muster{anchor}=>if walking{s.muster_where(unit,p,anchor,eligible)}else{None},
                Maneuver::Support{screen,at}=>if walking{
                    frame.units.iter().find(|a|a.id==screen&&a.cell==at&&a.id!=unit.id)
                        .filter(|a|{
                            let other=Techno(a.id.native);
                            client::get(u,Prop::Owner).is_ok_and(|owner|client::get(other,Prop::Owner)==Ok(owner))
                                && client::get(other,Prop::OnMap)==Ok(1)
                                && client::get(other,Prop::HealthPercent).is_ok_and(|hp|hp>60)
                                && client::get(other,Prop::Type)==Ok(a.ty)
                                && client::get(other,Prop::Cell)==Ok(at.0)
                                && native(other,super::idle(other))==a.native
                        }).and_then(|a|s.support_where(unit,p,a,now,eligible))
                }else{None},
            };
            expected==Some(post)&&s.posts.contains(&post)
                && route_facts(t,Cell(at.0)).is_some_and(|facts| clear_segment(facts,Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000))
        }
    }
}


/// Recon submits only the witnessed short post, never the remembered goal
/// or any hidden entity. Same actor/intent/cell and current segment recheck.
pub(super) fn admit_recon(u:Techno,t:TypeRef,at:CellKey,goal:Post,post:Post,frame:Option<&Front>)->bool{
    let Some(frame)=frame else{return false;};
    let Some(unit)=frame.units.iter().find(|a|a.id.native==u.0&&a.ty==t.0&&a.cell==at)else{return false;};
    let (Some(s),Some(n),Ok(now))=(unit.tactical.as_ref(),unit.native,u64::try_from(client::frame()))else{return false;};
    if !s.current(now,at)||!matches!(n.mission,LocalMission::Idle|LocalMission::Move)
        ||n.target!=0||client::get(u,Prop::Cell)!=Ok(at.0)||!interruptible(u)
        ||native(u,super::idle(u))!=Some(n)||Cell::at(goal.xy.0,goal.xy.1).0!=goal.cell.0
        ||frame.scout_seen.contains(&goal.cell){return false;}
    let eligible=|q:Post|q==post&&!frame.units.iter().any(|other|other.id!=unit.id&&other.cell==q.cell);
    s.safe_step_where(unit,goal.xy,eligible)==Some(post)
        && route_facts(t,Cell(at.0)).is_some_and(|facts|clear_segment(facts,Cell(at.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+10_000))
}
