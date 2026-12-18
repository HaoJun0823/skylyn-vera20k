//! Defense facts from the native SDK. Unknown rule/scan inputs are not
//! promoted to empty defenses. No strategy priority table in the adapter.
use super::*;
use skylyn::ra2::{
    l0::{defense as policy, plan_policy::BuildPlanItem as Item},
    runtime::defense::{Counts, Frame, Grid, Quote},
};

thread_local! {
    static ARMED: std::cell::RefCell<BTreeMap<i64,policy::Armed>> = Default::default();
}
pub(super) fn invalidate() {
    ARMED.with(|c| c.borrow_mut().clear());
}
fn flag(s: &str, default: bool) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "" => Some(default),
        "yes" | "true" | "1" => Some(true),
        "no" | "false" | "0" => Some(false),
        _ => None,
    }
}
fn weapon(name: &str) -> Option<policy::WeaponProjection> {
    let id = client::lookup(NameKind::Weapon,name).ok()?;
    let range = i32::try_from(client::get(TypeRef::new(NameKind::Weapon,id),Prop::Range).ok()?).ok()?;
    let never_use = flag(&rule(name,"NeverUse")?,false)?;
    let projectile = rule(name,"Projectile")?;
    let (aa,ag) = if projectile.is_empty() || projectile.eq_ignore_ascii_case("none") {
        (None,None)
    } else {
        client::lookup(NameKind::Projectile,&projectile).ok()?;
        (Some(flag(&rule(&projectile,"AA")?,false)?),
         Some(flag(&rule(&projectile,"AG")?,true)?))
    };
    Some(policy::WeaponProjection {
        never_use,range_leptons:range,projectile_aa:aa,projectile_ag:ag
    })
}
fn compute_armed(ty:i64) -> Option<policy::Armed> {
    let mut buf=[0;128];
    let name=client::name_of(NameKind::TechnoType,TypeRef(ty).id(),&mut buf).ok()?;
    let turret=rule(name,"TurretCount")?;
    let count=if turret.is_empty() { 0 } else { turret.parse::<usize>().ok()? };
    let extended=rule(name,"WeaponCount")?;
    // Do not truncate an unknown modded weapon array and call it complete.
    if !extended.is_empty() && extended.parse::<usize>().ok()? > 2 || count>2 { return None; }
    let keys=if count>0 { ["Weapon1","Weapon2"] } else { ["Primary","Secondary"] };
    let mut weapons=Vec::new();
    for key in keys {
        let w=rule(name,key)?;
        if !w.is_empty() && !w.eq_ignore_ascii_case("none") {
            weapons.push(weapon(&w)?);
        }
    }
    Some(policy::armament(&weapons,256))
}
fn armed(ty:i64) -> Option<policy::Armed> {
    if let Some(a)=ARMED.with(|c|c.borrow().get(&ty).copied()) { return Some(a); }
    let a=compute_armed(ty)?;
    ARMED.with(|c| { let mut c=c.borrow_mut(); if c.len()<1024 { c.insert(ty,a); } });
    Some(a)
}
fn base_list(me:House) -> Option<(String,Vec<String>)> {
    let t=TypeRef(client::get(me,Prop::Country).ok()?);
    let mut buf=[0;128];
    let country=client::name_of(NameKind::Country,t.id(),&mut buf).ok()?;
    let side=rule(country,"Side")?;
    // Only the retail side aliases with an explicit mapping. Ares/custom
    // side overrides cannot be resolved through the pinned SDK projection.
    let key=match side.to_ascii_lowercase().as_str() {
        "gdi" | "allied" => "AlliedBaseDefenses",
        "nod" | "soviet" => "SovietBaseDefenses",
        "thirdside" | "yuri" => "ThirdBaseDefenses",
        _ => return None,
    };
    Some((country.to_owned(),tokens(&rule("AI",key)?)))
}
fn tokens(s:&str)->Vec<String> {
    s.split(',').map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect()
}
fn bounded_site(me:House,ty:i64,base:Cell)->Option<CellKey> {
    let mut q=Find::cells().near(base,14*256).of_type(TypeRef(ty)).seen_by(me)
        .where_prop(Prop::Placeable,Op::Eq,1);
    let mut page=[NO_HANDLE;32];
    let (n,_)=read_page(&mut q,&mut page,0).ok()?;
    page.get(..n)?.iter().copied().filter(|&c|c!=NO_HANDLE)
        .min_by_key(|&c| {let c=Cell(c);(c.x().abs_diff(base.x()).max(c.y().abs_diff(base.y())),c.0)})
        .map(CellKey)
}
fn ready_yard<'a>(assets:&'a[Asset],auth:&Authority) -> Option<&'a Asset> {
    assets.iter().filter(|a|a.role==Role::Yard && a.ready
        && auth.permits(a.id,Domain::Production)).min_by_key(|a|a.id)
}
fn quote(me:House,ty:i64,base:Cell) -> Option<Quote> {
    if client::budget_left()<FIND_RESERVE.saturating_add(100_000) { return None; }
    let t=TypeRef(ty);
    let cost=client::get(t,Prop::Cost).ok()?;
    let power=client::get(t,Prop::Power).ok()?;
    let plot=bounded_site(me,ty,base)?;
    Some(Quote{offer:Offer{item:Item::Defense,product:ty,cost,power},site:plot})
}
/// Include products already in either construction strip. Incomplete or
/// contested strips cannot prove a safe consumer purchase.
pub(super) fn grid(me:House,building:Line,defense:Line)->Option<Grid> {
    let mut output=i32::try_from(client::get(me,Prop::PowerOutput).ok()?).ok()?;
    let live_drain=i32::try_from(client::get(me,Prop::PowerDrain).ok()?).ok()?;
    let mut drain=live_drain;
    for line in [building,defense] {
        match line {
            Line::Busy(ty) | Line::Ready(ty) => {
                let power=i32::try_from(client::get(TypeRef(ty),Prop::Power).ok()?).ok()?;
                output=output.saturating_add(power.max(0));
                drain=drain.saturating_add(power.saturating_neg().max(0));
            }
            Line::Contested | Line::OpaqueDebt => return None,
            Line::Empty => {}
        }
    }
    Some(Grid{output,drain,live_drain})
}
pub(super) fn project(me:House, assets:&[Asset], auth:&Authority, rows:&[(i64,i64)],
    line:Line, building:Line, cash:i64, build_frame:bool, offers:&[Offer], approaching_air:usize, free:i64) -> Frame {
    let mut f=Frame::default();
    f.grid=grid(me,building,line);
    let Some(yard)=ready_yard(assets,auth) else { return f; };
    if let Line::Ready(ty)=line {
        if defense_line_type(TypeRef(ty)) && client::budget_left()>=FIND_RESERVE {
            f.ready_site=bounded_site(me,ty,Cell(yard.cell.0));
        }
        return f;
    }
    // Avoid a second expensive type scan on every tactical callback. Candidate
    // quotes are shared with the complete native BuildingTypes survey.
    if !build_frame || line!=Line::Empty || (cash<2800 && approaching_air==0) || offers.is_empty()
        || client::budget_left()<FIND_RESERVE.saturating_add(100_000) { return f; }
    if f.grid.is_none() { return f; }
    let Some((country,list))=base_list(me) else { return f; };
    let named:Vec<i64>=list.iter().filter_map(|name|client::lookup(NameKind::TechnoType,name).ok())
        .map(|id|TypeRef::new(NameKind::TechnoType,id).0).collect();
    let types:std::collections::BTreeSet<_>=rows.iter().map(|(_,ty)|*ty).collect();
    let mut counts=Counts::default();
    for ty in types {
        if client::budget_left()<MIN_BUDGET { return Frame::default(); }
        let Ok(category)=client::get(TypeRef(ty),Prop::Category) else { return f; };
        if category!=Category::Building as i64 { continue; }
        let n=rows.iter().filter(|(_,t)|*t==ty).count();
        if named.contains(&ty) { counts.plan_count+=n; }
        if classify(TypeRef(ty))==Some(Role::Yard) { continue; }
        let Some(a)=armed(ty) else { return f; };
        if a.range_cells<=0 { continue; }
        if list.is_empty() { counts.plan_count+=n; }
        counts.ring+=n;
        if a.anti_air { counts.air+=n; }
        if a.anti_ground { counts.ground+=n; }
    }
    let mut class=Vec::new();
    for offer in offers.iter().filter(|o|o.item==Item::Defense) {
        if client::budget_left()<MIN_BUDGET { return f; }
        let ty=offer.product;
        let Some(a)=armed(ty) else { return f; };
        let Ok(cost)=i32::try_from(offer.cost) else { return f; };
        if cost<=0 { continue; }
        let mut buf=[0;128];
        let Ok(name)=client::name_of(NameKind::TechnoType,TypeRef(ty).id(),&mut buf) else {return f;};
        let (Some(owner),Some(required),Some(base))=(rule(name,"Owner"),rule(name,"RequiredHouses"),rule(name,"IsBaseDefense")) else {return f;};
        let is_country_special=flag(&base,false)==Some(true)
            && skylyn::ra2::l0::facility_policy::country_special_tokens(&tokens(&owner),&tokens(&required),&country);
        class.push(policy::DefensePolicyCandidate {type_id:ty,armed:a,cost,eligible:true,is_country_special,
            owned_count:rows.iter().filter(|(_,t)|*t==ty).count()});
    }
    // Explicit list order; only an empty native list opens the class fallback.
    let selected:Vec<_>=if list.is_empty() {class.clone()} else {
        named.iter().filter_map(|ty|class.iter().find(|c|c.type_id==*ty).copied()).collect()
    };
    f.counts=Some(counts);
    let refineries=assets.iter().filter(|a|a.ready && a.role==Role::Building(Item::Refinery)).count();
    let harvesters=assets.iter().filter(|a|a.role==Role::Truck).count();
    let civ=|v:i64|v.clamp(0,i32::MAX as i64) as i32;
    // Choose only which candidate deserves the bounded preflight. Runtime
    // repeats the budget/director gates using its current commitments.
    let plan=policy::parallel_defense_plan(policy::ParallelDefenseFacts{
        approaching_aircraft:approaching_air,anti_air_towers:counts.air,
        defensive_ring:counts.ring,anti_ground_towers:counts.ground,
        refineries,harvesters,free_credits:civ(free),credits:civ(cash),
        director_admits_defense:true,..Default::default()
    });
    let need=plan.and_then(|p|p.preferred_need);
    if let Some(need)=need {
        if let Some(ty)=policy::specialized_defense_choice(&selected,need==policy::DefenseNeed::AntiAir) {
            let q=quote(me,ty,Cell(yard.cell.0));
            match need {policy::DefenseNeed::AntiAir=>f.air=q,policy::DefenseNeed::AntiGround=>f.ground=q}
            // A selected specialist with no legal site must wait; do not
            // replace it with a different product just to fill the strip.
            return f;
        }
    }
    if let Some(ty)=policy::defense_building_choice(&selected,&class,policy::DefensePolicyContext{
        anti_air_towers:counts.air,ring:counts.ring,refineries,harvesters,
        enemy_air:approaching_air>0,country_available:true
    }) {
        f.ring=quote(me,ty,Cell(yard.cell.0));
    }
    f
}
