//! M09 spare and objective-bound maker purchase: measured remote ore, regular 3x3/4x4
//! foundation, positive cleared footprint and <=4-cell movement witnesses.
use super::*;
use skylyn::ra2::{l0::plan_policy::BuildPlanItem as Item,runtime::{expansion::{Action,Plot,Quote,Recruit,Site},theater::Frame,mobility as m,front::rotation::Post}};
const FLOOR:i32=350_000;
fn offset(p:Post,x:i32,y:i32)->Option<Post>{Some(mobility::post(Cell::at(u16::try_from(i32::from(p.xy.0)+x).ok()?,u16::try_from(i32::from(p.xy.1)+y).ok()?)))}
// Foundation belongs to the native object's art. Rules.Get is rules-INI
// only; an absent Foundation is not 1x1 or a hard-coded stock size. Measure
// an actual same-type owned yard's isolated rectangular obstruction witness.
// Reject blocking overlays, other building origins in the rectangle and
// any non-clear perimeter. Native CanDeploy remains the final authority.
fn size(me:House,into:i64,f:&Frame,verify_origins:bool)->Option<(u16,u16)>{
    let n=aux_production::name(into)?;
    if classify(TypeRef(into))!=Some(Role::Yard){return None;}
    let explicit=rule(&n,"Foundation")?.to_ascii_lowercase();
    let expected=if explicit.is_empty(){None}else{
        let (w,h)=explicit.split_once('x')?;
        Some((w.parse::<u16>().ok()?,h.parse::<u16>().ok()?))
    };
    for y in f.cores.iter().filter(|c|c.role==Role::Yard&&c.ty==into).take(3){
        let u=Techno(y.id.native);
        if client::budget_left()<MIN_BUDGET+80_000||client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(into)
            ||client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::UnderConstruction)!=Ok(0)
            ||client::get(u,Prop::Cell)!=Ok(y.at.cell.0){continue;}
        let mut grid=BTreeMap::new();
        for dx in -1..=4{for dy in -1..=4{
            let c=Cell(offset(y.at,dx,dy)?.cell.0);
            if client::get(c,Prop::Revealed)!=Ok(1)||client::get(c,Prop::BridgeDeck)!=Ok(0){return None;}
            let ob=client::get(c,Prop::Obstructed).ok()?;
            let overlay=client::get(c,Prop::Overlay).ok()?;
            grid.insert((dx,dy),(ob,overlay));
        }}
        for w in 3..=4{for h in 3..=4{
            if expected.is_some_and(|v|v!=(w as u16,h as u16)){continue;}
            if !(-1..=w).all(|dx|(-1..=h).all(|dy|{
                let (ob,overlay)=grid[&(dx,dy)];
                if dx>=0&&dx<w&&dy>=0&&dy<h{ob==1&&overlay==0}else{ob==0}
            })){continue;}
            // Projection proves a complete local building-origin scan.
            // In the same callback the Port re-reads the exact rectangle
            // and live yard, not the broad query again: native order()
            // queues commands, it does not advance the simulation frame.
            // Only exact same-tick projected quotes reach the false branch.
            if !verify_origins{return Some((w as u16,h as u16));}
            if client::budget_left()<FIND_RESERVE{return None;}
            let rows=pages::<32>(Find::objects().near(Cell(y.at.cell.0),6*256).seen_by(me)
                .where_prop(Prop::Category,Op::Eq,Category::Building as i64).where_prop(Prop::OnMap,Op::Eq,1),2).complete().ok()?;
            if !rows.contains(&y.id.native){continue;}
            let mut isolated=true;
            for raw in rows.into_iter().filter(|r|*r!=y.id.native){
                let c=Cell(client::get(Techno(raw),Prop::Cell).ok()?);
                let dx=i32::from(c.x())-i32::from(y.at.xy.0);let dy=i32::from(c.y())-i32::from(y.at.xy.1);
                if (-1..=w).contains(&dx)&&(-1..=h).contains(&dy){isolated=false;break;}
            }
            if isolated{return Some((w as u16,h as u16));}
        }}
    }
    None
}
fn maker(me:House,grant:Delegation,a:Asset,into:i64)->bool{
    let u=Techno(a.id.native);
    a.role==Role::Maker(into)&&a.ready&&classify(TypeRef(a.ty))==Some(a.role)
        &&client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(a.ty)&&client::get(u,Prop::OnMap)==Ok(1)
        &&client::get(u,Prop::Cell)==Ok(a.cell.0)&&idle(u)&&unselected(u)&&grant.allows_entity(Domain::Forces,grouped(u))
        &&client::get(u,Prop::HealthPercent).is_ok_and(|h|h>=80)&&client::get(u,Prop::Target)==Ok(NO_HANDLE)
        &&client::get(u,Prop::Transport)==Ok(NO_HANDLE)&&client::get(u,Prop::PassengerCount)==Ok(0)
        &&client::get(u,Prop::OnBridge)==Ok(0)&&client::get(u,Prop::Parasite)==Ok(NO_HANDLE)
}
fn clear(p:Plot,from:Post,facts:(Prop,Prop,i64))->bool{clear_site(Site{goal:p.goal,origin:p.origin,size:p.size},Some(from),facts)}
fn clear_site(p:Site,from:Option<Post>,facts:(Prop,Prop,i64))->bool{
    if !(3..=4).contains(&p.size.0)||!(3..=4).contains(&p.size.1)||offset(p.goal,-1,-1)!=Some(p.origin){return false;}
    for x in 0..p.size.0{for y in 0..p.size.1{
        let Some(q)=offset(p.origin,i32::from(x),i32::from(y))else{return false;};
        let c=Cell(q.cell.0);
        if client::get(c,Prop::Revealed)!=Ok(1)||client::get(c,Prop::BridgeDeck)!=Ok(0)
            ||client::get(c,facts.0)!=Ok(facts.2)||client::get(c,facts.1)!=Ok(1)||client::get(c,Prop::Ore)!=Ok(0)
            ||Some(q)!=from&&client::get(c,Prop::Obstructed)!=Ok(0){return false;}
    }}
    true
}
// Obstructed omits units/terrain objects in the native cell ABI. Also
// reject every other current visible object in the proposed footprint.
// Native building placement remains final authority for terrain/occupation.
fn empty_footprint(me:House,p:Plot,floor:i32)->bool{empty_site(me,Site{goal:p.goal,origin:p.origin,size:p.size},Some(p.actor.native),floor)}
fn empty_site(me:House,p:Site,ignore:Option<i64>,floor:i32)->bool{
    if client::budget_left()<floor.saturating_add(60_000).max(FIND_RESERVE){return false;}
    let rows=pages::<32>(Find::objects().near(Cell(p.goal.cell.0),5*256).seen_by(me)
        .where_prop(Prop::OnMap,Op::Eq,1),2);
    let Ok(rows)=rows.complete()else{return false;};
    for raw in rows{
        if Some(raw)==ignore{continue;}
        if client::budget_left()<floor{return false;}
        let Ok(raw_cell)=client::get(Techno(raw),Prop::Cell)else{return false;};
        let c=Cell(raw_cell);
        if c.x()>=p.origin.xy.0&&c.y()>=p.origin.xy.1
            &&c.x()-p.origin.xy.0<p.size.0&&c.y()-p.origin.xy.1<p.size.1{return false;}
    }
    true
}
fn ore(me:House,p:Plot,facts:(Prop,Prop,i64),floor:i32)->Option<Vec<Post>>{ore_site(me,Site{goal:p.goal,origin:p.origin,size:p.size},facts,floor)}
fn ore_site(me:House,p:Site,facts:(Prop,Prop,i64),floor:i32)->Option<Vec<Post>>{
    if !native_mineral_view_available() { return None; }
    if client::budget_left()<floor+45_000{return None;}
    let rows=pages::<128>(Find::cells().near(Cell(p.goal.cell.0),9*256).seen_by(me).where_prop(Prop::Ore,Op::Gt,0),2).complete().ok()?;
    let mut out=vec![];
    for raw in rows{
        if client::budget_left()<floor{return None;}
        let c=Cell(raw);
        if client::get(c,Prop::Ore).ok()?>0&&client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::Obstructed)==Ok(0)
            &&client::get(c,Prop::BridgeDeck)==Ok(0)&&client::get(c,facts.0)==Ok(facts.2)&&client::get(c,facts.1)==Ok(1){
            out.push(mobility::post(c));
        }
    }
    out.sort_by_key(|p|p.cell.0);out.dedup();(out.len()>=16).then_some(out)
}
fn remote(assets:&[Asset],p:Post)->bool{
    assets.iter().filter(|a|a.ready).all(|a|match a.role{
        Role::Yard=>m::distance(mobility::post(Cell(a.cell.0)),p)>24,
        Role::Building(Item::Refinery)=>m::distance(mobility::post(Cell(a.cell.0)),p)>16,_=>true})
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],f:&Frame,old:Option<Plot>,now:u64)->Option<Quote>{
    if !native_mineral_view_available() { return None; }
    if !f.contacts_complete||f.defense().is_some()||!assets.iter().any(|a|a.ready&&a.role==Role::Yard){return None;}
    for &a in assets.iter().filter(|a|matches!(a.role,Role::Maker(_))&&old.is_none_or(|p|p.actor==a.id)).take(2){
        let Role::Maker(into)=a.role else{continue;};
        if client::budget_left()<FLOOR+65_000||!maker(me,grant,a,into){continue;}
        let from=mobility::post(Cell(a.cell.0));let facts=theater::route(a.ty,from)?;
        let size=size(me,into,f,true)?;let h=theater::hazard_rows(f,a.ty,FLOOR)?;
        let mut goals=vec![];
        if let Some(p)=old{if p.ty!=a.ty||p.into!=into||p.size!=size{return None;}goals.push(p.goal);}
        else{
            if remote(assets,from){goals.push(from);}
            let dirs=[(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(-1,1),(1,-1),(1,1)];
            let i=(now/120) as usize%8;
            for j in 0..2{let (dx,dy)=dirs[(i+j)%8];if let Some(p)=offset(from,dx*32,dy*32){goals.push(p);}}
        }
        for goal in goals{
            if !remote(assets,goal)||f.contacts.iter().any(|c|m::distance(c.at,goal)<=16){continue;}
            let Some(origin)=offset(goal,-1,-1)else{continue;};
            let p=Plot{actor:a.id,ty:a.ty,into,goal,origin,size};
            if !clear(p,from,facts)||!empty_footprint(me,p,FLOOR){continue;}
            let Some(mut ore)=ore(me,p,facts,FLOOR)else{continue;};
            ore.retain(|&cell|m::distance(cell,goal)<=9&&remote(assets,cell));if ore.len()<16{continue;}
            let post=if from==goal{None}else{
                let mut steps=vec![];
                for (dx,dy) in [(-1,-1),(-1,0),(-1,1),(0,-1),(0,1),(1,-1),(1,0),(1,1)]{for n in [4,2,1]{
                    if let Some(q)=offset(from,dx*n,dy*n){if m::distance(q,goal)<m::distance(from,goal){steps.push(q);}}
                }}
                steps.sort_by_key(|&q|(m::distance(q,goal),q.cell.0));
                let Some(post)=steps.into_iter().find(|&q|client::budget_left()>=FLOOR&&mobility::risk_clear(from,q,&h)
                    &&engagement::clear_segment(facts,Cell(from.cell.0),Cell(q.cell.0),&mut BTreeMap::new(),FLOOR))else{continue;};
                Some(post)
            };
            return Some(Quote{at:now,action:Action{plot:p,from,post},ore});
        }
    }
    None
}
pub(super) fn admit(me:House,grant:Delegation,a:Action,q:Option<&Quote>,f:Option<&Frame>)->bool{
    if !native_mineral_view_available() { return false; }
    let Some(q)=q.filter(|q|q.action==a&&u64::try_from(client::frame()).ok()==Some(q.at))else{return false;};
    let Some(f)=f.filter(|f|f.at==q.at&&f.contacts_complete&&f.defense().is_none())else{return false;};
    let p=a.plot;let asset=Asset{id:p.actor,ty:p.ty,role:Role::Maker(p.into),cell:a.from.cell,ready:true,radar:false};
    if !maker(me,grant,asset,p.into)||f.contacts.iter().any(|c|m::distance(c.at,p.goal)<=16)
        ||!f.cores.iter().any(|c|c.role==Role::Yard)
        ||f.cores.iter().any(|c|match c.role{Role::Yard=>m::distance(c.at,p.goal)<=24,
            Role::Building(Item::Refinery)=>m::distance(c.at,p.goal)<=16,_=>false}){return false;}
    let Some(facts)=theater::route(p.ty,a.from)else{return false;};
    // The exact same-tick Quote already contains the completed visible
    // occupancy scan; queued native writes are not applied during this
    // callback. Repeat direct current footprint/ore/route facts and leave
    // final native deployment legality to CanDeploy.
    if size(me,p.into,f,false)!=Some(p.size)||!clear(p,a.from,facts)||q.stock()<16{return false;}
    let mut stock=0;
    for p in &q.ore{
        if client::budget_left()<MIN_BUDGET+20_000{return false;}
        let c=Cell(p.cell.0);
        if client::get(c,Prop::Ore).is_ok_and(|v|v>0)&&client::get(c,Prop::Revealed)==Ok(1)
            &&client::get(c,Prop::Obstructed)==Ok(0)&&client::get(c,facts.0)==Ok(facts.2)
            &&client::get(c,facts.1)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0){stock+=1;if stock>=16{break;}}
    }
    if stock<16{return false;}
    if let Some(post)=a.post{
        let Some(h)=theater::hazard_rows(f,p.ty,MIN_BUDGET+20_000)else{return false;};
        mobility::risk_clear(a.from,post,&h)&&engagement::clear_segment(facts,Cell(a.from.cell.0),Cell(post.cell.0),&mut BTreeMap::new(),MIN_BUDGET+20_000)
    }else{a.from==p.goal}
}

