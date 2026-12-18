//! Optional legal, current direct-fire survey for the active reinforcement
//! policy. No hidden-unit reads, no command writer, and no simulated damage
//! credit for unsupported weapons/modes. Keep expensive work budget-bounded.
use super::*;
use super::aux_production::{direct_match, flag, integer, name, weapon};
use skylyn::ra2::{
    composition::{MatchupFrame, MatchupKind, MatchupRow, matchup_quality},
    l0::combat::WeaponMatch,
    runtime::reinforce::Roster,
};
use vera20k_sdk::{Layer, Relation};

const MAX_ROWS: usize = 8;
const RESERVE: i32 = FIND_RESERVE + 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Target { kind: MatchupKind, ty: i64, air: bool, reach: i32 }

thread_local! {
    static QUALITY: std::cell::RefCell<BTreeMap<(i64,Target),(u64,u64)>> = Default::default();
}
pub(super) fn invalidate() { QUALITY.with(|c|c.borrow_mut().clear()); }

fn cached_quality(now:u64,ty:i64,target:Target)->Option<u64> {
    let key=(ty,target);
    if let Some(q)=QUALITY.with(|c| c.borrow().get(&key).filter(|(at,_)|now>=*at && now-*at<360).map(|(_,q)|*q)) {
        return Some(q);
    }
    let q=quality(ty,target)?;
    QUALITY.with(|c| {let mut c=c.borrow_mut();if c.len()<4096||c.contains_key(&key){c.insert(key,(now,q));}});
    Some(q)
}

/// Plain type armament only: active gunner/deploy/occupant modes and custom
/// turret arrays require separate native facts. None never means unarmed.
fn guns(n: &str) -> Option<Vec<String>> {
    if flag(n,"Gunner",false)? || flag(n,"DeployFire",false)?
        || flag(n,"DeployToFire",false)? || integer(n,"TurretCount",0)? > 0 {
        return None;
    }
    Some([rule(n,"Primary")?,rule(n,"Secondary")?].into_iter()
        .filter(|w| !w.is_empty()).collect())
}

fn threat(u: Techno, ty: i64, category: i64, air: bool) -> Option<Target> {
    let n = name(ty)?;
    if flag(&n,"Naval",false)? || flag(&n,"Underwater",false)?
        || flag(&n,"Spawned",false)? || flag(&n,"Suicide",false)?
        || flag(&n,"Harvester",false)? || flag(&n,"ResourceGatherer",false)?
        || flag(&n,"Engineer",false)? || flag(&n,"Infiltrate",false)? { return None; }
    if category == Category::Building as i64 && (client::get(u,Prop::Online) != Ok(1)
        || client::get(u,Prop::UnderConstruction) != Ok(0)) { return None; }
    let mut reach = 0i32;
    let mut control = 0i32;
    for gun in guns(&n)? {
        if flag(&gun,"NeverUse",false)? { continue; }
        let w = weapon(&gun)?;
        let range = i32::try_from(client::get(w,Prop::Range).ok()?).ok()?.max(0).saturating_add(255)/256;
        let warhead = rule(&gun,"Warhead")?;
        if warhead.is_empty() { return None; }
        if flag(&warhead,"MindControl",false)? { control = control.max(range); }
        if client::get(w,Prop::Damage).ok()? > 0 || control > 0 { reach = reach.max(range); }
    }
    if reach <= 0 { return None; }
    let kind = if control > 0 { MatchupKind::Controller }
        else if air { MatchupKind::Air }
        else if category == Category::Building as i64 { MatchupKind::Battery }
        else if reach >= 7 { MatchupKind::Standoff }
        else if category == Category::Vehicle as i64 { MatchupKind::Armour }
        else if category == Category::Infantry as i64 { MatchupKind::Infantry }
        else { return None; };
    Some(Target { kind, ty, air, reach: if control > 0 { control } else { reach } })
}

/// Positive direct output across mutually exclusive slots. If an unmodeled
/// slot is the only possible answer, keep coverage/quality unknown.
fn quality(ty: i64, target: Target) -> Option<u64> {
    let n = name(ty)?;
    let immune = flag(&n,"ImmuneToPsionics",false)?;
    let mut best = 0;
    let mut unknown = false;
    for gun in guns(&n)? {
        match direct_match(&gun,target.ty,target.air) {
            Some(WeaponMatch::Direct(f)) => best = best.max(matchup_quality(f,target.kind,target.reach,immune)),
            Some(WeaponMatch::Incompatible) => {},
            _ => unknown = true,
        }
    }
    if best == 0 && unknown { None } else { Some(best) }
}

