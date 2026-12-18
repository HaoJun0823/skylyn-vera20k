//! M16 native evidence for ordinary garrisons and small amphibious convoys.
use super::*;
use skylyn::ra2::runtime::specialist::group::{self as g,Mode,Site,Quote,Plan,Manifest};

pub(super) fn garrison_rule(ty:i64)->bool{
    name(ty).is_some_and(|n|client::get(TypeRef(ty),Prop::Category)==Ok(Category::Building as i64)
        &&flag(&n,"CanBeOccupied",false)==Some(true)&&integer(&n,"MaxNumberOccupants",0).is_some_and(|v|(1..=8).contains(&v))
        &&integer(&n,"Passengers",0)==Some(0)&&flag(&n,"GapGenerator",false)==Some(false)
        &&flag(&n,"BridgeRepairHut",false)==Some(false)&&flag(&n,"TankBunker",false)==Some(false)
        &&flag(&n,"Hospital",false)==Some(false)&&flag(&n,"UnitRepair",false)==Some(false)
        &&rule(&n,"Factory").is_some_and(|s|s.is_empty())
        &&flag(&n,"Bunker.Raidable",false)==Some(false)&&integer(&n,"Tunnel",-1)==Some(-1)
        &&rule(&n,"CanBeOccupiedBy").is_some_and(|s|s.is_empty())
        &&rule(&n,"IsTrench").is_some_and(|s|s.is_empty())
        &&rule(&n,"UndeploysInto").is_some_and(|s|s.is_empty()))
}
pub(super) fn occupier(a:s::Actor)->bool{
    a.kind==s::Kind::Infantry&&name(a.who.ty).is_some_and(|n|
        flag(&n,"Occupier",false)==Some(true)&&flag(&n,"Assaulter",false)==Some(false))
}
fn eligible(a:s::Actor)->bool{
    matches!(a.kind,s::Kind::Infantry|s::Kind::Engineer|s::Kind::Spy)&&a.hp>=80&&ready(a)
}
fn site(me:House,grant:Delegation,raw:i64,ty:i64,own:Option<ActorId>,mode:Mode,recheck:Option<Manifest>)->Option<Site>{
    let u=Techno(raw);
    if client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::Type)!=Ok(ty)||!unselected(u){return None;}
    let owner=client::get(u,Prop::Owner).ok()?;
    if owner==0||(own.is_some()!=(owner==me.0)){return None;}
    let at=client::get(u,Prop::Cell).ok()?;if at==0{return None;}
    let at=mobility::post(Cell(at));
    let hp=u16::try_from(client::get(u,Prop::HealthPercent).ok()?).ok()?;
    if !(1..=100).contains(&hp){return None;}
    if mode==Mode::Garrison{
        if !garrison_rule(ty)||client::get(u,Prop::UnderConstruction)!=Ok(0)
            ||own.is_none()&&client::get(House(owner),Prop::IsCivilian)!=Ok(1){return None;}
    }else{
        if own.is_none()||mobility::mode(ty)!=Some(m::Kind::Ferry){return None;}
        let nm=name(ty)?;
        if integer(&nm,"SizeLimit",0)?<1||integer(&nm,"Passengers",0)?<1{return None;}
        let n=mobility::read_native(u,ty,m::Kind::Ferry,at)?;
        if !n.landed||n.zone<=0{return None;}
    }
    let (cargo,space)=if let Some(id)=own{
        if id.native!=raw||!grant.allows_entity(Domain::Forces,grouped(u))
            ||client::get(u,Prop::Mission)==Ok(Mission::Selling as i64){return None;}
        let count=client::get(u,Prop::PassengerCount).ok()?;
        let space=client::get(u,Prop::TransportSpaceLeft).ok()?;
        if !(0..=g::MAX as i64).contains(&count)||space<0{return None;}
        let manifest=if count==0{Manifest::default()}else if let Some(m)=recheck{
            if !mobility::cargo_matches(me,grant,u,count,&m.rows()){return None;}
            m
        }else{Manifest::new(mobility::exact_cargo(me,grant,u,count)?)?};
        if recheck.is_some_and(|m|m!=manifest){return None;}
        (Some(manifest),space)
    }else{(None,-1)};
    Some(Site{mode,raw,ty,owner,at,own,hp,cargo,space})
}
fn visible_neutral(me:House,near:Option<Site>)->Vec<i64>{
    let mut find=Find::objects().seen_by(me).where_prop(Prop::Category,Op::Eq,Category::Building as i64)
        .where_prop(Prop::Relation,Op::Eq,Relation::Neutral as i64).where_prop(Prop::Visible,Op::Eq,1)
        .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::HealthPercent,Op::Gt,0);
    if let Some(s)=near{find=find.near(Cell(s.at.cell.0),256);}
    pages::<16>(find,1).handles
}
fn same(a:Site,b:Site)->bool{a.raw==b.raw&&a.ty==b.ty&&a.mode==b.mode&&(a.mode==Mode::Ferry||a.at==b.at)}
fn target_for(site:Site)->s::Target{
    // Used only for the geometric perimeter, never as a capture or repair quote.
    s::Target{raw:site.raw,ty:site.ty,owner:site.owner,at:site.at,hp:1,strength:1,kind:s::TargetKind::Capture,own:site.own}
}
fn perimeter_ready(a:s::Actor,site:Site)->bool{
    let t=target_for(site);
    perimeter(t).contains(&a.at)&&facts(a).is_some_and(|f|open(a.at,f))
}
fn neutral_site(me:House,grant:Delegation,raw:i64)->Option<Site>{
    let ty=client::get(Techno(raw),Prop::Type).ok()?;
    site(me,grant,raw,ty,None,Mode::Garrison,None)
}
fn capacity(site:Site)->u8{
    if site.own.is_some(){return u8::try_from(site.space.min(g::MAX as i64)).unwrap_or(0);}
    name(site.ty).and_then(|n|integer(&n,"MaxNumberOccupants",0))
        .and_then(|n|u8::try_from(n.min(g::MAX as i32)).ok()).unwrap_or(0)
}
fn current_idle(site:Site)->bool{
    let u=Techno(site.raw);
    idle(u)&&client::get(u,Prop::Target)==Ok(NO_HANDLE)
}
fn add_site(f:&mut s::Frame,auth:&mut Authority,s:Site){
    if let Some(id)=s.own{auth.allowed.insert((id,Domain::Forces));}
    if !f.groups.sites.iter().any(|v|same(*v,s)){f.groups.sites.push(s);}
}
fn safe_ferry(a:s::Actor,site:Site,p:m::Pad,h:&m::Frame)->bool{
    adjacent(a.at,site.at)&&hazards(h,a.who.ty).is_some_and(|h|
        mobility::risk_clear(a.at,site.at,&h)&&mobility::risk_clear(p.at,p.at,&h))
}
fn safe_garrison(a:s::Actor,site:Site,h:&m::Frame)->bool{
    occupier(a)&&perimeter_ready(a,site)
        &&hazards(h,a.who.ty).is_some_and(|h|mobility::risk_clear(a.at,site.at,&h))
}
fn stage(me:House,site:Site,actors:&[s::Actor],contacts:&m::Frame,f:&mut s::Frame){
    let Some(t)=target(me,site.raw,site.ty,s::TargetKind::Garrison,site.own)else{return;};
    let a=actors.iter().filter(|a|occupier(**a)&&m::distance(a.at,site.at)<=12)
        .min_by_key(|a|(m::distance(a.at,site.at),a.who.id));
    if let Some(a)=a{
        if let Some(h)=hazards(contacts,a.who.ty){
            if let Some(c)=target_choice(*a,t,&h){
                if !f.targets.contains(&t){f.targets.push(t);}
                f.choices.push(c);
            }
        }
    }
}
fn unload_clear(site:Site,q:Quote,contacts:&m::Frame)->bool{
    let Some(cargo)=site.cargo else{return false;};
    if cargo.len()==0||!current_idle(site){return false;}
    let points=if site.mode==Mode::Ferry{
        if q.anchor.is_none_or(|a|a.at!=site.at)||!landing(site.at){return false;}
        [(-1,0),(1,0),(0,-1),(0,1)].into_iter().filter_map(|(x,y)|offset(site.at,x,y)).collect::<Vec<_>>()
    }else{
        if !(25..=60).contains(&site.hp){return false;}
        perimeter(target_for(site)).into_iter().filter(|p|foot(*p).is_some()
            &&client::get(Cell(p.cell.0),Prop::Obstructed)==Ok(0)).collect()
    };
    // Every recorded type must have enough positively clear exterior cells.
    cargo.rows().into_iter().all(|(_,ty)|hazards(contacts,ty).is_some_and(|h|
        mobility::risk_clear(site.at,site.at,&h)
        &&points.iter().filter(|p|mobility::risk_clear(site.at,**p,&h)).count()>=cargo.len()))
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own:&[(ActorId,i64)],auth:&mut Authority,
    contacts:&m::Frame,plans:&[Plan],interests:&[Site],blocked:&[i64],single:Option<s::Trip>,f:&mut s::Frame){
    // Reconciliation is independent of a full foreign scan: all current own
    // rows are proven by the already completed census. Foreign rechecks
    // originate only in a new sight-filtered neutral query.
    for &old in interests.iter().take(4){
        if client::budget_left()<FLOOR{break;}
        if let Some(&(id,ty))=own.iter().find(|(id,ty)|id.native==old.raw&&*ty==old.ty){
            if let Some(s)=site(me,grant,id.native,ty,Some(id),old.mode,None){add_site(f,auth,s);}
        }else if old.mode==Mode::Garrison&&visible_neutral(me,Some(old)).contains(&old.raw){
            if let Some(s)=neutral_site(me,grant,old.raw){add_site(f,auth,s);}
        }
    }
    if !f.complete||client::budget_left()<FLOOR{return;}
    let actors:Vec<_>=f.actors.iter().copied().filter(|a|eligible(*a)&&!blocked.contains(&a.who.id.native)).collect();
    if !plans.iter().any(|t|t.site.mode==Mode::Garrison)&&!interests.iter().any(|s|s.mode==Mode::Garrison)
        &&actors.iter().any(|a|occupier(*a)){
        for raw in visible_neutral(me,None).into_iter().take(8){
            if client::budget_left()<FLOOR{break;}
            if let Some(s)=neutral_site(me,grant,raw){add_site(f,auth,s);}
        }
        for &(id,ty) in own.iter().take(36){
            if client::budget_left()<FLOOR{break;}
            if blocked.contains(&id.native)||!garrison_rule(ty){continue;}
            if let Some(s)=site(me,grant,id.native,ty,Some(id),Mode::Garrison,None)
                &&s.cargo==Some(Manifest::default()){add_site(f,auth,s);}
        }
    }
    if !plans.iter().any(|t|t.site.mode==Mode::Ferry)&&!interests.iter().any(|s|s.mode==Mode::Ferry)
        &&actors.len()>=2{
        let carriers=f.carriers.clone();
        for c in carriers.iter().filter(|c|c.idle&&c.count==0&&c.hp>=80&&c.space>=2&&c.landing
            &&!blocked.contains(&c.who.id.native)&&single.is_none_or(|t|t.carrier!=c.who)){
            if client::budget_left()<FLOOR{break;}
            if let Some(s)=site(me,grant,c.who.id.native,c.who.ty,Some(c.who.id),Mode::Ferry,None){
                add_site(f,auth,s);
            }
        }
    }
    for s in f.groups.sites.clone(){
        if client::budget_left()<FLOOR{break;}
        let plan=plans.iter().find(|t|same(t.site,s)).copied();
        if let Some(t)=plan{
            // Only exact tracked cargo, with no foreign or user-loaded
            // passengers. An unload is never offered for arbitrary preloads.
            if s.cargo!=Some(t.manifest())||s.own!=t.site.own{continue;}
            if s.mode==Mode::Ferry&&t.travel&&let Some(old)=t.anchor
                &&!own.iter().any(|(id,ty)|id.native==old.id.native&&*ty==old.ty){
                // A destroyed/captured yard does not authorize dropping the
                // manifest constraint. Quote another positively reachable
                // own yard and hold until Runtime installs that destination.
                if s.hp>=60&&current_idle(s)&&let Some(h)=hazards(contacts,s.ty){
                    for to in mobility::anchors(assets,s.at,s.ty,true).into_iter().take(4){
                        if client::budget_left()<FLOOR{break;}
                        if to.id.native==old.id.native||!landing(to.at)
                            ||!mobility::risk_clear(s.at,to.at,&h)
                            ||s.at!=to.at&&mobility::best_step(s.ty,s.at,to.at,None,&h).is_none()
                            ||!t.manifest().rows().iter().all(|&(_,ty)|hazards(contacts,ty).is_some_and(|h|
                                mobility::risk_clear(to.at,to.at,&h)
                                    &&[(-1,0),(1,0),(0,-1),(0,1)].into_iter()
                                        .filter_map(|(dx,dy)|offset(to.at,dx,dy))
                                        .filter(|p|mobility::risk_clear(to.at,*p,&h)).count()>=t.manifest().len())){
                            continue;
                        }
                        f.groups.diversions.push(g::Diversion{site:s,from:old,to,manifest:t.manifest()});break;
                    }
                }
                continue;
            }
            let q=Quote{site:s,anchor:t.anchor,want:t.want};
            if let Some(id)=s.own{
                if (s.mode==Mode::Garrison||t.travel)&&unload_clear(s,q,contacts)
                    &&q.anchor.is_none_or(|a|assets.iter().any(|x|x.id==a.id&&x.ty==a.ty&&x.ready)){
                    f.choices.push(s::Choice{who:s::Identity{id,ty:s.ty},at:s.at,action:s::Action::GroupUnload{q},utility:3000});
                }
            }
            if t.travel||t.manifest().len()>=usize::from(t.want)||s.space<1||s.hp<80||!current_idle(s){continue;}
            if let Some(a)=actors.iter().find(|a|match s.mode{
                Mode::Garrison=>safe_garrison(**a,s,contacts),
                Mode::Ferry=>t.anchor.is_some_and(|p|safe_ferry(**a,s,p,contacts)),
            }){
                f.choices.push(s::Choice{who:a.who,at:a.at,action:s::Action::GroupBoard{q},utility:2200});
            }else if s.mode==Mode::Garrison{stage(me,s,&actors,contacts,f);}
        }else if !interests.iter().any(|x|x.mode==s.mode)&&s.hp>=80&&capacity(s)>0
            &&s.own.is_none_or(|_|current_idle(s)){
            if s.mode==Mode::Garrison{
                let candidates:Vec<_>=actors.iter().filter(|a|safe_garrison(**a,s,contacts)).collect();
                if let Some(a)=candidates.first(){
                    let want=capacity(s).min(2); // allow sequential reinforcements, at most two exterior witnesses
                    let q=Quote{site:s,anchor:None,want};
                    f.choices.push(s::Choice{who:a.who,at:a.at,action:s::Action::GroupBoard{q},utility:1600});
                }else{stage(me,s,&actors,contacts,f);}
            }else if capacity(s)>=2{
                let Some(h)=hazards(contacts,s.ty)else{continue;};
                for p in mobility::anchors(assets,s.at,s.ty,false).into_iter().take(4){
                    if !(8..=32).contains(&m::distance(s.at,p.at))||!landing(p.at)
                        ||!mobility::risk_clear(s.at,p.at,&h)||mobility::best_step(s.ty,s.at,p.at,None,&h).is_none(){continue;}
                    let candidates:Vec<_>=actors.iter().filter(|a|safe_ferry(**a,s,p,contacts)).collect();
                    if candidates.len()<2{continue;}
                    // Specialists receive an actual transport leg, but no
                    // assumed objective completion when they disembark.
                    let a=candidates.iter().min_by_key(|a|(a.kind==s::Kind::Infantry,a.who.id)).unwrap();
                    let want=capacity(s).min(candidates.len() as u8);
                    let q=Quote{site:s,anchor:Some(p),want};
                    f.choices.push(s::Choice{who:a.who,at:a.at,action:s::Action::GroupBoard{q},utility:1900});break;
                }
            }
        }
    }
}
pub(super) fn admit(me:House,grant:Delegation,ledger:&IdentityLedger,who:s::Identity,at:CellKey,
    q:Quote,enter:bool,f:&s::Frame)->bool{
    if !f.groups.sites.contains(&q.site)||!q.site.cargo.is_none_or(|m|m.valid()){return false;}
    let s=q.site;
    if let Some(id)=s.own{
        if !ledger.own(s.raw).is_some_and(|o|o.id==id&&o.ty==s.ty){return false;}
    }else if client::get(House(s.owner),Prop::IsCivilian)!=Ok(1){return false;}
    // Current original quote was obtained only via a current visibility
    // filter. Never query an old hidden building to create a new quote.
    if site(me,grant,s.raw,s.ty,s.own,s.mode,s.cargo)!=Some(s){return false;}
    if s.own.is_some()&&!current_idle(s){return false;}
    if let Some(a)=q.anchor{
        if !mobility::current_pad(me,a,false,ledger)||!landing(a.at){return false;}
    }
    if enter{
        let Some(a)=f.actors.iter().find(|a|a.who==who&&a.at.cell==at)else{return false;};
        if !eligible(*a)||read_actor(me,who)!=Some(*a)||s.hp<80||capacity(s)==0{return false;}
        match s.mode{
            Mode::Garrison=>q.anchor.is_none()&&occupier(*a)&&perimeter_ready(*a,s),
            Mode::Ferry=>q.anchor.is_some_and(|p|adjacent(a.at,s.at)
                &&mobility::route(s.ty,Cell(s.at.cell.0)).is_some_and(|(z,pass,id)|
                    client::get(Cell(p.at.cell.0),z)==Ok(id)&&client::get(Cell(p.at.cell.0),pass)==Ok(1)
                    &&client::get(Cell(p.at.cell.0),Prop::Obstructed)==Ok(0))),
        }
    }else{
        s.own==Some(who.id)&&s.ty==who.ty&&s.at.cell==at&&s.cargo.is_some_and(|m|m.len()>0)
            &&match s.mode{Mode::Ferry=>q.anchor.is_some_and(|a|a.at==s.at)&&landing(s.at),
                Mode::Garrison=>(25..=60).contains(&s.hp)&&q.anchor.is_none()
                    &&perimeter(target_for(s)).iter().filter(|p|foot(**p).is_some()
                        &&client::get(Cell(p.cell.0),Prop::Obstructed)==Ok(0)).count()>=s.cargo.map_or(0,|m|m.len())}
    }
}
