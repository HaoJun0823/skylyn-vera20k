//! Native M19 projections. Every dynamic mineral/sight fact is current;
//! previous panels and peer claims are coordinate-only scheduling inputs.
use super::*;
use skylyn::ra2::{l0::plan_policy::BuildPlanItem as Item,runtime::{
    long_game::{self as lg,OrePanel,OreProbe,OreRow,Regroup,Frame,Posture},
    front::{self as f,rotation::Post},theater as t,mobility as m,ability as ab}};
const FLOOR:i32=180_000;

fn visible(p:Post)->bool{
    p.cell.0!=NO_HANDLE&&mobility::post(Cell(p.cell.0))==p
        &&client::get(Cell(p.cell.0),Prop::Revealed)==Ok(1)
        &&client::get(Cell(p.cell.0),Prop::Obstructed).is_ok()
}
fn row(p:Post,zone:Prop,pass:Prop,z:i64)->Option<OreRow>{
    let c=Cell(p.cell.0);
    if client::budget_left()<FLOOR||!visible(p)
        ||client::get(c,zone)!=Ok(z)||client::get(c,pass)!=Ok(1)
        ||client::get(c,Prop::BridgeDeck)!=Ok(0)||client::get(c,Prop::Obstructed)!=Ok(0){return None;}
    let amount=client::get(c,Prop::Ore).ok()?;
    (amount>=0).then_some(OreRow{at:p,amount})
}
fn panel(me:House,assets:&[Asset],probe:&OreProbe,now:u64)->Option<OrePanel>{
    if !native_mineral_view_available() { return None; }
    let bay=probe.bay;let base=mobility::post(Cell(bay.cell.0));let b=Techno(bay.id.native);
    if !assets.iter().any(|a|a.id==bay.id&&a.ty==bay.ty&&a.ready&&a.cell==bay.cell&&a.role==Role::Building(Item::Refinery))
        ||client::get(b,Prop::Owner)!=Ok(me.0)||client::get(b,Prop::Type)!=Ok(bay.ty)
        ||client::get(b,Prop::Cell)!=Ok(bay.cell.0)||client::get(b,Prop::UnderConstruction)!=Ok(0){return None;}
    // Seed: a positive own miner witnesses a compatible ground component
    // near this bay. Review: the exact recorded cells must still have that
    // component, even if the miner has since migrated to another region.
    let (miner_ty,zone,pass,z)=if let Some((ty,z))=probe.context{
        if !assets.iter().filter(|a|a.role==Role::Truck&&a.ty==ty).take(8).any(|a|
            client::budget_left()>=FLOOR&&client::get(Techno(a.id.native),Prop::Owner)==Ok(me.0)
                &&client::get(Techno(a.id.native),Prop::Type)==Ok(ty)){return None;}
        let zone=service::zone(TypeRef(ty))?;let (_,pass)=front::ground(TypeRef(ty))?;
        (ty,zone,pass,z)
    }else{
        let mut miners=assets.iter().filter(|a|a.role==Role::Truck
            &&m::distance(mobility::post(Cell(a.cell.0)),base)<=32).collect::<Vec<_>>();
        miners.sort_by_key(|a|(m::distance(mobility::post(Cell(a.cell.0)),base),a.id));
        miners.into_iter().take(8).find_map(|a|{
            let u=Techno(a.id.native);let c=Cell(a.cell.0);
            if client::budget_left()<FLOOR||client::get(u,Prop::Owner)!=Ok(me.0)
                ||client::get(u,Prop::Type)!=Ok(a.ty)||client::get(u,Prop::Cell)!=Ok(c.0)
                ||client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::OnBridge)!=Ok(0){return None;}
            let zone=service::zone(TypeRef(a.ty))?;
            let (_,pass)=front::ground(TypeRef(a.ty))?;
            let z=client::get(c,zone).ok()?;
            (z>0).then_some((a.ty,zone,pass,z))
        })?
    };
    let rows=if probe.context.is_some(){
        // Never replace a disappeared, hidden, occupied or unreadable tile
        // with zero. Abort all comparison if even one panel cell is unknown.
        probe.points.iter().map(|&p|{
            if m::distance(base,p)>24{return None;}row(p,zone,pass,z)
        }).collect::<Option<Vec<_>>>()?
    }else{
        let scan=pages::<128>(Find::cells().near(Cell(bay.cell.0),24*256).seen_by(me)
            .where_prop(Prop::Ore,Op::Gt,0),1);
        if scan.incomplete.is_some_and(|v|v!=Incomplete::PageLimit){return None;}
        let mut points=scan.handles.into_iter().map(|raw|mobility::post(Cell(raw))).collect::<Vec<_>>();
        points.sort_by_key(|&p|(m::distance(p,base),p.cell.0));points.dedup_by_key(|p|p.cell);
        let mut rows=vec![];
        for p in points{
            if client::budget_left()<FLOOR||rows.len()>=24{break;}
            if m::distance(p,base)>24||probe.excluded.contains(&p.cell){continue;}
            // Initial panels partition overlapping positive cells by nearest
            // live refinery (deterministic tie). No double-counted stock.
            if assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Refinery))
                .min_by_key(|a|(m::distance(p,mobility::post(Cell(a.cell.0))),a.id)).is_none_or(|a|a.id!=bay.id){continue;}
            if let Some(r)=row(p,zone,pass,z).filter(|r|r.amount>0){rows.push(r);}
        }
        if rows.len()<8{return None;}rows
    };
    Some(OrePanel{at:now,bay,center:base,miner_ty,zone:z,complete:true,rows})
}
fn regroup(me:House,grant:Delegation,auth:&Authority,r:&Runtime,t:&t::Frame,now:u64)->Option<Regroup>{
    if t.at!=now||!t.contacts_complete||t.force().is_none()||t.defense().is_some(){return None;}
    let posture=r.long_game_posture(now);
    if matches!(posture,Posture::Campaign|Posture::Recovery){return None;}
    let mut excluded=r.combat_priority();excluded.extend(r.theater_priority());
    excluded.extend(r.mobility_priority());excluded.extend(r.long_game_priority());
    let blocked=r.specialist_blocked();let mut choices=vec![];
    for &u in &t.fighters{
        if u.domain!=m::TargetDomain::Land||!u.idle||u.attacking||u.hp<400
            ||excluded.contains(&u.id)||blocked.contains(&u.id.native)||!auth.permits(u.id,Domain::Forces)
            ||t.cores.iter().filter(|c|c.important()).any(|c|m::distance(u.at,c.at)<=18){continue;}
        for &home in &t.cores{
            if !home.important()||!(19..=64).contains(&m::distance(u.at,home.at)){continue;}
            let reserves=lg::reserves(t,home,auth);
            if posture!=Posture::Refit&&(reserves>=2||u.hp<800){continue;}
            if !t.contacts.iter().all(|c|m::distance(c.at,u.at)>28&&m::distance(c.at,home.at)>24){continue;}
            choices.push(((reserves>=2,reserves,u.hp,m::distance(u.at,home.at),u.id,home.id),u,home));
        }
    }
    choices.sort_by_key(|x|x.0);
    for (_,u,home) in choices.into_iter().take(3){
        if client::budget_left()<FLOOR+40_000{break;}
        if !grant.allows_entity(Domain::Forces,grouped(Techno(u.id.native)))||!theater::core_live(me,home){continue;}
        if let Some(post)=theater::step(t,u,home,FLOOR){
            let q=Regroup{at:now,actor:u,home,post};
            if q.admits(t){return Some(q);}
        }
    }
    None
}
pub(super) fn project(me:House,grant:Delegation,assets:&[Asset],own:&[(ActorId,i64)],auth:&Authority,r:&Runtime,
    front:Option<&f::Front>,theater:Option<&t::Frame>,operations:Option<&m::Frame>,ability:Option<&ab::Frame>,
    ore_due:bool,now:u64)->Frame{
    let mut frame=Frame{at:now,..Default::default()};
    let mut coords=vec![];
    let land_goals=r.combat_recon_goals();
    if let Some(f)=front{
        coords.extend(f.points.iter().filter(|(cell,_)|f.scout_seen.contains(cell)).map(|&(cell,xy)|Post{cell,xy}));
        coords.extend(land_goals.iter().copied().filter(|p|f.scout_seen.contains(&p.cell)));
    }
    // M18 samples are matched to an actual Recon/Reveal watch, not merely
    // a native accepted launch. Sight is valid regardless of causal source.
    if let Some(a)=ability.filter(|a|a.at==now){
        let watches=r.ability_watches();
        for s in a.samples.iter().filter(|s|s.at==now){
            for w in watches.iter().filter(|w|w.sent==s.sent&&matches!(w.kind,ab::Kind::Reveal|ab::Kind::Recon)){
                coords.extend(s.visible_cells.iter().copied().filter(|p|w.cells.contains(p)));
            }
        }
    }
    if let Some(o)=operations.filter(|o|o.observed_at==now){
        // The naval goal may be visible *before* sailing. Only a positively
        // present own hull at the actual goal contributes shared coverage.
        for (id,p) in r.mobility_patrol_goals(now){
            if o.units.iter().any(|u|u.id==id&&u.kind==m::Kind::Sea&&u.at==p&&own.contains(&(id,u.ty))){coords.push(p);}
        }
    }
    for p in coords.into_iter().take(96){
        if frame.sight.len()>=48||client::budget_left()<FLOOR{break;}
        if !frame.sight.contains(&p)&&visible(p){frame.sight.push(p);}
    }
    if ore_due&&client::budget_left()>=FIND_RESERVE+180_000{
        if let Some(probe)=r.long_game_ore_probe(assets,now){
            frame.ore=panel(me,assets,&probe,now);
            frame.ore_probe=Some(probe);
        }
    }
    if client::budget_left()>=FLOOR+40_000{
        frame.regroup=theater.and_then(|t|regroup(me,grant,auth,r,t,now));
    }
    frame
}
pub(super) fn admit(me:House,grant:Delegation,ledger:&IdentityLedger,q:Regroup,
    frame:Option<&Frame>,theater:Option<&t::Frame>)->bool{
    let Some(f)=frame.filter(|f|f.at==q.at&&f.regroup==Some(q)&&u64::try_from(client::frame()).ok()==Some(f.at))else{return false;};
    let Some(t)=theater.filter(|t|t.at==f.at&&q.admits(t))else{return false;};
    let a=q.actor;let u=Techno(a.id.native);
    if !ledger.own(a.id.native).is_some_and(|v|v.id==a.id&&v.ty==a.ty)
        ||!ledger.own(q.home.id.native).is_some_and(|v|v.id==q.home.id&&v.ty==q.home.ty)
        ||!theater::core_live(me,q.home)||!grant.allows_entity(Domain::Forces,grouped(u))
        ||theater::domain(a.ty)!=Some(m::TargetDomain::Land)
        ||theater::fighter(me,a.id,a.ty,m::TargetDomain::Land)!=Some(a)
        ||engagement::native_basic(u).is_none_or(|n|n.mission!=f::tactical::Mission::Idle||n.target!=0||n.destination!=0){return false;}
    let Some(facts)=theater::route(a.ty,a.at)else{return false;};
    let floor=MIN_BUDGET+20_000;
    let Some(h)=theater::hazard_rows(t,a.ty,floor)else{return false;};
    mobility::risk_clear(a.at,q.post,&h)
        &&engagement::clear_segment(facts,Cell(a.at.cell.0),Cell(q.post.cell.0),&mut BTreeMap::new(),floor)
}
