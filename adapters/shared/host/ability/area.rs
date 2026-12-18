//! M18 bounded native profiles. Unknown geometry, custom Ares effects, partial
//! visibility queries or unavailable typed own intent do not authorize a fire.
use super::*;
use super::super::front;
use skylyn::ra2::runtime::{ability::area as ar,theater::Core};
use ar::{Arrival,Class,CoreHealth,Position,Profile,Proof,Row,Sample,Side,WatchRequest};
use std::collections::{BTreeMap,BTreeSet};
use vera20k_sdk::{Layer,Relation};
use aux_production::{flag,integer};

fn empty(n:&str,keys:&[&str])->bool{keys.iter().all(|k|rule(n,k).is_some_and(|v|v.is_empty()))}
fn bounded(n:&str,key:&str,default:i32,min:i32,max:i32)->Option<i32>{
    integer(n,key,default).filter(|x|(min..=max).contains(x))
}
fn warhead(n:&str)->Option<u16>{
    let ty=TypeRef::new(NameKind::Warhead,client::lookup(NameKind::Warhead,n).ok()?);
    // SDK CellSpread is truncated leptons. Round up and allow one extra cell
    // in the profile; reject effect-altering extension keys we don't model.
    if !empty(n,&["DetonateOnAllMapObjects","DetonateOnAllMapObjects.Full","SplashList","Crit.Chance","AttachEffect.Types"])
        ||flag(n,"Temporal",false)?||flag(n,"MindControl",false)?{return None;}
    let v=client::get(ty,Prop::CellSpread).ok()?;
    if !(0..=18*256).contains(&v){return None;}
    u16::try_from((v+255)/256).ok()
}
pub(super) fn profile(ty:i64)->Option<(String,Profile)>{
    let n=super::name(ty)?;
    let kind=match rule(&n,"Type")?.to_ascii_lowercase().as_str(){
        "multimissile"=>Kind::Missile,"lightningstorm"=>Kind::Storm,"geneticconverter"=>Kind::Mutator,
        "psychicdominator"=>Kind::Dominator,"ironcurtain"=>Kind::Curtain,"forceshield"=>Kind::Shield,
        "psychicreveal"=>Kind::Reveal,"unitdelivery"=>Kind::Delivery,_=>return None,
    };
    for k in ["UseWeeds","UseWeed","ManualControl","UseChargeDrain","PreClick","PostClick","SW.AutoFire","SW.UseAITargeting","SW.VirtualCharge"]{
        if flag(&n,k,false)?{return None;}
    }
    if !empty(&n,&["SW.Range","SW.Warhead","SW.Damage","SW.PostDependent","SW.AffectsHouse","SW.AffectsTarget",
        "SW.Next","SW.Next.RealLaunch","SW.Next.RandomWeights","SW.ChargeToDrainRatio"]){return None;}
    let debit=i64::from(bounded(&n,"Money.Amount",0,-10_000,0)?).checked_neg()?;
    if kind!=Kind::Delivery&&!empty(&n,&["SW.Deferment"]){return None;}
    let mut p=Profile{kind,reach:1,guard:1,hold:0,damage:0,debit,payload:vec![]};
    match kind{
        Kind::Missile=>{
            if !rule(&n,"Nuke.Payload").is_some_and(|x|x.is_empty()||x.eq_ignore_ascii_case("NukePayload"))
                ||!empty(&n,&["Nuke.TakeOff","Nuke.SiloLaunch"]){return None;}
            let w=aux_production::weapon("NukePayload")?;
            p.damage=client::get(w,Prop::Damage).ok()?;
            p.reach=warhead(&rule("NukePayload","Warhead")?)?.saturating_add(1);
            let rad=bounded("NukePayload","RadLevel",0,0,3000)?;
            if !rule("NukePayload","RadType").is_some_and(|v|v.is_empty()||v.eq_ignore_ascii_case("Radiation")){return None;}
            let multiple=bounded("Radiation","RadDurationMultiple",1,1,3000)?;
            let lifetime=rad.checked_mul(multiple)?;
            if lifetime>3000{return None;}
            p.hold=u64::try_from((lifetime+600).max(1800)).ok()?;
        }
        Kind::Storm=>{
            if !empty(&n,&["Lightning.Duration","Lightning.ScatterCount","Lightning.HitDelay","Lightning.ScatterDelay",
                "Lightning.Clouds","Lightning.Bolts","Lightning.IgnoreLightningRod","Lightning.Separation"])
                ||bounded("General","LightningStormMaxConcurrent",1,1,1)?!=1{return None;}
            let scatter=bounded("General","LightningCellSpread",10,0,24)?;
            let duration=bounded("General","LightningStormDuration",900,1,2500)?;
            let delay=bounded("General","LightningDeferment",250,0,800)?;
            p.damage=i64::from(bounded("General","LightningDamage",200,1,50_000)?);
            p.reach=warhead(&rule("General","LightningWarhead")?)?.saturating_add(u16::try_from((scatter+1)/2).ok()?).saturating_add(1);
            p.hold=u64::try_from(duration+delay+300).ok()?.min(3600);
        }
        Kind::Mutator=>{
            if !empty(&n,&["Mutate.Explosion","Mutate.IgnoreCyborg","Mutate.IgnoreNotHuman","Mutate.KillNatural"]){return None;}
            let explosion=flag("General","MutateExplosion",false)?;
            let spread=warhead(&rule("SpecialWeapons",if explosion{"MutateExplosionWarhead"}else{"MutateWarhead"})?)?;
            p.reach=if explosion{spread.max(1).saturating_add(1)}else{1};
            p.damage=if explosion{10_000}else{1};p.hold=300;
        }
        Kind::Dominator=>{
            if !empty(&n,&["Dominator.Capture","Dominator.PermanentCapture","Dominator.CaptureMindControlled",
                "Dominator.CapturePermaMindControlled","Dominator.CaptureImmuneToPsionics","Dominator.FireAtPercentage"]){return None;}
            p.damage=i64::from(bounded("General","DominatorDamage",50,1,50_000)?);
            p.reach=warhead(&rule("General","DominatorWarhead")?)?.max(u16::try_from(bounded("General","DominatorCaptureRange",2,1,10)?).ok()?).saturating_add(1);
            p.hold=900;
        }
        Kind::Curtain=>{
            bounded("CombatDamage","IronCurtainDuration",0,1,3600)?;
            if !empty(&n,&["Protect.Duration","Protect.PowerOutage"]){return None;}
            p.reach=1;p.guard=2;
        }
        Kind::Shield=>{
            bounded("General","ForceShieldDuration",400,1,3600)?;
            bounded("General","ForceShieldBlackoutDuration",800,1,3600)?;
            if !empty(&n,&["Protect.Duration","Protect.PowerOutage"]){return None;}
            p.reach=u16::try_from(bounded("General","ForceShieldRadius",10,1,16)?).ok()?;p.guard=p.reach;
        }
        Kind::Reveal=>{
            p.reach=u16::try_from(bounded("General","PsychicRevealRadius",3,1,10)?).ok()?;p.guard=p.reach;
        }
        Kind::Delivery=>{
            bounded(&n,"SW.Deferment",20,0,120)?;
            if !rule(&n,"Deliver.Owner").is_some_and(|v|v.is_empty()||v.eq_ignore_ascii_case("Invoker"))
                ||!flag(&n,"Deliver.BaseNormal",true)?{return None;}
            let list=rule(&n,"Deliver.Types")?;
            let mut counts=BTreeMap::<i64,u8>::new();let mut total=0;
            for name in list.split(',').map(str::trim){
                total+=1;if name.is_empty()||total>3{return None;}
                let t=TypeRef::new(NameKind::TechnoType,client::lookup(NameKind::TechnoType,name).ok()?);
                if !matches!(class(t.0)?,Class::Vehicle|Class::Infantry)||!ordinary_ground(t.0)?
                    ||client::get(t,Prop::Cost).ok()?<=0||client::get(t,Prop::Passengers)!=Ok(0){return None;}
                *counts.entry(t.0).or_default()+=1;
            }
            p.payload=counts.into_iter().collect();p.guard=8;
        }
        _=>return None,
    }
    if kind.destructive(){p.guard=p.reach.saturating_add(5);}
    p.valid().then_some((n,p))
}
fn class(ty:i64)->Option<Class>{
    Some(match client::get(TypeRef(ty),Prop::Category).ok()?{
        x if x==Category::Building as i64=>Class::Building,
        x if x==Category::Vehicle as i64=>Class::Vehicle,
        x if x==Category::Infantry as i64=>Class::Infantry,
        x if x==Category::Aircraft as i64=>Class::Aircraft,_=>Class::Other,
    })
}
fn ordinary_ground(ty:i64)->Option<bool>{
    let n=aux_production::name(ty)?;
    if front::ground(TypeRef(ty)).is_none(){return Some(false);}
    for k in ["Naval","Underwater","JumpJet","BalloonHover","Harvester","ResourceGatherer","Slaved","Spawned","Suicide","C4","Engineer","Infiltrate"]{
        if flag(&n,k,false)?{return Some(false);}
    }
    Some(empty(&n,&["DeploysInto","Spawns","Slaves","Parasite"]))
}
fn mech(u:Techno,ty:i64,grant:Delegation)->bool{
    let Some(n)=aux_production::name(ty)else{return false;};
    class(ty)==Some(Class::Vehicle)&&ordinary_ground(ty)==Some(true)
        &&flag(&n,"Organic",false)==Some(false)&&empty(&n,&["IronCurtain.Effect","IronCurtain.Modifier"])
        &&!rule(&n,"Primary").is_none_or(|v|v.is_empty()||v.eq_ignore_ascii_case("none"))
        &&client::get(u,Prop::PassengerCount)==Ok(0)&&client::get(u,Prop::Transport)==Ok(NO_HANDLE)
        &&client::get(u,Prop::Parasite)==Ok(NO_HANDLE)&&client::get(u,Prop::OnBridge)==Ok(0)
        &&client::get(u,Prop::Deployed)==Ok(0)&&unselected(u)&&grant.allows_entity(Domain::Forces,grouped(u))
        &&client::get(u,Prop::Layer).is_ok_and(|l|l==Layer::Ground as i64||l==Layer::Surface as i64)
}
fn pos(raw:i64)->Option<Post>{
    let c=Cell(raw);
    (raw!=NO_HANDLE&&Cell::at(c.x(),c.y()).0==raw).then(||mobility::post(c))
}
fn position(me:House,id:ActorId,ty:i64)->Option<Position>{
    let u=Techno(id.native);
    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(ty)
        ||client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::Health).ok()?<=0{return None;}
    let at=pos(client::get(u,Prop::Cell).ok()?)?;
    let cat=class(ty)?;
    if cat==Class::Other{return None;}
    let target=client::get(u,Prop::Target).ok()?;
    let destination=if cat==Class::Building{0}else{client::get(u,Prop::Destination).ok()?};
    Some(Position{id,ty,at,target,target_cell:pos(target),destination,destination_cell:pos(destination)})
}
fn positions(me:House,own:&[(ActorId,i64)],floor:i32)->Option<Vec<Position>>{
    if own.len()>384{return None;}
    let mut out=Vec::with_capacity(own.len());
    for &(id,ty) in own{if client::budget_left()<floor{return None;}out.push(position(me,id,ty)?);}
    Some(out)
}
fn row(me:House,grant:Delegation,raw:i64,own:Option<ActorId>,blocked:&BTreeSet<i64>)->Option<Row>{
    let u=Techno(raw);
    if client::get(u,Prop::OnMap)!=Ok(1){return None;}
    let owner=client::get(u,Prop::Owner).ok()?;
    let side=if owner==me.0{if own.is_none(){return None;}Side::Own}else{
        if own.is_some()||client::get(u,Prop::Visible)!=Ok(1){return None;}
        match client::get(u,Prop::Relation).ok()?{
            x if x==Relation::Enemy as i64=>Side::Enemy,
            x if x==Relation::Ally as i64||x==Relation::Neutral as i64=>Side::Other,_=>return None,
        }
    };
    let ty=client::get(u,Prop::Type).ok()?;let class=class(ty)?;
    if class==Class::Other{return None;}
    let at=pos(client::get(u,Prop::Cell).ok()?)?;
    let hp=client::get(u,Prop::Health).ok()?;let strength=client::get(TypeRef(ty),Prop::Strength).ok()?;
    let cost=client::get(TypeRef(ty),Prop::Cost).ok()?;
    if hp<=0||strength<=0||cost<0{return None;}
    let n=aux_production::name(ty)?;
    let immune=flag(&n,"Immune",false)?;
    let valuable=class==Class::Building&&(matches!(classify(TypeRef(ty)),Some(Role::Yard|Role::Building(_)))
        ||["Factory","SuperWeapon","SuperWeapon2"].iter().any(|k|rule(&n,k).is_some_and(|v|!v.is_empty()&&!v.eq_ignore_ascii_case("none"))));
    let mech=side==Side::Own&&class==Class::Vehicle&&!blocked.contains(&raw)&&mech(u,ty,grant);
    let attacking=mech&&client::get(u,Prop::Mission).is_ok_and(|v|v==Mission::Attack as i64||v==Mission::AttackMove as i64);
    Some(Row{raw,ty,at,side,class,own,hp,strength,cost,valuable,immune,mech,attacking})
}
fn visible_rows(me:House,grant:Delegation,own:&[Position],p:Post,profile:&Profile,blocked:&BTreeSet<i64>)->Option<Vec<Row>>{
    if client::budget_left()<FIND_RESERVE+30_000{return None;}
    // Chebyshev exclusion + building anchors. Find.near takes leptons;
    // the circumscribed query is broader than the policy's square.
    let radius=profile.guard.saturating_add(4);
    let list=pages::<32>(Find::objects().seen_by(me).where_prop(Prop::Visible,Op::Eq,1)
        .where_prop(Prop::OnMap,Op::Eq,1).near(Cell(p.cell.0),i32::from(radius+1)*512),4).complete().ok()?;
    let mut out=Vec::new();let known:BTreeMap<_,_>=own.iter().map(|r|(r.id.native,r)).collect();
    for o in own.iter().filter(|o|m::distance(o.at,p)<=radius){
        if client::budget_left()<FLOOR{return None;}
        out.push(row(me,grant,o.id.native,Some(o.id),blocked)?);
    }
    for raw in list{
        if client::budget_left()<FLOOR{return None;}
        if known.contains_key(&raw){continue;}
        let u=Techno(raw);
        if client::get(u,Prop::Health).ok()?<=0{continue;}
        let at=pos(client::get(u,Prop::Cell).ok()?)?;
        if m::distance(at,p)>radius{continue;}
        out.push(row(me,grant,raw,None,blocked)?);
    }
    (out.len()<=128).then_some(out)
}
pub(super) fn unseen(p:Post,reach:u16)->Vec<Post>{
    let mut out=Vec::new();
    for d in 1..=i32::from(reach){
        for dx in -d..=d{
            let dy=d-dx.abs();
            for y in [dy,-dy]{
                if client::budget_left()<FLOOR||out.len()>=8{return out;}
                if let Some(q)=offset(p,dx,y).filter(|q|!out.contains(q)){
                    if client::get(Cell(q.cell.0),Prop::Revealed)==Ok(0){out.push(q);}
                }
            }
        }
    }
    out
}
fn clear_3x3(p:Post)->bool{
    (-1..=1).all(|dx|(-1..=1).all(|dy|offset(p,dx,dy).is_some_and(|q|
        client::get(Cell(q.cell.0),Prop::Revealed)==Ok(1)&&client::get(Cell(q.cell.0),Prop::BridgeDeck)==Ok(0))))
}
fn delivery_apron(p:Post,profile:&Profile)->bool{
    apron(p)&&profile.payload.iter().all(|&(ty,_)|front::ground(TypeRef(ty)).is_some_and(|(zone,pass)|{
        let z=client::get(Cell(p.cell.0),zone).ok();
        z.is_some_and(|v|v>0)&&(-1..=1).all(|dx|(-1..=1).all(|dy|offset(p,dx,dy).is_some_and(|q|
            client::get(Cell(q.cell.0),zone).ok()==z&&client::get(Cell(q.cell.0),pass)==Ok(1))))
    }))
}
fn terrain(p:Post,profile:&Profile)->(bool,bool){
    let shown=client::get(Cell(p.cell.0),Prop::Revealed)==Ok(1);
    match profile.kind{
        Kind::Curtain=>{let b=clear_3x3(p);(b,b)}
        Kind::Delivery=>(delivery_apron(p,profile),false),
        _=>(shown,false),
    }
}
fn storm_clear()->bool{client::get(Global,Prop::IonStormActive)==Ok(0)}
pub(super) fn health(me:House,t:&Theater)->Vec<CoreHealth>{
    t.cores.iter().take(32).filter_map(|c|{
        if client::budget_left()<FLOOR{return None;}
        let u=Techno(c.id.native);
        if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(c.ty)
            ||client::get(u,Prop::OnMap)!=Ok(1)||client::get(u,Prop::Cell)!=Ok(c.at.cell.0){return None;}
        let hp=client::get(u,Prop::Health).ok()?;let strength=client::get(TypeRef(c.ty),Prop::Strength).ok()?;
        (hp>0&&strength>0&&hp<=strength).then_some(CoreHealth{raw:u.0,ty:c.ty,at:c.at,hp,strength})
    }).collect()
}
pub(super) fn samples(me:House,own:&[(ActorId,i64)],t:Option<&Theater>,watches:&[WatchRequest],now:u64)->Vec<Sample>{
    let mut out=Vec::new();
    for w in watches.iter().take(5){
        if client::budget_left()<FLOOR{return out;}
        let mut s=Sample{sent:w.sent,at:now,..Default::default()};
        if matches!(w.kind,Kind::Recon|Kind::Reveal){
            s.visible_cells=w.cells.iter().copied().filter(|p|client::get(Cell(p.cell.0),Prop::Revealed)==Ok(1)).collect();
        }else if matches!(w.kind,Kind::Delivery|Kind::Paradrop){
            if own.len()<=384{
                let mut ok=true;
                for &(id,ty) in own{
                    if client::budget_left()<FLOOR{ok=false;break;}
                    if w.kind==Kind::Delivery&&!w.payload.iter().any(|p|p.0==ty){continue;}
                    let Some(class)=class(ty)else{ok=false;break;};
                    if w.kind==Kind::Paradrop&&class!=Class::Infantry{continue;}
                    let u=Techno(id.native);
                    if client::get(u,Prop::Owner)!=Ok(me.0)||client::get(u,Prop::Type)!=Ok(ty)
                        ||client::get(u,Prop::OnMap)!=Ok(1){ok=false;break;}
                    let Some(at)=client::get(u,Prop::Cell).ok().and_then(pos)else{ok=false;break;};
                    if m::distance(at,w.center)<=8{s.arrivals.push(Arrival{raw:u.0,ty,at,class});}
                }
                s.arrivals_complete=ok;
            }
        }else if w.kind.destructive(){
            if let Some(t)=t.filter(|t|t.at==now&&t.contacts_complete){s.contacts=t.contacts.clone();}
            if w.kind==Kind::Storm{s.storm_active=client::get(Global,Prop::IonStormActive).ok().and_then(|v|match v{0=>Some(false),1=>Some(true),_=>None});}
        }
        out.push(s);
    }
    out
}