/// Complete visible subset only. An optional survey may be skipped under
/// budget pressure, but that must not invalidate the mandatory own snapshot.
pub(super) fn survey(me: House, now: u64, assets: &[Asset], roster: &Roster,
    vehicle: Line) -> Option<MatchupFrame> {
    if roster.choices.is_empty() || client::budget_left() < RESERVE { return None; }
    let enemies = pages::<24>(Find::objects().seen_by(me)
        .where_prop(Prop::OnMap,Op::Eq,1).where_prop(Prop::Visible,Op::Eq,1)
        .where_prop(Prop::Relation,Op::Eq,Relation::Enemy as i64)
        .where_prop(Prop::HealthPercent,Op::Gt,0),2).complete().ok()?;
    if enemies.is_empty() {return Some(MatchupFrame{observed_at:now,rows:Vec::new()});}
    let homes = assets.iter().filter(|a| a.role == Role::Yard && a.ready)
        .map(|a| Cell(a.cell.0)).collect::<Vec<_>>();
    // A live own chassis is one availability credit, not its whole
    // theoretical arsenal. Preserve Unknown if an eligibility read fails.
    let mut held = BTreeMap::<i64,usize>::new();
    let mut coverage_known = true;
    let mut positions=Vec::new();
    for &(id,ty,_) in &roster.mobile {
        if client::budget_left() < RESERVE { return None; }
        let u = Techno(id.native);
        let (Ok(hp),Ok(passengers),Ok(deploy),Ok(disabled))=(client::get(u,Prop::HealthPercent),
            client::get(u,Prop::PassengerCount),client::get(u,Prop::Deployed),client::get(u,Prop::DisableWeapons))
        else {coverage_known=false;continue;};
        if hp<50 || passengers!=0 || deploy!=0 || disabled!=0 {continue;}
        let mission=client::get(u,Prop::Mission).ok();
        if mission.is_none(){coverage_known=false;continue;}
        if mission==Some(Mission::Enter as i64){continue;}
        *held.entry(ty).or_default() += 1;
        if let Ok(raw)=client::get(u,Prop::Cell){if raw!=NO_HANDLE{positions.push(Cell(raw));}}
    }
    let mut groups = BTreeMap::<Target,(usize,usize)>::new();
    for raw in enemies {
        if client::budget_left() < RESERVE { return None; }
        let u = Techno(raw);
        let ty = client::get(u,Prop::Type).ok()?;
        let category = client::get(u,Prop::Category).ok()?;
        let c = Cell(client::get(u,Prop::Cell).ok()?);
        if c.0 == NO_HANDLE { continue; }
        // Read only the just-observed visible entity. Do not guess airborne
        // from a nominal vehicle/aircraft category, or query hidden targets.
        let air = match client::get(u,Prop::Layer) {
            Ok(v) if v == Layer::Air as i64 => true,
            Ok(v) if v == Layer::Ground as i64 || v == Layer::Surface as i64 => false,
            // Unknown/underground/top layer cannot supply a positive row.
            _ => continue,
        };
        let Some(target) = threat(u,ty,category,air) else { continue; };
        let local = homes.iter().any(|h| {
            let dx = i64::from(h.x().abs_diff(c.x())); let dy = i64::from(h.y().abs_diff(c.y()));
            dx*dx+dy*dy <= 44*44
        }) || positions.iter().any(|h| {
            let dx=i64::from(h.x().abs_diff(c.x()));let dy=i64::from(h.y().abs_diff(c.y()));
            dx*dx+dy*dy<=16*16
        });
        let (near,far) = groups.entry(target).or_default();
        if local { *near = near.saturating_add(1).min(32); }
        else { *far = far.saturating_add(1).min(32); }
    }
    let mut groups = groups.into_iter().collect::<Vec<_>>();
    groups.sort_by_key(|(t,(n,f))| (*n == 0,t.kind,std::cmp::Reverse(*n),std::cmp::Reverse(*f),t.ty,t.air,t.reach));
    let mut rows = Vec::new();
    let mut classes = BTreeMap::<MatchupKind,usize>::new();
    let pending = [vehicle,roster.infantry];
    for (target,(near,far)) in groups {
        if rows.len() >= MAX_ROWS { break; }
        let n = classes.entry(target.kind).or_default();
        if *n >= 2 { continue; }
        *n += 1;
        let mut answers = BTreeMap::<i64,Option<u64>>::new();
        let mut ask = |ty: i64| -> Option<u64> {
            if let Some(&q) = answers.get(&ty) { return q; }
            if client::budget_left() < RESERVE { return None; }
            let q = cached_quality(now,ty,target);
            answers.insert(ty,q);
            q
        };
        let mut offered = BTreeMap::new();
        for c in &roster.choices { if let Some(q) = ask(c.ty) { offered.insert(c.ty,q); } }
        let mut coverage = coverage_known.then_some(0usize);
        for (&ty,&count) in &held {
            coverage = coverage.zip(ask(ty)).map(|(v,q)| v.saturating_add(if q > 0 { count } else { 0 }));
        }
        for line in pending {
            if let Line::Busy(ty) | Line::Ready(ty) = line {
                // A paid or queued miner does not fill a combat gap. Only a
                // recognized ground fighter can contribute one pending body.
                if roster.choices.iter().any(|c| c.ty == ty) || roster.native_products.iter().any(|&(t,k)|
                    t == ty && matches!(k,Product::Armor|Product::Infantry)) {
                    coverage = coverage.zip(ask(ty)).map(|(v,q)| v.saturating_add(usize::from(q > 0)));
                } else if !roster.native_products.contains(&(ty,Product::Miner))&&!roster.native_products.contains(&(ty,Product::Maker)) {
                    coverage=None;
                }
            } else if matches!(line,Line::Contested | Line::OpaqueDebt) {coverage=None;}
        }
        if client::budget_left() < RESERVE { return None; }
        rows.push(MatchupRow { kind:target.kind, ty:target.ty,near,far,covered:coverage,quality:offered });
    }
    Some(MatchupFrame { observed_at: now, rows })
}
