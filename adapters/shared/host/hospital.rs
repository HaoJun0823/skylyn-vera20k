//! M09 conservative free Hospital=yes path, no repair-depot spending, no
//! speculative pathfinding, no ordinary Enter into grinding/garrison types.
use super::*;
use skylyn::ra2::runtime::{hospital::{Approach,Frame,Observation,Quote},specialist::Identity,theater::Frame as Theater,mobility as m,front::rotation::Post};
fn off(n:&str,k:&str)->bool{rule(n,k).is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),""|"no"|"false"|"0"))}
fn ordinary(ty:i64)->bool{
    let Some(n)=aux_production::name(ty)else{return false;};
    client::get(TypeRef(ty),Prop::Category)==Ok(Category::Building as i64)
        &&rule(&n,"Hospital").is_some_and(|s|matches!(s.to_ascii_lowercase().as_str(),"yes"|"true"|"1"))
        &&["Grinding","Cloning","Armory","UnitRepair","UnitReload","Bunker","InfantryAbsorb","UnitAbsorb","CanBeOccupied","OpenTopped","Tunnel","Units.UseRepairCost"].into_iter().all(|k|off(&n,k))
        &&["UndeploysInto","Units.RepairStep","Units.RepairRate","Units.RepairPercent"].into_iter().all(|k|rule(&n,k).is_some_and(|s|s.is_empty()))
        &&rule(&n,"MaxNumberOccupants").is_some_and(|s|s.is_empty()||s.parse::<i64>().ok()==Some(0))
        &&client::get(TypeRef(ty),Prop::Ammo)==Ok(-1)
        &&client::get(TypeRef(ty),Prop::Passengers)==Ok(0)
}
fn owned(me:House,id:Identity)->bool{
    let u=Techno(id.id.native);
    client::get(u,Prop::Owner)==Ok(me.0)&&client::get(u,Prop::Type)==Ok(id.ty)
        &&client::get(u,Prop::Health).is_ok_and(|hp|hp>0)
}
fn facility(me:House,grant:Delegation,id:Identity)->Option<Post>{
    let u=Techno(id.id.native);
    if !ordinary(id.ty)||!owned(me,id)||client::get(u,Prop::OnMap)!=Ok(1)
        ||client::get(u,Prop::UnderConstruction)!=Ok(0)||client::get(u,Prop::PassengerCount)!=Ok(0)
        ||client::get(u,Prop::Mission)!=Ok(Mission::Guard as i64)||!grant.allows_entity(Domain::Forces,grouped(u)){return None;}
    Some(mobility::post(Cell(client::get(u,Prop::Cell).ok()?)))
}
fn patient(me:House,grant:Delegation,id:Identity)->Option<(Post,i64,i64)>{
    let u=Techno(id.id.native);
    if !reinforce::profile(TypeRef(id.ty)).is_some_and(|p|p.0==Product::Infantry)||!owned(me,id)
        ||client::get(u,Prop::OnMap)!=Ok(1)||!idle(u)||!unselected(u)
        ||!grant.allows_entity(Domain::Forces,grouped(u))||client::get(u,Prop::Target)!=Ok(NO_HANDLE)
        ||client::get(u,Prop::Transport)!=Ok(NO_HANDLE)||client::get(u,Prop::PassengerCount)!=Ok(0)
        ||client::get(u,Prop::OnBridge)!=Ok(0)||client::get(u,Prop::Parasite)!=Ok(NO_HANDLE)
        ||client::get(u,Prop::Deployed)!=Ok(0){return None;}
    let hp=client::get(u,Prop::Health).ok()?;let strength=client::get(TypeRef(id.ty),Prop::Strength).ok()?;
    if hp<=0||strength<=0||hp.saturating_mul(5)>strength.saturating_mul(3){return None;}
    Some((mobility::post(Cell(client::get(u,Prop::Cell).ok()?)),hp,strength))
}
fn apron(from:Post,location:Post)->bool{
    let c=Cell(from.cell.0);
    ((from.xy.0.checked_add(1)==Some(location.xy.0)&&from.xy.1==location.xy.1)
        ||(from.xy.1.checked_add(1)==Some(location.xy.1)&&from.xy.0==location.xy.0))
        &&client::get(c,Prop::Revealed)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)
        &&client::get(c,Prop::Obstructed)==Ok(0)&&client::get(c,Prop::Passable_Foot)==Ok(1)
        &&client::get(c,Prop::Zone_Infantry).is_ok_and(|z|z>0)
}
fn observe(me:House,q:Quote,own:&[(ActorId,i64)])->Option<Observation>{
    let u=Techno(q.patient.id.native);let b=Techno(q.facility.id.native);
    if !owned(me,q.patient)||!owned(me,q.facility)||client::get(b,Prop::OnMap)!=Ok(1)
        ||client::get(b,Prop::Cell)!=Ok(q.location.cell.0)||client::get(b,Prop::UnderConstruction)!=Ok(0){return None;}
    let hp=client::get(u,Prop::Health).ok()?;
    let count=client::get(b,Prop::PassengerCount).ok()?;
    let carrier=client::get(u,Prop::Transport).ok()?;
    match client::get(u,Prop::OnMap).ok()?{
        0 if carrier==b.0&&count==1=>Some(Observation::Inside{patient:u.0,ty:q.patient.ty,facility:b.0,facility_ty:q.facility.ty,hp}),
        1 if carrier==NO_HANDLE&&count==0=>{
            let patient=own.iter().find(|(i,t)|i.native==u.0&&*t==q.patient.ty)?.0;
            let facility=own.iter().find(|(i,t)|i.native==b.0&&*t==q.facility.ty)?.0;
            Some(Observation::Returned{patient,ty:q.patient.ty,facility,facility_ty:q.facility.ty,
                at:mobility::post(Cell(client::get(u,Prop::Cell).ok()?)),hp,strength:client::get(TypeRef(q.patient.ty),Prop::Strength).ok()?})
        }
        _=>None,
    }
}
fn safe(t:&Theater,from:Post,location:Post)->bool{
    t.contacts_complete&&t.contacts.iter().all(|c|m::distance(c.at,from)>18&&m::distance(c.at,location)>18)
}
fn approaches(location:Post)->impl Iterator<Item=Post>{
    [(location.xy.0.checked_sub(1),Some(location.xy.1)),(Some(location.xy.0),location.xy.1.checked_sub(1))]
        .into_iter().filter_map(|(x,y)|Some(mobility::post(Cell::at(x?,y?))))
}
fn clear_approach(a:Approach,t:&Theater,floor:i32)->bool{
    let q=a.q;let dx=a.start.xy.0.abs_diff(q.from.xy.0);let dy=a.start.xy.1.abs_diff(q.from.xy.1);
    if !(dx==0||dy==0||dx==dy)||!safe(t,a.start,q.location)||!safe(t,q.from,q.location)||!apron(q.from,q.location)
        ||!(1..=4).contains(&m::distance(a.start,q.from)){return false;}
    let Some(facts)=theater::route(q.patient.ty,a.start)else{return false;};
    let Some(h)=theater::hazard_rows(t,q.patient.ty,floor)else{return false;};
    mobility::risk_clear(a.start,q.from,&h)&&engagement::clear_segment(facts,Cell(a.start.cell.0),Cell(q.from.cell.0),&mut BTreeMap::new(),floor)
}
pub(super) fn project(me:House,grant:Delegation,own:&[(ActorId,i64)],auth:&mut Authority,t:Option<&Theater>,
    interest:Option<Quote>,movement:Option<Approach>,blocked:&[i64],now:u64)->Option<Frame>{
    let mut f=Frame{at:now,..Default::default()};
    if let Some(q)=interest{f.observation=observe(me,q,own);return Some(f);}
    if let Some(a)=movement{
        if own.contains(&(a.q.patient.id,a.q.patient.ty))
            &&let Some((at,_,_))=patient(me,grant,a.q.patient)
            &&at==a.q.from{
            f.observation=Some(Observation::Approached{patient:a.q.patient,at});
        }
        return Some(f);
    }
    let t=t.filter(|t|t.at==now&&t.contacts_complete)?;
    let mut hospitals=vec![];
    for &(id,ty) in own.iter().take(128){
        if client::budget_left()<MIN_BUDGET+130_000{return None;}
        let i=Identity{id,ty};
        if blocked.contains(&id.native)||client::get(TypeRef(ty),Prop::Category)!=Ok(Category::Building as i64){continue;}
        if let Some(location)=facility(me,grant,i){hospitals.push((i,location));if hospitals.len()>=4{break;}}
    }
    if hospitals.is_empty(){return None;}
    let mut staged=None;
    for &(id,ty) in own.iter().take(128){
        if client::budget_left()<MIN_BUDGET+110_000{break;}
        if blocked.contains(&id.native)||client::get(TypeRef(ty),Prop::Category)!=Ok(Category::Infantry as i64){continue;}
        let who=Identity{id,ty};
        let Some((from,hp,strength))=patient(me,grant,who)else{continue;};
        if let Some(&(facility,location))=hospitals.iter().find(|(_,p)|apron(from,*p)&&safe(t,from,*p)){
            auth.allowed.insert((id,Domain::Forces));auth.allowed.insert((facility.id,Domain::Forces));
            f.quote=Some(Quote{at:now,patient:who,from,hp,strength,facility,location});return Some(f);
        }
        // One witnessed <=4-cell leg directly to a real apron, no guessed
        // footprint edges, no persistent multi-leg medical route.
        if staged.is_none(){
            'hospital:for &(facility,location) in &hospitals{
                if client::budget_left()<MIN_BUDGET+110_000{break;}
                if m::distance(from,location)>5||!safe(t,from,location){continue;}
                for goal in approaches(location){
                    let a=Approach{q:Quote{at:now,patient:who,from:goal,hp,strength,facility,location},start:from};
                    if clear_approach(a,t,MIN_BUDGET+100_000){staged=Some(a);break 'hospital;}
                }
            }
        }
    }
    if let Some(a)=staged{
        auth.allowed.insert((a.q.patient.id,Domain::Forces));
        auth.allowed.insert((a.q.facility.id,Domain::Forces));
        f.approach=Some(a);return Some(f);
    }
    None
}
pub(super) fn admit(me:House,grant:Delegation,q:Quote,f:Option<&Frame>,t:Option<&Theater>,ledger:&IdentityLedger)->bool{
    f.is_some_and(|f|f.at==q.at&&f.quote==Some(q))&&u64::try_from(client::frame()).ok()==Some(q.at)
        &&t.is_some_and(|t|t.at==q.at&&safe(t,q.from,q.location))
        &&ledger.own(q.facility.id.native).is_some_and(|a|a.id==q.facility.id&&a.ty==q.facility.ty)
        &&facility(me,grant,q.facility)==Some(q.location)&&patient(me,grant,q.patient)==Some((q.from,q.hp,q.strength))
        &&apron(q.from,q.location)
}
pub(super) fn admit_approach(me:House,grant:Delegation,a:Approach,f:Option<&Frame>,t:Option<&Theater>,ledger:&IdentityLedger)->bool{
    let q=a.q;
    f.is_some_and(|f|f.at==q.at&&f.approach==Some(a))&&u64::try_from(client::frame()).ok()==Some(q.at)
        &&ledger.own(q.facility.id.native).is_some_and(|v|v.id==q.facility.id&&v.ty==q.facility.ty)
        &&facility(me,grant,q.facility)==Some(q.location)&&patient(me,grant,q.patient)==Some((a.start,q.hp,q.strength))
        &&t.is_some_and(|t|t.at==q.at&&clear_approach(a,t,MIN_BUDGET+20_000))
}