pub(super) fn candidate(me:House,grant:Delegation,t:&Theater,own:&[(ActorId,i64)],blocked:&BTreeSet<i64>,
    health:&[CoreHealth],provider:&Asset,c:Charge,p:Profile,now:u64)->Option<(i64,Quote,Proof)>{
    let core=t.defense().and_then(|f|f.threatened).or_else(||t.cores.iter().copied().find(|c|c.important()))?;
    let mut contacts=t.contacts.clone();
    if contacts.is_empty(){return None;}
    let mut pairs=Vec::new();
    if p.kind.destructive(){
        contacts.sort_by_key(|c|(!c.building,std::cmp::Reverse(c.hp),c.id));
        if p.kind==Kind::Mutator{contacts.retain(|c|class(c.ty)==Some(Class::Infantry));}
        if matches!(p.kind,Kind::Missile|Kind::Storm){contacts.retain(|c|c.building);}
        pairs.extend(contacts.iter().take(3).map(|c|(*c,c.at)));
    }else if p.kind==Kind::Curtain{
        for v in t.fighters.iter().filter(|v|v.attacking&&v.domain==m::TargetDomain::Land&&class(v.ty)==Some(Class::Vehicle)).take(4){
            if let Some(&c)=contacts.iter().filter(|c|m::distance(c.at,v.at)<=8).min_by_key(|c|m::distance(c.at,v.at)){pairs.push((c,v.at));}
        }
    }else if p.kind==Kind::Shield{
        let f=t.defense()?;let threatened=f.threatened?;
        if health.iter().any(|h|h.raw==threatened.id.native&&h.ty==threatened.ty&&h.hp.saturating_mul(5)<=h.strength){pairs.push((f.target,threatened.at));}
    }else if p.kind==Kind::Delivery{
        let f=t.defense()?;
        for (dx,dy) in [(-8,0),(8,0),(0,-8),(0,8),(-8,-8),(-8,8),(8,-8),(8,8)]{
            if let Some(target)=offset(core.at,dx,dy).filter(|p|contacts.iter().all(|c|m::distance(c.at,*p)>8)&&apron(*p)){pairs.push((f.target,target));}
            if pairs.len()>=2||client::budget_left()<FLOOR{break;}
        }
    }else if p.kind==Kind::Reveal{
        contacts.sort_by_key(|c|m::distance(c.at,core.at));
        pairs.extend(contacts.iter().filter(|c|m::distance(c.at,core.at)<=32).take(3).map(|c|(*c,c.at)));
    }
    if pairs.is_empty(){return None;}
    let own=positions(me,own,FLOOR)?;
    let mut best=None;
    for (threat,target) in pairs{
        if client::budget_left()<FIND_RESERVE+30_000{break;}
        let (apron,all_visible)=terrain(target,&p);
        if !apron{continue;}
        let unseen=if p.kind==Kind::Reveal{unseen(target,p.reach)}else{vec![]};
        if p.kind==Kind::Reveal&&unseen.is_empty(){continue;}
        let Some(rows)=visible_rows(me,grant,&own,target,&p,blocked)else{continue;};
        let proof=Proof{at:now,center:target,profile:p.clone(),own:own.clone(),rows,visible_complete:true,
            apron,all_visible,unseen,storm_clear:p.kind!=Kind::Storm||storm_clear()};
        let q=Quote{kind:p.kind,at:now,provider:provider.id,provider_ty:provider.ty,raw:c.raw,ty:c.ty,
            type_id:TypeRef(c.ty).id(),core,threat,target};
        let Some(score)=proof.score(q,t,blocked)else{continue;};
        if best.as_ref().is_none_or(|(s,_,_)|score>*s){best=Some((score,q,proof));}
    }
    best
}
pub(super) fn admit(me:House,grant:Delegation,q:Quote,f:&Frame,t:&Theater,blocked:&BTreeSet<i64>)->bool{
    let Some((n,p))=profile(q.ty)else{return false;};
    let Some(proof)=f.proof.as_ref().filter(|w|w.profile==p&&w.at==q.at&&w.center==q.target&&w.visible_complete)else{return false;};
    if !provider(me,grant,q.provider.native,q.provider_ty,&n)||!t.contacts.contains(&q.threat)
        ||proof.score(q,t,blocked).is_none(){return false;}
    let (apron,all_visible)=terrain(q.target,&p);
    if !apron||apron!=proof.apron||all_visible!=proof.all_visible
        ||p.kind==Kind::Storm&&!storm_clear()
        ||p.kind==Kind::Reveal&&proof.unseen.iter().any(|v|client::get(Cell(v.cell.0),Prop::Revealed)!=Ok(0)){return false;}
    // Same callback complete query was already made. Re-read each typed own
    // intent and each positive visible local row before actual send.
    for o in &proof.own{
        if client::budget_left()<MIN_BUDGET||position(me,o.id,o.ty)!=Some(*o){return false;}
    }
    for r in &proof.rows{
        if client::budget_left()<MIN_BUDGET||row(me,grant,r.raw,r.own,blocked)!=Some(*r){return false;}
    }
    true
}