// A free factory apron witnesses a reachable zone only, not a native spawn
// cell or future route. The real delivered actor must repeat all checks.
fn access(source:Asset,ty:i64)->Option<(Post,(Prop,Prop,i64))>{
    let at=mobility::post(Cell(source.cell.0));
    for n in [4,5,6]{
        for (dx,dy) in [(1,0),(0,1),(-1,0),(0,-1),(1,1),(-1,-1),(-1,1),(1,-1)]{
            let Some(p)=offset(at,dx*n,dy*n)else{continue;};
            let c=Cell(p.cell.0);
            let Some(facts)=theater::route(ty,p)else{continue;};
            if client::get(c,Prop::Obstructed)==Ok(0)&&client::get(c,facts.1)==Ok(1){return Some((p,facts));}
        }
    }
    None
}
fn source_live(me:House,grant:Delegation,source:Asset)->bool{
    let u=Techno(source.id.native);
    source.ready&&source.role==Role::Building(Item::Weapons)&&classify(TypeRef(source.ty))==Some(source.role)
        &&client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::OnMap)==Ok(1)
        &&client::get(u,Prop::Type)==Ok(source.ty)&&client::get(u,Prop::UnderConstruction)==Ok(0)
        &&client::get(u,Prop::Cell)==Ok(source.cell.0)&&grant.allows_entity(Domain::Production,grouped(u))
}
fn remote_cores(f:&Frame,p:Post)->bool{
    f.cores.iter().all(|a|match a.role{Role::Yard=>m::distance(a.at,p)>24,
        Role::Building(Item::Refinery)=>m::distance(a.at,p)>16,_=>true})
}
pub(super) fn recruit(me:House,grant:Delegation,assets:&[Asset],auth:&Authority,f:&Frame,
    candidates:&[(i64,i64,i64)],cash:i64,now:u64)->Option<Recruit>{
    if !native_mineral_view_available() { return None; }
    if !f.contacts_complete||f.defense().is_some()||assets.iter().any(|a|matches!(a.role,Role::Maker(_))){return None;}
    let source=*assets.iter().find(|a|a.ready&&a.role==Role::Building(Item::Weapons)&&auth.permits(a.id,Domain::Production))?;
    if !source_live(me,grant,source){return None;}
    let mut candidates=candidates.to_vec();candidates.sort_by_key(|&(ty,cost,_)|(cost,ty));
    for (ty,cost,into) in candidates.into_iter().filter(|&(_,cost,_)|cost>0&&cash.saturating_sub(cost)>=7000).take(2){
        if client::budget_left()<FLOOR+100_000{return None;}
        let Some(size)=size(me,into,f,true)else{continue;};
        let Some((access,facts))=access(source,ty)else{continue;};
        let Some(h)=theater::hazard_rows(f,ty,FLOOR)else{continue;};
        let dirs=[(-1,0),(1,0),(0,-1),(0,1),(-1,-1),(-1,1),(1,-1),(1,1)];
        let start=(now/120) as usize%8;
        for j in 0..2{
            let (dx,dy)=dirs[(start+j)%8];
            let Some(goal)=offset(access,dx*32,dy*32)else{continue;};
            let Some(origin)=offset(goal,-1,-1)else{continue;};
            let site=Site{goal,origin,size};
            if !remote(assets,goal)||f.contacts.iter().any(|c|m::distance(c.at,goal)<=16)
                ||!mobility::risk_clear(access,goal,&h)||!clear_site(site,None,facts)||!empty_site(me,site,None,FLOOR){continue;}
            let Some(mut ore)=ore_site(me,site,facts,FLOOR)else{continue;};
            ore.retain(|&p|m::distance(p,goal)<=9&&remote(assets,p));if ore.len()<16{continue;}
            return Some(Recruit{at:now,source:source.id,source_ty:source.ty,ty,into,cost,site,access,ore});
        }
    }
    None
}
pub(super) fn recruit_admit(me:House,grant:Delegation,id:ActorId,ty:i64,q:Option<&Recruit>,f:Option<&Frame>)->bool{
    if !native_mineral_view_available() { return false; }
    let Some(q)=q.filter(|q|q.source==id&&q.ty==ty&&u64::try_from(client::frame()).ok()==Some(q.at))else{return false;};
    let Some(f)=f.filter(|f|f.at==q.at&&f.contacts_complete&&f.defense().is_none())else{return false;};
    let Some(c)=f.cores.iter().find(|c|c.id==id&&c.ty==q.source_ty&&c.role==Role::Building(Item::Weapons))else{return false;};
    let source=Asset{id,ty:q.source_ty,role:c.role,cell:c.at.cell,ready:true,radar:false};
    if !source_live(me,grant,source)||classify(TypeRef(ty))!=Some(Role::Maker(q.into))
        ||client::get(TypeRef(ty),Prop::Cost)!=Ok(q.cost)||q.cost<=0||size(me,q.into,f,false)!=Some(q.site.size)
        ||!remote_cores(f,q.site.goal)||f.contacts.iter().any(|c|m::distance(c.at,q.site.goal)<=16){return false;}
    let Some((p,facts))=access(source,ty)else{return false;};
    // Same callback's positive occupancy survey remains the witness.
    // Final native Buildable/queue validation still runs in the Port.
    if p!=q.access||!clear_site(q.site,None,facts){return false;}
    let Some(h)=theater::hazard_rows(f,ty,MIN_BUDGET+20_000)else{return false;};
    if !mobility::risk_clear(p,q.site.goal,&h){return false;}
    let mut count=BTreeMap::new();
    for &p in &q.ore{
        if client::budget_left()<MIN_BUDGET+20_000{return false;}
        let c=Cell(p.cell.0);
        if m::distance(p,q.site.goal)<=9&&remote_cores(f,p)&&client::get(c,Prop::Ore).is_ok_and(|v|v>0)
            &&client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::Obstructed)==Ok(0)
            &&client::get(c,Prop::BridgeDeck)==Ok(0)&&client::get(c,facts.0)==Ok(facts.2)&&client::get(c,facts.1)==Ok(1){
            count.insert(p.cell,());if count.len()>=16{return true;}
        }
    }
    false
}
