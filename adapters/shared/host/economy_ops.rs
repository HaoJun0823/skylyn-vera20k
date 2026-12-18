//! Native only: bounded positive economy facts, not synthetic receipts.
use super::*;
use skylyn::ra2::{l0::plan_policy::BuildPlanItem as Item,runtime::economy_ops::{Frame,MinerSample}};
fn yes(n:&str,k:&str)->bool{rule(n,k).is_some_and(|v|matches!(v.to_ascii_lowercase().as_str(),"yes"|"true"|"1"))}
fn name(ty:i64)->Option<String>{
    let mut b=[0;128];Some(client::name_of(NameKind::TechnoType,TypeRef(ty).id(),&mut b).ok()?.to_owned())
}
pub(super) fn stalled(u:Techno,at:CellKey)->bool{
    if !native_mineral_view_available() { return false; }
    at.0!=NO_HANDLE&&client::get(u,Prop::Cell)==Ok(at.0)
        &&client::get(u,Prop::Mission)==Ok(Mission::Harvest as i64)
        &&client::get(u,Prop::Moving)==Ok(0)&&client::get(u,Prop::Destination)==Ok(NO_HANDLE)
        &&client::get(u,Prop::Storage)==Ok(0)&&client::get(u,Prop::Deployed)==Ok(0)
        &&client::get(Cell(at.0),Prop::Ore)==Ok(0)
}
fn robot_target(me:House,ty:i64)->Option<i64>{
    let n=name(ty)?;
    let powered=rule(&n,"PowersUnit")?;
    if powered.is_empty()||!yes(&powered,"PoweredUnit"){return None;}
    let target=TypeRef::new(NameKind::TechnoType,client::lookup(NameKind::TechnoType,&powered).ok()?);
    if client::get(target,Prop::Category)!=Ok(Category::Vehicle as i64){return None;}
    let country=TypeRef(client::get(me,Prop::Country).ok()?);
    let mut b=[0;128];let country=client::name_of(NameKind::Country,country.id(),&mut b).ok()?;
    let includes=|k:&str|rule(&powered,k).map(|s|s.split(',').any(|v|v.trim().eq_ignore_ascii_case(country)));
    // An explicit exact Owner match is a conservative subset of native
    // ownability (DoubleOwned and side aliases still need a native reader).
    if includes("Owner")!=Some(true)||includes("ForbiddenHouses")!=Some(false){return None;}
    let required=rule(&powered,"RequiredHouses")?;
    if !required.is_empty()&&!required.split(',').any(|s|s.trim().eq_ignore_ascii_case(country)){return None;}
    Some(target.0)
}
pub(super) fn facility_admit(me:House,ty:i64,item:Item,_own:&[(ActorId,i64)])->bool{
    item!=Item::RobotControl||robot_target(me,ty).is_some()
}
pub(super) fn offer_admit(me:House,ty:i64)->bool{
    match classify(TypeRef(ty)){
        Some(Role::Building(Item::RobotControl))=>robot_target(me,ty).is_some(),
        Some(_)=>true,
        None=>false,
    }
}
pub(super) fn project(assets:&[Asset],own:&[(ActorId,i64)],now:u64)->Frame{
    let mut f=Frame{at:now,..Default::default()};
    for a in assets.iter().filter(|a|a.role==Role::Truck){
        if client::budget_left()<MIN_BUDGET+35_000{break;}
        let u=Techno(a.id.native);
        f.miners.push(MinerSample{id:a.id,ty:a.ty,at:a.cell,stalled:stalled(u,a.cell)});
    }
    // Do not derive credits earned from rules. The capability can only
    // inform the existing alternate-income gate with a positive NET trend.
    for &(id,ty) in own.iter().take(96){
        if client::budget_left()<MIN_BUDGET+35_000{break;}
        if client::get(TypeRef(ty),Prop::Category)!=Ok(Category::Building as i64){continue;}
        let u=Techno(id.native);
        if client::get(u,Prop::UnderConstruction)!=Ok(0)||client::get(u,Prop::Online)!=Ok(1){continue;}
        let Some(n)=name(ty)else{continue;};
        let positive=|key|rule(&n,key).and_then(|s|s.parse::<i64>().ok()).is_some_and(|v|v>0);
        if positive("ProduceCashAmount")&&positive("ProduceCashDelay"){
            f.alternate_income=true;break;
        }
    }
    f
}
