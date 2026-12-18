//! Read-only M15 projection. All foreign object handles originate in the
//! already ACL-filtered current visible scan; no lookup of remembered ids.
use super::*;
use skylyn::ra2::runtime::{campaign::{Frame,Kind,Sight},front::{Unit,rotation::Post},mobility::{Contact,TargetDomain},theater};
const FLOOR:i32=220_000;
// Static rule classification only, bounded and cleared by the existing
// match/seat invalidation boundary. Never cache a live enemy observation.
thread_local! {
    static KINDS:std::cell::RefCell<BTreeMap<(i64,u8,bool),Kind>>=Default::default();
}
pub(super) fn invalidate(){KINDS.with(|c|c.borrow_mut().clear());}
fn classified(c:Contact)->Kind{
    let key=(c.ty,c.domain as u8,c.building);
    if let Some(k)=KINDS.with(|cache|cache.borrow().get(&key).copied()){return k;}
    let k=kind(c).unwrap_or(Kind::Unknown);
    if k!=Kind::Unknown{KINDS.with(|cache|{let mut cache=cache.borrow_mut();if cache.len()<128{cache.insert(key,k);}});}
    k
}

// A small positive subset of non-shooting types. Any unfamiliar slot,
// special weapon, factory or non-ground type is *not* a soft cleanup target.
fn kind(c:Contact)->Option<Kind>{
    use aux_production::{flag,integer,name};
    if c.domain!=TargetDomain::Land{return Some(Kind::Combat);}
    let n=name(c.ty)?;
    if c.building&&(flag(&n,"ConstructionYard",false)?||!rule(&n,"Factory")?.is_empty()){
        return Some(Kind::Production);
    }
    let miner=!c.building&&flag(&n,"Harvester",false)?;
    if !c.building&&!miner{return Some(Kind::Combat);}
    for k in ["Primary","Secondary","ElitePrimary","EliteSecondary","Spawns","DeploysInto","Enslaves","SuperWeapon","SuperWeapon2"]{
        if !rule(&n,k)?.is_empty(){return Some(if c.building{Kind::StaticThreat}else{Kind::Combat});}
    }
    if integer(&n,"TurretCount",0)?>0||integer(&n,"WeaponCount",0)?>0{return Some(Kind::Unknown);}
    for k in ["Gunner","DeployFire","DeployToFire","IsGattling","OpenTopped","Suicide","C4","Weeder","Spawned","BaseDefense"]{
        if flag(&n,k,false)?{return Some(Kind::Unknown);}
    }
    Some(if c.building{Kind::Passive}else{Kind::Miner})
}

pub(super) fn project(me:House,t:&theater::Frame,now:u64)->Frame{
    let mut frame=Frame{at:now,complete:t.contacts_complete&&t.contacts.len()<=48,sightings:vec![]};
    for &c in t.contacts.iter().take(48){
        if client::budget_left()<FLOOR{frame.complete=false;break;}
        if c.id==NO_HANDLE||c.ty==NO_HANDLE||c.hp<=0||c.at.cell.0==NO_HANDLE{frame.complete=false;continue;}
        // Owner is explicitly allowed by the SEEN_OBJECT ACL. The incoming
        // snapshot is already an Enemy relation query, including disguises.
        let Ok(owner)=client::get(Techno(c.id),Prop::Owner)else{frame.complete=false;continue;};
        if owner==NO_HANDLE||owner==me.0{frame.complete=false;continue;}
        let k=classified(c);
        frame.sightings.push(Sight{contact:c,owner,kind:k});
    }
    frame
}

/// Ordinary coordinate scouting beyond the eight stock waypoints. Only
/// map-valid public zone and own Revealed facts; do not inspect unseen
/// obstruction, weapons, assets or occupancy. Actual moves use current sight.
pub(super) fn frontier(units:&[Unit],bases:&[(u16,u16)],now:u64)->Vec<(CellKey,(u16,u16))>{
    let mut candidates=units.iter().filter(|u|u.idle&&u.hp>=800&&u.interruptible).collect::<Vec<_>>();
    candidates.sort_by_key(|u|u.id);
    let len=candidates.len();
    if len>0{candidates.rotate_left((now/120) as usize%len);}
    let mut out=vec![];
    for u in candidates.into_iter().take(2){
        if client::budget_left()<FLOOR{break;}
        let Some((zone,_))=front::ground(TypeRef(u.ty))else{continue;};
        let Ok(z)=client::get(Cell(u.cell.0),zone)else{continue;};
        if z<=0{continue;}
        // Probe a rotating ring of ordinary coordinates, not a full map scan.
        let dirs=[(1i32,0i32),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1)];
        for i in 0..8{
            if client::budget_left()<FLOOR||out.len()>=8{break;}
            let (dx,dy)=dirs[((now/120) as usize+i)%8];
            let n=if i%2==0{16}else{32};
            let (Ok(x),Ok(y))=(u16::try_from(i32::from(u.xy.0)+dx*n),u16::try_from(i32::from(u.xy.1)+dy*n))else{continue;};
            if bases.iter().any(|&b|b.0.abs_diff(x).max(b.1.abs_diff(y))<=24){continue;}
            let cell=Cell::at(x,y);
            if client::get(cell,Prop::Revealed)==Ok(0)&&client::get(cell,zone)==Ok(z)&&!out.iter().any(|(c,_)|*c==CellKey(cell.0)){
                out.push((CellKey(cell.0),(x,y)));
            }
        }
    }
    out
}
pub(super) fn add_memory_points(points:&mut Vec<(CellKey,(u16,u16))>,memory:&[Post]){
    for p in memory.iter().take(8){
        if !points.iter().any(|(cell,_)|*cell==p.cell){points.push((p.cell,p.xy));}
    }
}
