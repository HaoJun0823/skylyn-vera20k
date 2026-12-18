//! Native air stock, maritime contact, rule/zone and shipyard projection.
//! A missing rule or incomplete scan never supplies a positive purchase fact.
use super::*;
use skylyn::ra2::{
    census::price_tier,
    l0::{combat::{weapon_match,TargetFacts,WeaponEffect,WeaponFacts,WeaponMatch},
        facility_policy::{self,FactoryCandidate,FactoryDomain},
        naval_purchase as sea,plan_policy::BuildPlanItem as Item},
    runtime::aux_production::{AirCandidate,AirFrame,Contact,Frame,SeaFrame,YardQuote},
};
use std::collections::BTreeSet;

thread_local! {
    static SEA_FLAGS:std::cell::RefCell<BTreeMap<i64,bool>>=Default::default();
    // A complete enumeration may be reused across adjacent budget phases;
    // final Port buildability/cost is still re-read before every send.
    static AIR_TYPES:std::cell::RefCell<Option<(i64,u64,Vec<(ActorId,i64)>,Vec<i64>)>>=Default::default();
}
pub(super) fn invalidate(){SEA_FLAGS.with(|c|c.borrow_mut().clear());AIR_TYPES.with(|c|*c.borrow_mut()=None);}
pub(super) fn name(t:i64)->Option<String>{
    let mut b=[0;128];
    Some(client::name_of(NameKind::TechnoType,TypeRef(t).id(),&mut b).ok()?.to_owned())
}
pub(super) fn flag(s:&str,k:&str,default:bool)->Option<bool>{
    match rule(s,k)?.to_ascii_lowercase().as_str(){
        ""=>Some(default),"yes"|"true"|"1"=>Some(true),"no"|"false"|"0"=>Some(false),_=>None
    }
}
pub(super) fn integer(s:&str,k:&str,default:i32)->Option<i32>{
    let v=rule(s,k)?; if v.is_empty(){Some(default)}else{v.parse().ok()}
}
fn tokens(s:&str)->Vec<String>{s.split(',').map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect()}
fn country(me:House)->Option<String>{
    let raw=client::get(me,Prop::Country).ok()?;
    let mut b=[0;128];
    Some(client::name_of(NameKind::Country,TypeRef(raw).id(),&mut b).ok()?.to_owned())
}
pub(super) fn sea_type(ty:i64)->Option<bool>{
    if let Some(v)=SEA_FLAGS.with(|c|c.borrow().get(&ty).copied()){return Some(v);}
    let n=name(ty)?;
    let v=flag(&n,"Naval",false)?||flag(&n,"Underwater",false)?;
    SEA_FLAGS.with(|c|{let mut c=c.borrow_mut();if c.len()<1024{c.insert(ty,v);}});
    Some(v)
}
pub(super) fn contact(u:Techno,ty:i64,now:u64)->Option<Contact>{
    let c=Cell(client::get(u,Prop::Cell).ok()?);
    let hp=u64::try_from(client::get(u,Prop::Health).ok()?).ok()?;
    if c.0==NO_HANDLE||hp==0{return None;}
    let (water_zone,waterbeach_zone)=if direct_water(c){
        (client::get(c,Prop::Zone_Water).ok().filter(|&z|z>0),
         client::get(c,Prop::Zone_WaterBeach).ok().filter(|&z|z>0))
    }else{(None,None)};
    Some(Contact{id:u.0,ty,cell:CellKey(c.0),xy:(c.x(),c.y()),hp,seen:now,water_zone,waterbeach_zone})
}
fn weapon_name(n:&str,slot:usize)->Option<String>{
    let turret=integer(n,"TurretCount",0)?;
    if turret>0{rule(n,&format!("Weapon{}",slot+1))}
    else {rule(n,if slot==0{"Primary"}else{"Secondary"})}
}
pub(super) fn naval_slot(n:&str,target:&str)->Option<Option<usize>>{
    Some(sea::naval_slot(integer(n,"NavalTargeting",0)?,flag(target,"Underwater",false)?,
        flag(target,"Organic",false)?,flag(target,"Unnatural",false)?,
        rule(target,"SpeedType")?.eq_ignore_ascii_case("Hover")))
}
pub(super) fn weapon(name:&str)->Option<TypeRef>{
    Some(TypeRef::new(NameKind::Weapon,client::lookup(NameKind::Weapon,name).ok()?))
}
pub(super) fn direct_match(n:&str,target:i64,airborne:bool)->Option<WeaponMatch>{
    if n.is_empty(){return Some(WeaponMatch::Incompatible);}
    if flag(n,"NeverUse",false)?{return Some(WeaponMatch::Incompatible);}
    if flag(n,"Spawner",false)?||flag(n,"Suicide",false)?||flag(n,"AreaFire",false)?{return None;}
    let w=weapon(n)?;
    let wh=rule(n,"Warhead")?;
    if wh.is_empty(){return None;}
    for key in ["MindControl","Temporal","IsLocomotor","Parasite","IvanBomb","BombDisarm"]{
        if flag(&wh,key,false)?{return None;}
    }
    let projectile=rule(n,"Projectile")?;
    if projectile.is_empty(){return None;}
    let target_name=name(target)?;
    let armour=usize::try_from(client::get(TypeRef(target),Prop::Armor).ok()?).ok()?;
    const ARMOURS:[&str;11]=["none","flak","plate","light","medium","heavy","wood","steel","concrete","special_1","special_2"];
    let armor_name=*ARMOURS.get(armour)?;
    // Retail explicit Verses only. Ares overrides are not flattened to a
    // guessed multiplier or guessed permission.
    let key=format!("Versus.{armor_name}");
    if !rule(&wh,&key)?.is_empty()||!rule(&wh,&format!("{key}.ForceFire"))?.is_empty(){return None;}
    let raw=rule(&wh,"Verses")?;
    let values:Vec<_>=raw.split(',').collect();
    if values.len()!=11{return None;}
    let ratio=values[armour].trim().strip_suffix('%')?.trim().parse::<f64>().ok()?/100.0;
    if !ratio.is_finite(){return None;}
    let get=|p|i32::try_from(client::get(w,p).ok()?).ok();
    let result=weapon_match(&WeaponFacts {
        effect:WeaponEffect::Direct,aa:Some(flag(&projectile,"AA",false)?),
        ag:Some(flag(&projectile,"AG",true)?),damage:get(Prop::Damage),burst:get(Prop::Burst),
        rof:get(Prop::ROF),range_leptons:get(Prop::Range),minimum_range_leptons:get(Prop::MinimumRange),
        armor_multiplier:Some(ratio),armor_allows_fire:Some(ratio!=0.0),
    },TargetFacts{airborne:Some(airborne),immune:Some(flag(&target_name,"Immune",false)?)});
    Some(result)
}
fn direct(n:&str,target:i64)->Option<u64>{
    match direct_match(n,target,false)?{WeaponMatch::Direct(f)=>Some(f.output90_milli),WeaponMatch::Incompatible=>Some(0),_=>None}
}
fn sea_fire(attacker:i64,target:i64)->Option<u64>{
    let n=name(attacker)?;let t=name(target)?;
    let Some(slot)=naval_slot(&n,&t)? else{return Some(0);};
    if flag(&n,"Gunner",false)?&&slot!=0{return Some(0);}
    let gun=weapon_name(&n,slot)?;
    if gun.is_empty(){return Some(0);}
    if flag(&gun,"NeverUse",false)?{return Some(0);}
    if flag(&gun,"Spawner",false)?{
        let child=rule(&n,"Spawns")?;
        if child.is_empty()||flag(&child,"MissileSpawn",false)? {return None;}
        let Some(child_slot)=naval_slot(&child,&t)? else{return Some(0);};
        let child_gun=weapon_name(&child,child_slot)?;
        let output=direct(&child_gun,target)?;
        return Some(if output==0{0}else{(output/4).max(1)});
    }
    direct(&gun,target)
}
// Direct get has NO viewpoint in the native ABI. Only own or just
// visibly observed location may use this terrain query; producer entries
// come from Find with explicit seen_by and Revealed.
fn direct_water(c:Cell)->bool{
    client::get(c,Prop::Passable_Float)==Ok(1)&&client::get(c,Prop::BridgeDeck)==Ok(0)
}
fn entries(me:House,base:Cell)->Vec<CellKey>{
    if client::budget_left()<FIND_RESERVE.saturating_add(100_000){return Vec::new();}
    let mut q=Find::cells().near(base,12*256).seen_by(me)
        .where_prop(Prop::Revealed,Op::Eq,1).where_prop(Prop::Passable_Float,Op::Eq,1)
        .where_prop(Prop::BridgeDeck,Op::Eq,0);
    let mut page=[NO_HANDLE;64];
    let Ok((n,_))=read_page(&mut q,&mut page,0)else{return Vec::new();};
    let mut out=BTreeSet::new();
    for &raw in page.get(..n).unwrap_or(&[]){
        if raw==NO_HANDLE{continue;}
        let c=Cell(raw);
        let dx=c.x().abs_diff(base.x());let dy=c.y().abs_diff(base.y());
        let r=dx.max(dy);
        if [0u16,2,4,6,8].contains(&r)&&(dx==0||dy==0||dx==dy){out.insert(raw);}
    }
    out.into_iter().map(CellKey).collect()
}
fn zone(ty:i64)->Option<Prop>{
    let n=name(ty)?;
    match rule(&n,"MovementZone")?.to_ascii_lowercase().as_str(){
        "water"=>Some(Prop::Zone_Water),"waterbeach"=>Some(Prop::Zone_WaterBeach),
        "amphibious"=>Some(Prop::Zone_Amphibious),"amphibiouscrusher"=>Some(Prop::Zone_AmphibiousCrusher),
        "amphibiousdestroyer"=>Some(Prop::Zone_AmphibiousDestroyer),
        "normal"=>Some(Prop::Zone_Normal),"crusher"=>Some(Prop::Zone_Crusher),
        "destroyer"=>Some(Prop::Zone_Destroyer),_=>None
    }
}
fn connected(from:&[CellKey],to:Contact,z:Prop)->bool{
    // Memory keeps the witnessed zone at the contact's last visible cell,
    // never a fresh read of a hidden object or hidden map location.
    let id=if z==Prop::Zone_Water{to.water_zone}
        else if z==Prop::Zone_WaterBeach{to.waterbeach_zone}else{None};
    id.is_some_and(|id|id>0&&from.iter().any(|c|client::get(Cell(c.0),z)==Ok(id)))
}
fn answer(ty:i64,from:&[CellKey],at:Contact,target:sea::Target)->Option<sea::Capacity>{
    let z=zone(ty)?;
    if !connected(from,at,z){return Some(Default::default());}
    let n=name(ty)?;
    let output=sea_fire(ty,target.ty)?;
    Some(sea::Capacity{connected:true,output90_milli:output,detector:integer(&n,"SensorsSight",0)?>0})
}
fn groups(contacts:&[Contact],now:u64)->Option<Vec<(sea::Target,Contact)>>{
    let mut g:BTreeMap<(i64,(u16,u16)),(sea::Target,Contact)>=BTreeMap::new();
    for c in contacts{
        if c.seen>now||now-c.seen>5400||c.hp==0{continue;}
        let key=(c.ty,(c.xy.0/24,c.xy.1/24));
        if let Some((t,at))=g.get_mut(&key){
            t.hp=t.hp.saturating_add(c.hp);t.count+=1;t.recent|=now-c.seen<=600;
            // Conservatively refuse a district whose witnessed water
            // components differ. The original native grouping is geometric,
            // but the SDK projection cannot connect the entire group.
            if at.water_zone!=c.water_zone||at.waterbeach_zone!=c.waterbeach_zone{return None;}
        }else{
            let n=name(c.ty)?;
            g.insert(key,(sea::Target{ty:c.ty,district:key.1,hp:c.hp,count:1,
                underwater:flag(&n,"Underwater",false)?,sensed:None,recent:now-c.seen<=600},*c));
        }
    }
    if g.len()>8{return None;}
    Some(g.into_values().collect())
}
fn combat_air(ty:i64,n:&str)->Option<bool>{
    if flag(n,"Spawned",false)?||flag(n,"Suicide",false)?||flag(n,"Engineer",false)?
        ||flag(n,"Infiltrate",false)?||flag(n,"Harvester",false)?||flag(n,"ResourceGatherer",false)?
        ||flag(n,"C4",false)?||!rule(n,"DeploysInto")?.is_empty(){return Some(false);}
    if client::get(TypeRef(ty),Prop::Passengers).ok()?>=5&&!flag(n,"OpenTopped",false)? {return Some(false);}
    let gun=weapon_name(n,0)?;
    if gun.is_empty()||flag(&gun,"NeverUse",false)?||flag(&gun,"Suicide",false)?{return Some(false);}
    let w=weapon(&gun)?;
    Some(client::get(w,Prop::Damage).ok()?>0&&client::get(w,Prop::Range).ok()?>0&&client::get(w,Prop::ROF).ok()?>0)
}
fn heavy(ty:i64,n:&str)->Option<bool>{
    Some(flag(n,"BalloonHover",false)?&&!flag(n,"AirportBound",false)?
        &&client::get(TypeRef(ty),Prop::Strength).ok()?>=500)
}
fn signature(n:&str,country:Option<&str>)->Option<bool>{
    let Some(c)=country else{return Some(false);};
    Some(facility_policy::country_special_tokens(&tokens(&rule(n,"Owner")?),&tokens(&rule(n,"RequiredHouses")?),c))
}
fn air_frame(me:House,assets:&[Asset],auth:&Authority,line:Line,cash:i64)->Option<AirFrame>{
    let mut f=AirFrame::default();
    for a in assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Aircraft)&&auth.permits(a.id,Domain::Production)){
        let n=name(a.ty)?;
        f.pads=f.pads.saturating_add(integer(&n,"NumberOfDocks",1)?.max(0) as usize);
    }
    if !assets.iter().any(|a|a.ready&&a.role==Role::Building(Item::Aircraft)&&auth.permits(a.id,Domain::Production)){return None;}
    if client::budget_left()<FIND_RESERVE.saturating_add(100_000){return None;}
    let now=u64::try_from(client::frame()).ok()?;
    let fingerprint:Vec<_>=assets.iter().filter(|a|matches!(a.role,Role::Building(_)|Role::Yard))
        .map(|a|(a.id,a.ty)).collect();
    let mut types=AIR_TYPES.with(|c|c.borrow().as_ref().filter(|(house,at,fp,_)|
        *house==me.0&&now>=*at&&now-*at<=120&&fp==&fingerprint).map(|(_,_,_,v)|v.clone()));
    if line==Line::Empty&&cash>=500&&types.is_none(){
        if let Some(v)=collect(Find::types(TypeRef::any(NameKind::TechnoType)).seen_by(me)
            .where_prop(Prop::Category,Op::Eq,Category::Aircraft as i64).where_prop(Prop::Buildable,Op::Eq,1)){
            AIR_TYPES.with(|c|*c.borrow_mut()=Some((me.0,now,fingerprint,v.clone())));
            types=Some(v);
        }
    }
    if client::budget_left()<FIND_RESERVE.saturating_add(100_000){return None;}
    // The stock scan is independent of OnMap: a plane being serviced still
    // consumes stock. A partial page cannot authorize a new purchase.
    let own=collect(Find::objects().owned_by(me).where_prop(Prop::Category,Op::Eq,Category::Aircraft as i64)
        .where_prop(Prop::HealthPercent,Op::Gt,0))?;
    let c=country(me);
    let signature_country=c.as_deref().filter(|c|rule(c,"Side").is_some_and(|s|!s.eq_ignore_ascii_case("ThirdSide")&&!s.eq_ignore_ascii_case("Yuri")));
    let mut held=BTreeMap::<i64,usize>::new();
    for raw in own {
        if client::budget_left()<MIN_BUDGET{return None;}
        let u=Techno(raw);
        let ty=client::get(u,Prop::Type).ok()?;
        let n=name(ty)?;
        let bound=flag(&n,"AirportBound",false)?;
        if bound{f.stock+=1;}
        if heavy(ty,&n)?{f.heavy+=1;}
        if !combat_air(ty,&n)?{continue;}
        *held.entry(ty).or_default()+=1;f.pool+=1;
        f.signatures+=usize::from(signature(&n,signature_country)?);
        f.tiers[price_tier(i32::try_from(client::get(TypeRef(ty),Prop::Cost).ok()?).ok()?)]+=1;
        if bound{
            let ammo=client::get(u,Prop::Ammo).ok()?;
            let target=client::get(u,Prop::Target).ok()?;
            let mission=client::get(u,Prop::Mission).ok()?;
            let hp=client::get(u,Prop::HealthPercent).ok()?;
            let x=f.idle_by_type.entry(ty).or_default();x.0+=1;
            if ammo>0&&target==NO_HANDLE&&mission!=Mission::Enter as i64&&hp>=50{x.1+=1;}
        }
    }
    if line!=Line::Empty||cash<500{return Some(f);}
    let Some(types)=types else{return Some(f);};
    for ty in types{
        if client::budget_left()<MIN_BUDGET{return None;}
        let n=name(ty)?;
        if !combat_air(ty,&n)?{continue;}
        let cost=client::get(TypeRef(ty),Prop::Cost).ok()?;
        if cost<=0||cost>cash{continue;}
        let airport_bound=flag(&n,"AirportBound",false)?;
        if airport_bound&&f.stock>=f.pads{continue;}
        f.candidates.push(AirCandidate{ty,cost,owned:*held.get(&ty).unwrap_or(&0),airport_bound,
            heavy:heavy(ty,&n)?,signature:signature(&n,signature_country)?});
    }
    Some(f)
}
fn sea_frame(me:House,assets:&[Asset],auth:&Authority,rows:&[(i64,i64)],contacts:&[Contact],native_types:&[i64],now:u64,cash:i64)->Option<SeaFrame>{
    if contacts.is_empty()||native_types.is_empty()||client::budget_left()<FIND_RESERVE{return None;}
    let mut yards=assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Shipyard)&&auth.permits(a.id,Domain::Production));
    let yard=yards.next()?;
    // The SDK queue command does not pick a regional producer. When there
    // are multiple yards, we cannot prove the native chosen region here.
    if yards.next().is_some()||assets.iter().filter(|a|a.ready&&a.role==Role::Building(Item::Shipyard)).count()!=1{return None;}
    let groups=groups(contacts,now)?;
    if groups.is_empty(){return None;}
    let entry=entries(me,Cell(yard.cell.0));
    if entry.is_empty(){return None;}
    let mut f=SeaFrame{targets:groups.iter().map(|(t,_)|*t).collect(),..Default::default()};
    for &(raw,ty) in rows{
        if client::budget_left()<MIN_BUDGET{return None;}
        if client::get(TypeRef(ty),Prop::Category)!=Ok(Category::Vehicle as i64)||!sea_type(ty)?{continue;}
        let n=name(ty)?;
        if flag(&n,"Spawned",false)?||flag(&n,"Harvester",false)?{continue;}
        let u=Techno(raw);let c=Cell(client::get(u,Prop::Cell).ok()?);
        if c.0==NO_HANDLE||!direct_water(c){continue;}
        let hp=client::get(u,Prop::HealthPercent).ok()?.clamp(0,100) as u16*10;
        let target=client::get(u,Prop::Target).ok()?;
        let committed=contacts.iter().find(|x|x.id==target).map(|x|(x.ty,(x.xy.0/24,x.xy.1/24)));
        if target!=NO_HANDLE&&committed.is_none()&&client::get(u,Prop::CanFireAtTarget)==Ok(1){continue;}
        let mut answers=Vec::new();let mut distance=Vec::new();
        for (t,at) in &groups{
            // Unknown existing compatible output must not become zero and
            // create a false deficit; defer the procurement review.
            answers.push(answer(ty,&[CellKey(c.0)],*at,*t)?);
            let d=Cell(at.cell.0);distance.push(i32::from(c.x().abs_diff(d.x()).max(c.y().abs_diff(d.y()))));
        }
        f.hulls.push(sea::Hull{health_permille:hp,committed,answers,distance});
    }
    for &ty in native_types{
        if client::budget_left()<MIN_BUDGET{return None;}
        let n=name(ty)?;
        if !flag(&n,"Naval",false)?||flag(&n,"Spawned",false)?||flag(&n,"Harvester",false)?
            ||flag(&n,"Suicide",false)?||client::get(TypeRef(ty),Prop::Passengers).ok()?>0{continue;}
        let cost=client::get(TypeRef(ty),Prop::Cost).ok()?;
        if cost<=0||cost>cash{continue;}
        let Some(answers)=groups.iter().map(|(t,at)|answer(ty,&entry,*at,*t)).collect::<Option<Vec<_>>>()else{continue;};
        f.candidates.push(sea::Candidate{ty,cost,producer:yard.id.native,
            owned:rows.iter().filter(|(_,t)|*t==ty).count(),answers});
    }
    Some(f)
}
pub(super) fn yard_site(me:House,ty:i64,base:Cell,contacts:&[Contact])->Option<CellKey>{
    if client::budget_left()<FIND_RESERVE.saturating_add(100_000){return None;}
    let mut q=Find::cells().near(base,14*256).seen_by(me).of_type(TypeRef(ty))
        .where_prop(Prop::Placeable,Op::Eq,1);
    let mut page=[NO_HANDLE;32];let (n,_)=read_page(&mut q,&mut page,0).ok()?;
    let mut plots:Vec<_>=page.get(..n)?.iter().copied().filter(|&p|p!=NO_HANDLE).collect();
    plots.sort_by_key(|p|{let c=Cell(*p);(c.x().abs_diff(base.x()).max(c.y().abs_diff(base.y())),*p)});
    let targets=contacts;
    // Native legal coastal footprint plus a positive known water-component
    // witness. Do not infer that an unrelated lake can reach this contact.
    plots.into_iter().take(4).find(|&p|{
        if client::budget_left()<MIN_BUDGET{return false;}
        let entries=entries(me,Cell(p));
        targets.iter().any(|&at|connected(&entries,at,Prop::Zone_Water))
    }).map(CellKey)
}
fn yard_quote(me:House,assets:&[Asset],auth:&Authority,offers:&[Offer],contacts:&[Contact])->Option<YardQuote>{
    if !contacts.iter().any(|c|c.water_zone.is_some())||assets.iter().any(|a|a.role==Role::Building(Item::Shipyard)){return None;}
    let base=assets.iter().find(|a|a.ready&&a.role==Role::Yard&&auth.permits(a.id,Domain::Production))?;
    let named=tokens(&rule("AI","BuildNavalYard")?);
    let mut options:Vec<_>=offers.iter().copied().filter(|o|o.item==Item::Shipyard&&o.cost>0).collect();
    options.sort_by_key(|o|{let name=name(o.product);(name.as_ref().and_then(|n|named.iter().position(|v|v.eq_ignore_ascii_case(n))).unwrap_or(usize::MAX),o.product)});
    for offer in options.into_iter().take(2){
        if client::budget_left()<FIND_RESERVE.saturating_add(100_000){return None;}
        if let Some(site)=yard_site(me,offer.product,Cell(base.cell.0),contacts){
            let candidate=FactoryCandidate{type_id:offer.product,domain:FactoryDomain::NavalUnit,
                is_building:true,house_owns:true,already_owned:false,can_build:true,producer_available:true,
                naval_site_exists:true,available:true};
            if facility_policy::naval_factory(&[candidate])==Some(offer.product){return Some(YardQuote{offer,site});}
        }
    }
    None
}
pub(super) fn project(me:House,assets:&[Asset],auth:&Authority,rows:&[(i64,i64)],offers:&[Offer],
    contacts:&[Contact],native_types:&[i64],lines:AuxiliaryLines,line:Line,cash:i64,now:u64,build_frame:bool)->Frame{
    let mut f=Frame::default();
    if !build_frame{return f;}
    // Sea is first only when real contact evidence exists; air is sampled
    // on the ordinary construction callbacks. Low budget means no quote.
    if lines.naval==Line::Empty {f.sea=sea_frame(me,assets,auth,rows,contacts,native_types,now,cash);}
    if line==Line::Empty&&cash>=6000
        && assets.iter().filter(|a|a.role==Role::Building(Item::Refinery)&&a.ready).count()>=2
        && assets.iter().filter(|a|a.role==Role::Truck).count()>=2{
        f.shipyard=yard_quote(me,assets,auth,offers,contacts);
    }
    if client::budget_left()>=FIND_RESERVE.saturating_add(100_000){
        f.air=air_frame(me,assets,auth,lines.aircraft,cash);
    }
    f
}
