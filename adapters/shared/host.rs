//! Shared seat projection. No partial census may authorize expenditure.
pub(super) struct Port<'a> {
    pub(super) frame:u64,
    pub(super) protected:&'a std::collections::BTreeSet<i64>,
    pub(super) identities: Option<&'a IdentityLedger>,
    pub(super) expansion_recruit:Option<&'a skylyn::ra2::runtime::expansion::Recruit>,
    pub(super) observed_expansion:Option<&'a skylyn::ra2::runtime::expansion::Quote>,
    pub(super) initial_sites:&'a [skylyn::ra2::runtime::InitialSite],
    pub(super) observed_maintenance:Option<&'a skylyn::ra2::runtime::maintenance::Frame>,
    pub(super) observed_ground_ops:Option<&'a skylyn::ra2::runtime::ground_ops::Frame>,
    pub(super) observed_economy:Option<&'a skylyn::ra2::runtime::economy_ops::Frame>,
    pub(super) observed_hospital:Option<&'a skylyn::ra2::runtime::hospital::Frame>,
    pub(super) observed_long_game:Option<&'a skylyn::ra2::runtime::long_game::Frame>,
    pub(super) observed_ability:Option<&'a skylyn::ra2::runtime::ability::Frame>,
    pub(super) ability_hazards:Vec<skylyn::ra2::runtime::ability::area::Hazard>,
    pub(super) ability_protected:std::collections::BTreeSet<i64>,
    pub(super) observed_theater: Option<&'a skylyn::ra2::runtime::theater::Frame>,
    pub(super) observed_specialists: Option<&'a skylyn::ra2::runtime::specialist::Frame>,
    pub(super) blocked_specialist: Vec<i64>,
    pub(super) specialist_quote: Option<skylyn::ra2::runtime::specialist::Recruit>,
    pub(super) observed_mobility: Option<&'a skylyn::ra2::runtime::mobility::Frame>,
    pub(super) observed_front: Option<&'a skylyn::ra2::runtime::front::Front>,
    pub(super) defense_preflight: [Option<(i64,CellKey)>; 3],
    pub(super) regional_preflight: Option<(ActorId,i64,CellKey)>,
    pub(super) shipyard_preflight: Option<(i64,CellKey)>,
    pub(super) auxiliary_quotes: Vec<(i64,Product)> ,
    pub(super) economy: bool,
    pub(super) combat: bool,
    pub(super) reinforce: bool,
    pub(super) reserve: Option<i64>,
    pub(super) committed: i64,
    /// The exact quoted cost used by Runtime. Conflicting projections reject.
    pub(super) purchase_quotes: BTreeMap<i64, Option<i64>>,
    pub(super) me: i64,
    pub(super) session: u64,
    pub(super) delegation: Delegation,
}

#[path = "host/aux_production.rs"]
mod aux_production;
#[path = "host/composition.rs"]
mod composition;
#[path = "host/maintenance.rs"]
mod maintenance;
#[path = "host/economy_ops.rs"]
mod economy_ops;
#[path = "host/defense.rs"]
mod defense;
#[path = "host/front.rs"]
mod front;
#[path = "host/engagement.rs"]
mod engagement;
#[path = "host/ground_ops.rs"]
mod ground_ops;
#[path = "host/mobility.rs"]
mod mobility;
#[path = "host/specialist.rs"]
mod specialist;
#[path = "host/theater.rs"]
mod theater;
#[path = "host/long_game.rs"]
mod long_game;
#[path = "host/campaign.rs"]
mod campaign;
#[path = "host/hospital.rs"]
mod hospital;
#[path = "host/ability.rs"]
mod ability;
#[path = "host/expansion.rs"]
mod expansion;
#[path = "host/reinforce.rs"]
mod reinforce;
#[path = "host/service.rs"]
mod service;
use super::*;

// M20: the pinned simulation Bot reader has gate: None; seen_by is
// a viewpoint, not a cell ACL. Do not derive ore targets or stock from
// raw dynamic map facts. The client reader applies a current-sight ACL.
// This is a temporary capability quarantine, not a gameplay preference.
// Re-enable Bot mineral projections only with a verified seat-safe API.
fn native_mineral_view_available() -> bool {
    !AUTONOMOUS
}
use skylyn::core::snapshot::{IdentityLedger, Incomplete, Scan, scan};
use skylyn::core::NativeReceipt;
use skylyn::ra2::runtime::reinforce::Product;
use skylyn::ra2::runtime::{
    Asset, AuxiliaryLines, HostSnapshot, Line, Offer, Order as Request, Report, Role, Runtime,
};
use std::collections::BTreeMap;
use vera20k_sdk::{CommandIssuer, Event, EventRecord};

pub(super) struct SuspendedOrders {
    viewer: i64,
    production: skylyn::ra2::runtime::SuspendedProduction,
}
impl SuspendedOrders{
    pub(super) fn ability_event(&mut self,house:i64,at:u64,type_id:i32,cell:i64)->bool{
        self.viewer==house&&self.production.ability_event(at,type_id,cell)
    }
    pub(super) fn spy_event(&mut self,house:i64,at:u64,building:i64,spy:i64)->bool{
        self.viewer==house&&self.production.spy_event(at,building,spy)
    }
    pub(super) fn transport_event(&mut self,house:i64,e:skylyn::ra2::runtime::specialist::TransferEvent)->bool{
        self.viewer==house&&self.production.transport_event(e)
    }
}
impl Session {
    pub(super) fn suspend(mut self) -> SuspendedOrders {
        SuspendedOrders {
            viewer: self.viewer,
            production: self.runtime.suspend_production(),
        }
    }

    pub(super) fn restore(&mut self, pending: Option<SuspendedOrders>) {
        if let Some(pending) = pending.filter(|p| p.viewer == self.viewer) {
            self.runtime.restore_production(pending.production);
        }
    }

    pub(super) fn receipt(&mut self, event: &EventRecord, issuer: CommandIssuer) {
        if event.house != self.viewer {
            return;
        }
        let result = match event.kind {
            Event::COMMANDED if CommandIssuer::from_id(event.id) == Some(issuer) => Ok(()),
            Event::ORDER_REFUSED => Err(event.value2),
            _ => return,
        };
        let Ok(tick) = u64::try_from(event.frame) else {
            return;
        };
        if self.runtime.receipt(NativeReceipt {
            tick,
            subject: event.subject,
            code: event.value,
            other: event.other,
            cell: event.cell,
            type_id: event.id,
            result,
        }) && AUTONOMOUS
        {
            client::log(&format!(
                "skylyn native hint tick={tick} command={} result={result:?}",
                event.value
            ));
        }
    }
}

use vera20k_sdk::{Mission, NameKind, Status};

pub(super) struct Session {
    pub identities: IdentityLedger,
    pub skipped_snapshots: u64,
    pub viewer: i64,
    pub economy: bool,
    pub combat: bool,
    pub reinforce: bool,
    pub runtime: Runtime,
    pub next: u64,
    pub expires: u64,
}
thread_local! {
 static ROLES:std::cell::RefCell<BTreeMap<i64,Role>>=Default::default();
 static ARMY:std::cell::RefCell<BTreeMap<i64,Option<(Product,i64)>>>=Default::default();
 static AIR_RADAR:std::cell::RefCell<BTreeMap<i64,bool>>=Default::default();
}
pub(super) fn invalidate() {
    engagement::invalidate();
    defense::invalidate();
    aux_production::invalidate();
    composition::invalidate();
    campaign::invalidate();
    ROLES.with(|c| c.borrow_mut().clear());
    ARMY.with(|c| c.borrow_mut().clear());
    AIR_RADAR.with(|c| c.borrow_mut().clear());
}
fn rule(sec: &str, key: &str) -> Option<String> {
    let mut buf = [0; 128];
    match client::rules_get(sec, key, &mut buf) {
        Ok(s) => Some(s.split(';').next()?.trim().to_owned()),
        Err(Status::NotFound) => Some(String::new()),
        _ => None,
    }
}
fn classify(t: TypeRef) -> Option<Role> {
    if let Some(r) = ROLES.with(|c| c.borrow().get(&t.0).copied()) {
        return Some(r);
    }
    let role = resolve(t)?;
    ROLES.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() < 1024 {
            c.insert(t.0, role);
        }
    });
    Some(role)
}
fn resolve(t: TypeRef) -> Option<Role> {
    let category = client::get(t, Prop::Category).ok()?;
    if category != Category::Building as i64 && category != Category::Vehicle as i64 {
        return Some(Role::Other);
    }
    let mut buf = [0; 128];
    let name = client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()?;
    let building = category == Category::Building as i64;
    let power = if building {
        client::get(t, Prop::Power).ok()?
    } else {
        0
    };
    skylyn::ra2::l0::opening::classify(name, building, power, rule, |into| {
        let id = client::lookup(NameKind::TechnoType, into).ok()?;
        let yard = TypeRef::new(NameKind::TechnoType, id);
        (client::get(yard, Prop::Category).ok()? == Category::Building as i64).then_some(yard.0)
    })
}
fn line(me: House) -> Option<Line> {
    service::read_line(me, Prop::Factory_Building_Type,
        Prop::Factory_Building_Queued, Prop::Factory_Building_Ready)
}
fn radar(t: TypeRef, role: Role) -> bool {
    use skylyn::ra2::l0::plan_policy::BuildPlanItem as Item;
    if role == Role::Building(Item::Radar) { return true; }
    if role != Role::Building(Item::Aircraft) { return false; }
    if let Some(v) = AIR_RADAR.with(|c| c.borrow().get(&t.0).copied()) { return v; }
    let mut buf = [0; 128];
    let Ok(name) = client::name_of(NameKind::TechnoType, t.id(), &mut buf) else { return false; };
    let (Some(flag), Some(configured)) = (rule(name, "Radar"), rule("AI", "BuildRadar"))
    else { return false; };
    let v = matches!(flag.to_ascii_lowercase().as_str(), "yes" | "true" | "1")
        || configured.split(',').any(|n| n.trim().eq_ignore_ascii_case(name));
    AIR_RADAR.with(|c| { let mut c = c.borrow_mut(); if c.len() < 1024 { c.insert(t.0, v); } });
    v
}
/// The engine routes BuildCat=Combat to Defense regardless of IsBaseDefense.
fn building_line_type(t: TypeRef) -> bool {
    if client::get(t, Prop::Category) != Ok(Category::Building as i64) { return false; }
    let mut buf = [0; 128];
    client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()
        .and_then(|name| rule(name, "BuildCat"))
        .is_some_and(|cat| !cat.eq_ignore_ascii_case("combat"))
}
fn defense_line_type(t: TypeRef) -> bool {
    if client::get(t, Prop::Category) != Ok(Category::Building as i64) { return false; }
    let mut buf=[0;128];
    client::name_of(NameKind::TechnoType,t.id(),&mut buf).ok()
        .and_then(|name|rule(name,"BuildCat"))
        .is_some_and(|cat|cat.eq_ignore_ascii_case("combat"))
}
/// Each cursor is valid only during this call. The SDK does not expose a host generation.
// Bot find may use half of the callback allowance for a single scan, plus
// result writing. Leave enough fuel before entering this host call.
const FIND_RESERVE: i32 = 300_000;

fn read_page(query: &mut Find, out: &mut [i64], after: i64) -> Result<(usize, i64), Incomplete> {
    let floor = if AUTONOMOUS { FIND_RESERVE } else { MIN_BUDGET };
    if client::budget_left() < floor {
        return Err(Incomplete::Budget);
    }
    client::find_page(query, out, after).map_err(|_| Incomplete::Host)
}

fn pages<const N: usize>(mut query: Find, limit: u16) -> Scan {
    scan::<N>(limit, |after, page| read_page(&mut query, page, after))
}

fn collect(query: Find) -> Option<Vec<i64>> {
    pages::<32>(query, 16).complete().ok()
}

fn buildable(ty: i64, mut query: Find) -> bool {
    if !AUTONOMOUS {
        return collect(query).is_some_and(|ids| ids.contains(&ty));
    }
    let mut page = [NO_HANDLE; 1];
    client::find_page(&mut query, &mut page, 0).is_ok_and(|(count, _)| count == 1 && page[0] == ty)
}

fn placeable(me: House, ty: i64, cell: CellKey) -> bool {
    let mut query = Find::cells()
        .within(Cell(cell.0), 1, 1)
        .of_type(TypeRef(ty))
        .seen_by(me)
        .where_prop(Prop::Placeable, Op::Eq, 1);
    let mut page = [NO_HANDLE; 1];
    client::find_page(&mut query, &mut page, 0)
        .is_ok_and(|(count, _)| count == 1 && page[0] == cell.0)
}

fn site(me: House, ty: i64, base: Cell) -> Option<CellKey> {
    let mut q = Find::cells()
        .near(base, 14 * 256)
        .of_type(TypeRef(ty))
        .seen_by(me)
        .where_prop(Prop::Placeable, Op::Eq, 1);
    let mut page = [NO_HANDLE; 32];
    let mut after = 0;
    let mut pages = 0;
    let mut candidates = Vec::new();
    loop {
        pages += 1;
        if pages > 4 || client::budget_left() < MIN_BUDGET { break; }
        let Ok((n,next)) = read_page(&mut q, &mut page, after) else { break; };
        candidates.extend_from_slice(page.get(..n)?);
        if next == 0 || next == after || (!AUTONOMOUS && !candidates.is_empty()) { break; }
        after = next;
    }
    candidates.into_iter()
        .filter(|&c| c != NO_HANDLE)
        .min_by_key(|&c| {
            let c = Cell(c);
            (c.x().abs_diff(base.x()).max(c.y().abs_diff(base.y())), c.0)
        })
        .map(CellKey)
}
fn idle(u: Techno) -> bool {
    client::get(u, Prop::Moving) == Ok(0)
        && client::get(u, Prop::Destination) == Ok(NO_HANDLE)
        && client::get(u, Prop::Mission).is_ok_and(|m| {
            m == Mission::Guard as i64
                || m == Mission::AreaGuard as i64
                || m == Mission::Sleep as i64
                || m == 255
        })
}
fn initial_site(a:&Asset,now:u64)->Option<skylyn::ra2::runtime::InitialSite>{
    let Role::Maker(into)=a.role else{return None;};
    if a.cell.0==NO_HANDLE{return None;}
    let cell=Cell(a.cell.0);
    // Actual conversion origin is the unit cell for small foundations, one
    // NW for larger ones. Art Foundation is not exposed by the pinned SDK.
    let nw=cell.x().checked_sub(1).zip(cell.y().checked_sub(1))
        .map(|(x,y)|CellKey(Cell::at(x,y).0));
    Some(skylyn::ra2::runtime::InitialSite{tick:now,actor:a.id,from:a.ty,into,at:a.cell,
        origins:[Some(a.cell),nw]})
}
fn survey(
    st: &State,
    me: House,
    now: u64,
    identities: &mut IdentityLedger,
) -> Option<HostSnapshot> {
    let mut auth = Authority {
        epoch: st.epoch,
        ..Default::default()
    };
    let session = st.run.as_ref()?;
    let mut assets = vec![];
    let mut offers = vec![];
    let tactical = AUTONOMOUS && session.combat && (st.delegation.forces||st.delegation.abilities) && (now / 15) % 2 == 1;
    let line=if AUTONOMOUS{line(me).unwrap_or(Line::Contested)}else{line(me)?};
    let auxiliary = if AUTONOMOUS {service::auxiliary(me)} else {AuxiliaryLines::default()};
    let native_land = AUTONOMOUS.then(|| (
        service::vehicle(me).unwrap_or(Line::Contested),
        reinforce::infantry(me).unwrap_or(Line::Contested),
    ));
    // Same-frame cursor only: 128*16 permits up to 2048 returned own
    // handles without doubling Find calls. Remaining fuel still gates reads.
    let own = pages::<128>(
        Find::objects()
            .owned_by(me)
            .where_prop(Prop::OnMap, Op::Eq, 1),
        16,
    );
    let page_count = own.pages;
    let handles = match own.complete() {
        Ok(handles) => handles,
        Err(reason) => {
            if AUTONOMOUS && now % 600 < 15 {
                client::log(&format!(
                    "skylyn own scan partial: {reason:?} after {page_count} pages"
                ));
            }
            return None;
        }
    };
    let mut rows = Vec::with_capacity(handles.len());
    for &raw in &handles {
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        let unit = Techno(raw);
        if client::get(unit, Prop::HealthPercent).ok()? > 0 {
            rows.push((raw, client::get(unit, Prop::Type).ok()?));
        }
    }
    let stamp = identities
        .observe(
            st.session,
            now,
            u64::try_from(client::frame()).ok()?,
            rows.iter().copied(),
        )
        .ok()?;
    let mut objects = vec![];
    let mut own_types = Vec::with_capacity(rows.len());
    for &(raw, ty) in &rows {
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        let id = identities.own(raw)?.id;
        own_types.push((id, ty));
        if session.reinforce {
            objects.push((id, ty));
        }
        let role = classify(TypeRef(ty))?;
        if (role == Role::Truck && !session.economy) || role == Role::Other {
            continue;
        }
        let u = Techno(raw);
        let cell = CellKey(client::get(u, Prop::Cell).ok()?);
        if cell.0 == NO_HANDLE {
            return None;
        }
        let (domain, ready) = match role {
            Role::Maker(_) => (Domain::Forces, idle(u)),
            Role::Truck => (Domain::Forces, service::empty(u)),
            _ => (
                Domain::Production,
                client::get(u, Prop::UnderConstruction).ok()? == 0,
            ),
        };
        if st.delegation.allows_entity(domain, grouped(u))
            && unselected(u)&&!st.protected.contains(me.0,raw) {
            auth.allowed.insert((id, domain));
            // A deployment changes a force into a construction asset and
            // can invoke native fallback movement; require both domains.
            if matches!(role,Role::Maker(_))&&st.delegation.production{
                auth.allowed.insert((id,Domain::Production));
            }
        }
        assets.push(Asset {
            id,
            ty,
            role,
            cell,
            ready,
            radar: radar(TypeRef(ty), role),
        });
    }
    if AUTONOMOUS&&session.combat{
        for id in session.runtime.long_game_priority(){
            if client::budget_left()<MIN_BUDGET+15_000{break;}
            if own_types.iter().any(|(a,_)|*a==id)&&st.delegation.allows_entity(Domain::Forces,grouped(Techno(id.native)))
                &&unselected(Techno(id.native))&&!st.protected.contains(me.0,id.native){
                auth.allowed.insert((id,Domain::Forces));
            }
        }
    }
    if st.delegation.production && client::budget_left()>=230_000 && (line == Line::Empty && (st.run.as_ref()?.runtime.needs_offers(&assets)
            || AUTONOMOUS && !tactical && st.run.as_ref()?.runtime.idle())
        || AUTONOMOUS && !tactical && auxiliary.defense == Line::Empty
            && assets.iter().any(|a|a.ready && a.role==Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Weapons)))
        && assets.iter().any(|a| a.role == Role::Yard && a.ready)
    {
        for raw in collect(
            Find::types(TypeRef::any(NameKind::TechnoType))
                .seen_by(me)
                .where_prop(Prop::Buildable, Op::Eq, 1)
                .where_prop(Prop::Category, Op::Eq, Category::Building as i64),
        )
        .unwrap_or_default()
        {
            if client::budget_left() < MIN_BUDGET {
                offers.clear();break;
            }
            let t = TypeRef(raw);
            let Some(role)=classify(t)else{offers.clear();break;};
            if let Role::Building(item) = role {
                if !economy_ops::facility_admit(me,raw,item,&own_types){continue;}
                if item==skylyn::ra2::l0::plan_policy::BuildPlanItem::Defense && !AUTONOMOUS {continue;}
                let (Ok(cost),Ok(power))=(client::get(t,Prop::Cost),client::get(t,Prop::Power))else{offers.clear();break;};
                offers.push(Offer {
                    item,
                    product: raw,
                    cost,
                    power,
                });
            }
        }
    }
    let mut target = None;
    if let Some((id, ty)) = st.run.as_ref()?.runtime.placing()
        && line == Line::Ready(ty)
        && let Some(a) = assets.iter().find(|a| a.id == id && a.ready
            && auth.permits(a.id, Domain::Production)).or_else(|| {
                if AUTONOMOUS { assets.iter().filter(|a| a.role == Role::Yard && a.ready
                    && auth.permits(a.id, Domain::Production)).min_by_key(|a| a.id) } else { None }
            })
        && client::budget_left() >= MIN_BUDGET
    {
        target = if AUTONOMOUS && classify(TypeRef(ty))==Some(Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Shipyard)){
            let contacts=session.runtime.sea_contacts(now);
            aux_production::yard_site(me,ty,Cell(a.cell.0),&contacts).or_else(||site(me,ty,Cell(a.cell.0)))
        }else{site(me, ty, Cell(a.cell.0))};
    }
    let cash = client::get(me, Prop::Money).ok()?;
    // One economy phase can reuse the ordinary visible-enemy scan for
    // a real maker quote; no speculative fog or extra income inference.
    let maker_phase=AUTONOMOUS&&!tactical&&st.delegation.forces&&st.delegation.production&&session.combat&&session.reinforce&&session.economy
        &&now%120<15&&target.is_none()&&cash>=9000&&client::budget_left()>=650_000
        &&native_land.is_some_and(|(v,_)|v==Line::Empty)&&session.runtime.expansion_recruit_allowed(now)
        &&assets.iter().filter(|a|a.role==Role::Truck).count()>=2
        &&assets.iter().any(|a|a.ready&&a.role==Role::Yard)
        &&assets.iter().all(|a|!matches!(a.role,Role::Maker(_)));
    let front_contacts = if (tactical||maker_phase) && target.is_none()
        && client::budget_left() >= FIND_RESERVE {
        front::contacts(me)
    } else {
        None
    };
    // Positive visible-air evidence shares the existing tactical enemy scan.
    // A partial scan with zero results does not clear recent air contact.
    let air_sample = front_contacts.as_ref().and_then(|(_,complete,air,_)| {
        let count=air.iter().filter(|c| {let (x,y)=c.at.xy; assets.iter().filter(|a|
            a.role==Role::Yard || a.role==Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Refinery))
            .any(|a| { let c=Cell(a.cell.0);
                let dx=i64::from(c.x().abs_diff(x)); let dy=i64::from(c.y().abs_diff(y));
                dx*dx+dy*dy<=32*32
            })}).count();
        (*complete || count>0).then_some(count)
    });
    let sea_sample=front_contacts.as_ref().map_or_else(Vec::new,|(_,_,_,s)|s.clone());
    let mut naval_types=Vec::new();
    let mut maker_types=Vec::new();
    let mut composition_review=false;
    let district = if session.economy && client::budget_left()>=
        (if AUTONOMOUS{230_000}else{MIN_BUDGET}) {
        (||{
        let shared_truck_quote = AUTONOMOUS && session.reinforce
            && assets.iter().any(|a| a.role == Role::Truck);
        let mut d = service::district(me, &assets, &auth, cash, !tactical, shared_truck_quote,&session.runtime.stalled_miners(now))?;
        if session.reinforce {
            let (roster, truck, types, makers) = reinforce::roster(
                me,
                &objects,
                !tactical
                    && (line == Line::Empty || AUTONOMOUS)
                    && assets.iter().any(|a| {
                        a.ready && (a.role
                            == Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Weapons)
                            || AUTONOMOUS && a.role
                            == Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Barracks))
                    })
                    && (d.vehicle == Line::Empty || AUTONOMOUS)
                    && assets.iter().any(|a| a.role == Role::Truck),
                cash,
                d.vehicle,
            )?;
            naval_types=types;
            maker_types=makers;
            if shared_truck_quote && d.vehicle == Line::Empty { d.truck = truck; }
            d.roster = Some(roster);
        }
        if AUTONOMOUS && !tactical && target.is_none()
            && session.runtime.needs_ore_survey(&assets, now)
            && client::budget_left() >= FIND_RESERVE.saturating_add(250_000)
        {
            d.ore = service::ore_evidence(me, &assets, now);
        }
        // One bounded production-review phase every 120 ticks. Preserve
        // the ore and already-paid Defense paths; don't spend the same
        // optional host-call budget on auxiliary and ordinary reviews.
        if AUTONOMOUS && !tactical && (30..45).contains(&(now % 120)) && target.is_none()
            && !matches!(auxiliary.defense,Line::Ready(_))
            && client::budget_left() >= FIND_RESERVE.saturating_add(250_000)
            && let Some(roster)=d.roster.as_mut().filter(|r|!r.choices.is_empty())
        {
            composition_review=true;
            roster.matchup=composition::survey(me,now,&assets,roster,d.vehicle);
        }
        Some(d)
        })()
    } else {
        None
    };
    // Alternate expensive tactical projections. The existing ground pass
    // keeps its regular phase; operation duties have a separate bounded phase.
    let mut theater_priority=session.runtime.theater_priority();
    theater_priority.extend(session.runtime.long_game_priority());
    let theater_frame=if AUTONOMOUS {
        front_contacts.as_ref().map(|scan|theater::project(me,st.delegation,&assets,&own_types,&mut auth,scan,now,
            tactical&&(now/30)%4!=2&&((now/30)%4!=0||!assets.iter().any(|a|matches!(a.role,Role::Maker(_))))&&client::budget_left()>=360_000,&theater_priority,session.runtime.theater_relief(now)))
    }else{None};
    let campaign_frame=if AUTONOMOUS{theater_frame.as_ref().map(|t|campaign::project(me,t,now))}else{None};
    let ability_frame=if AUTONOMOUS{
        let mut blocked=session.runtime.ability_protected();blocked.extend(st.protected.for_house(me.0));
        ability::project(me,st.delegation,&assets,&mut auth,if tactical{theater_frame.as_ref()}else{None},&own_types,
            session.runtime.ability_interest(),&session.runtime.ability_watches(),&blocked,&session.runtime.ability_hazards(now),
            &session.runtime.long_game_ability_avoid(now),session.runtime.ability_events_enabled(),now)
    }else{None};
    let expansion_quote=if AUTONOMOUS&&tactical&&(now/30)%4==0&&cash>=7000
        &&client::budget_left()>=550_000&&assets.iter().any(|a|matches!(a.role,Role::Maker(_))) {
        theater_frame.as_ref().and_then(|frame|expansion::project(me,st.delegation,&assets,frame,session.runtime.expansion_plot(now),now))
    }else{None};
    let expansion_recruit=if maker_phase&&client::budget_left()>=490_000
        &&district.as_ref().and_then(|d|d.roster.as_ref()).is_some_and(|r|r.mobile.len()>=6&&r.reserve.is_some())
        &&!maker_types.is_empty(){
        theater_frame.as_ref().and_then(|t|expansion::recruit(me,st.delegation,&assets,&auth,t,&maker_types,cash,now))
    }else{None};
    let hospital_frame=if AUTONOMOUS{hospital::project(me,st.delegation,&own_types,&mut auth,
        if tactical&&(now/30)%4==2&&client::budget_left()>=330_000{theater_frame.as_ref()}else{None},
        session.runtime.hospital_interest(),session.runtime.hospital_approach_interest(),&session.runtime.specialist_blocked(),now)}else{None};
    let maintenance_frame=if AUTONOMOUS&&session.economy&&client::budget_left()>=MIN_BUDGET+90_000{
        maintenance::project(me,st.delegation,&assets,&own_types,&mut auth,
            if tactical&&(now/30)%4==3&&cash>=4000{theater_frame.as_ref()}else{None},
            session.runtime.repair_interest(),&session.runtime.specialist_blocked(),now)
    }else{None};
    let interests=session.runtime.specialist_interests();
    let specialist_phase=AUTONOMOUS&&hospital_frame.as_ref().is_none_or(|f|f.quote.is_none()&&f.approach.is_none())&&tactical&&(now/30)%4==2&&client::budget_left()>=255_000
        &&(!interests.is_empty()||specialist::has_actor(&own_types,&assets));
    let specialist_observation=AUTONOMOUS&&session.runtime.specialist_observation_due();
    let specialists=if specialist_phase||specialist_observation{
        use skylyn::ra2::runtime::mobility::{Contact,Frame,TargetDomain};
        let mut frame=Frame{observed_at:now,..Default::default()};
        if specialist_phase&&let Some((land,complete,air,sea))=&front_contacts{
            frame.complete=*complete;
            frame.contacts.extend(land.iter().map(|c|Contact{id:c.target,ty:c.ty,hp:c.hp,
                at:skylyn::ra2::runtime::front::rotation::Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Land,building:c.building}));
            frame.contacts.extend(air.iter().copied());
            frame.contacts.extend(sea.iter().filter(|c|c.seen==now).map(|c|Contact{id:c.id,ty:c.ty,
                hp:i64::try_from(c.hp).unwrap_or(i64::MAX),
                at:skylyn::ra2::runtime::front::rotation::Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Sea,building:false}));
        }
        Some(specialist::project(me,st.delegation,&assets,&own_types,&mut auth,&frame,&interests,
            session.runtime.specialist_transfer_manifest(),session.runtime.specialist_trip(),&session.runtime.specialist_targets(),
            &session.runtime.specialist_blocked(),session.runtime.transport_events_enabled(),session.runtime.spy_events_enabled(),
            &session.runtime.group_plans(),&session.runtime.group_sites(),now))
    }else{None};
    let mobility_phase=AUTONOMOUS&&tactical&&!specialist_phase&&(now/30)%2==0&&client::budget_left()>=255_000
        &&(!session.runtime.mobility_priority().is_empty()||mobility::has_actor(&own_types));
    let mobility_observation=AUTONOMOUS&&!session.runtime.mobility_priority().is_empty()
        &&client::budget_left()>=205_000;
    let operations=if mobility_phase||mobility_observation{
        use skylyn::ra2::runtime::mobility::{Contact,Frame,TargetDomain};
        let mut frame=Frame{observed_at:now,..Default::default()};
        if mobility_phase&&let Some((land,complete,air,sea))=&front_contacts{
            frame.complete=*complete;
            frame.contacts.extend(land.iter().map(|c|Contact{id:c.target,ty:c.ty,hp:c.hp,
                at:skylyn::ra2::runtime::front::rotation::Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Land,building:c.building}));
            frame.contacts.extend(air.iter().copied());
            frame.contacts.extend(sea.iter().filter(|c|c.seen==now).map(|c|Contact{id:c.id,ty:c.ty,
                hp:i64::try_from(c.hp).unwrap_or(i64::MAX),
                at:skylyn::ra2::runtime::front::rotation::Post{cell:c.cell,xy:c.xy},domain:TargetDomain::Sea,building:false}));
        }
        Some(mobility::project(me,st.delegation,&assets,&own_types,&mut auth,frame,
            &session.runtime.mobility_priority(),&session.runtime.mobility_ferry_goals(),session.runtime.specialist_transfer_manifest(),
            theater_frame.as_ref().and_then(|t|skylyn::ra2::runtime::mobility::joint::select(t,None,
                &std::collections::BTreeSet::new(),true).map(|f|(f.target.id,f.target.ty))
                .or_else(||t.focus().map(|f|(f.target.id,f.target.ty)))),
            &session.runtime.mobility_watch_priority(now),&session.runtime.mobility_patrol_goals(now),
            &session.runtime.mobility_patrol_recent(now),&session.runtime.sea_contacts(now),&session.runtime.group_plans(),
            mobility_phase,now))
    }else{None};
    let ground_scene_complete=front_contacts.as_ref().is_some_and(|(_,complete,air,sea)|*complete&&air.is_empty()&&sea.is_empty());
    let ground_review=AUTONOMOUS&&tactical&&(now/30)%4==3;
    let front = if st.run.as_ref()?.combat
        && (!AUTONOMOUS || tactical && !mobility_phase && !specialist_phase && expansion_quote.is_none() && front_contacts.is_some() && client::budget_left() >= 230_000)
    {
        district.as_ref().and_then(|d|d.roster.as_ref()).and_then(|roster|front::survey(
            me,
            st.delegation,
            &assets,
            roster,
            &mut auth,
            front_contacts.map(|(ground,complete,air,sea)|(ground,complete,!air.is_empty()||!sea.is_empty())),
            &session.runtime.combat_priority(),
            &session.runtime.combat_objectives(),
            &session.runtime.combat_recon_goals(),
            &session.runtime.campaign_recon_sites(now),
            &session.runtime.captured_sites(now),&own_types,
            ground_review,now,
        ))
    } else {
        None
    };
    let pose_interests=session.runtime.pose_interests();
    let ground_frame=if AUTONOMOUS&&(front.is_some()||!pose_interests.is_empty())&&client::budget_left()>=MIN_BUDGET+40_000{
        Some(ground_ops::project(me,st.delegation,&own_types,front.as_ref(),ground_scene_complete,&mut auth,
            &pose_interests,&session.runtime.combat_priority(),now))
    }else{None};
    // Alternate expensive optional construction reviews. Ready collection
    // is independent of this phase; the Defense grid remains cheap evidence.
    let ore_pressure=session.runtime.long_game_ore_pressure(now);
    // A separate 15-tick economy window; never displace already-paid
    // collection or a current placement, M13 aggregate ore or composition.
    let panel_phase=AUTONOMOUS&&!tactical&&session.economy&&(60..75).contains(&(now%120))
        &&target.is_none()&&!matches!(auxiliary.defense,Line::Ready(_))
        &&district.as_ref().is_none_or(|d|d.ore.is_none())
        &&session.runtime.long_game_ore_probe(&assets,now).is_some();
    let long_game_frame=if AUTONOMOUS&&client::budget_left()>=MIN_BUDGET+65_000{
        Some(long_game::project(me,st.delegation,&assets,&own_types,&auth,
            &session.runtime,front.as_ref(),theater_frame.as_ref(),operations.as_ref(),
            ability_frame.as_ref(),panel_phase,now))
    }else{None};
    let panel_attempt=long_game_frame.as_ref().is_some_and(|f|f.ore_probe.is_some());
    let aux_phase=!tactical && expansion_recruit.is_none() && !composition_review && (now/30)%2==0 && target.is_none()
        && !panel_attempt && !(AUTONOMOUS&&ore_pressure&&cash>=6000&&(now/30)%4==0)
        && !matches!(auxiliary.defense,Line::Ready(_));
    let mut aux_production = if AUTONOMOUS && session.reinforce && client::budget_left()>=230_000 {
        let contacts=session.runtime.sea_contacts(now);
        aux_production::project(me,&assets,&auth,&rows,&offers,&contacts,&naval_types,auxiliary,line,cash,now,aux_phase)
    }else{Default::default()};
    aux_production.contacts=sea_sample;
    aux_production.maintenance=maintenance_frame;
    aux_production.ground_ops=ground_frame;
    if AUTONOMOUS&&session.economy&&client::budget_left()>=145_000{
        aux_production.economy=Some(economy_ops::project(&assets,&own_types,now));
    }
    aux_production.operations=operations;
    aux_production.specialists=specialists;
    aux_production.theater=theater_frame;
    aux_production.campaign=campaign_frame;
    aux_production.long_game=long_game_frame;
    aux_production.ability=ability_frame;
    aux_production.hospital=hospital_frame;
    aux_production.expansion=expansion_quote;
    aux_production.initial_sites=assets.iter().filter_map(|a|initial_site(a,now)).collect();
    aux_production.expansion_recruit=expansion_recruit;
    let region_phase=AUTONOMOUS&&!tactical&&!panel_attempt&&aux_production.expansion_recruit.is_none()&&!aux_phase&&!composition_review&&target.is_none()
        &&line==Line::Empty&&cash>=6000&&!matches!(auxiliary.defense,Line::Ready(_))
        &&district.as_ref().is_none_or(|d|d.ore.is_none())
        &&client::budget_left()>=FIND_RESERVE.saturating_add(250_000);
    if region_phase{aux_production.regional=mobility::regional_ore(me,&assets,&auth,&offers,now);}
    if AUTONOMOUS&&!tactical&&aux_production.expansion_recruit.is_none()&&!aux_phase&&!composition_review&&target.is_none()
        &&aux_production.regional.is_none()&&client::budget_left()>=255_000&&cash>=2000
        &&district.as_ref().and_then(|d|d.roster.as_ref()).is_some_and(|r|r.infantry==Line::Empty&&r.mobile.len()>=4){
        use skylyn::ra2::runtime::specialist::Kind;
        aux_production.specialist_recruit=specialist::recruit(me,&own_types,now,
            session.runtime.specialist_recruit_allowed(Kind::Engineer),session.runtime.specialist_recruit_allowed(Kind::Spy));
    }
    let mut defense = if AUTONOMOUS && client::budget_left()>=180_000 {
        defense::project(me,&assets,&auth,&rows,auxiliary.defense,line,cash,
            !tactical && aux_production.expansion_recruit.is_none() && !aux_phase && !composition_review && aux_production.regional.is_none(),&offers,session.runtime.approaching_air(now),cash.saturating_sub(session.runtime.committed()))
    } else { Default::default() };
    defense.observed_air=air_sample;
    // Secondary projectors can add force/ability grants; apply the same
    // final authority mask to every projected actor. Facts are not erased.
    auth.allowed.retain(|(id,domain)|st.delegation.allows_entity(*domain,grouped(Techno(id.native)))
        &&!st.protected.contains(me.0,id.native)&&unselected(Techno(id.native)));
    if u64::try_from(client::frame()).ok()? != stamp.tick {
        return None;
    }
    Some(HostSnapshot {
        stamp,
        own_handles: handles,
        own_pages: page_count,
        own_types,
        auxiliary,
        native_land,
        defense,
        aux_production,
        autonomous: AUTONOMOUS,
        power: if AUTONOMOUS {
            client::get(me, Prop::PowerOutput)
                .ok()
                .zip(client::get(me, Prop::PowerDrain).ok())
                .map(|(o, d)| o.saturating_sub(d))
        } else {
            None
        },
        front,
        now,
        assets,
        auth,
        offers,
        line,
        site: target,
        cash,
        district,
    })
}
impl CommandSink<Request> for Port<'_> {
    fn submit(&mut self, id: ActorId, cmd: &Request) -> bool {
        let Some(me) = allowed_viewer().filter(|m| m.0 == self.me) else {
            return false;
        };
        let Some(grant)=current_grant(me,self.delegation)else{return false;};
        let u = Techno(id.native);
        let domain = if matches!(cmd,Request::Ability{..}) {Domain::Abilities} else if matches!(
            cmd,
            Request::Expansion{..}
                | Request::Hospital{..} | Request::RepairVehicle{..}
                | Request::InfantryPose{..} | Request::EvadeGround{..} | Request::GuardGround{..}
                | Request::HospitalApproach{..}
                | Request::RegionalSupport { .. } | Request::Regroup{..}
                | Request::Specialist { .. }
                | Request::Mobility { .. }
                | Request::FallBack { .. }
                | Request::Attack { .. }
                | Request::Engage { .. }
                | Request::CombatMove { .. }
                | Request::ReconMove { .. }
                | Request::Scout { .. }
                | Request::Advance { .. }
                | Request::Deploy { .. }
                | Request::Harvest { .. } | Request::RecoverHarvest{..}
        ) {
            Domain::Forces
        } else {
            Domain::Production
        };
        if domain==Domain::Forces&&!matches!(cmd,Request::Specialist{..})
            &&self.blocked_specialist.contains(&id.native){return false;}
        let dual=matches!(cmd,Request::Deploy{..}|Request::RepairVehicle{..})||matches!(cmd,Request::Expansion{a} if a.post.is_none());
        let protected=self.protected;
        if matches!(cmd,Request::Specialist{action,..} if match action{
            skylyn::ra2::runtime::specialist::Action::Board{carrier,..}=>protected.contains(&carrier.id.native)||!unselected(Techno(carrier.id.native)),
            skylyn::ra2::runtime::specialist::Action::Unload{passenger,..}=>protected.contains(&passenger.id.native)||!unselected(Techno(passenger.id.native)),
            skylyn::ra2::runtime::specialist::Action::GroupBoard{q}|skylyn::ra2::runtime::specialist::Action::GroupUnload{q}
                =>protected.contains(&q.site.raw)||q.site.cargo.is_some_and(|m|m.rows().iter().any(|(raw,_)|protected.contains(raw)||!unselected(Techno(*raw)))),
            _=>false,
        }){return false;}
        if matches!(cmd,Request::Mobility{action:skylyn::ra2::runtime::mobility::Action::Ferry{..},..})
            &&self.observed_mobility.is_none_or(|f|f.units.iter().find(|a|a.id==id)
                .is_none_or(|a|a.cargo.iter().any(|(raw,_)|protected.contains(raw)||!unselected(Techno(*raw))))){return false;}
        if matches!(cmd,Request::Mobility{action:skylyn::ra2::runtime::mobility::Action::Escort{convoy,..},..}
            if protected.contains(&convoy.id.native)
                ||self.observed_mobility.is_none_or(|f|f.units.iter().find(|v|v.id==convoy.id)
                    .is_none_or(|v|v.cargo.iter().any(|(raw,_)|protected.contains(raw))))){return false;}
        if id.session != self.session
            || protected.contains(&id.native)||!unselected(u)
            || dual&&!grant.domain_enabled(Domain::Production)
            || client::budget_left() < MIN_BUDGET
            || client::get(u, Prop::Owner) != Ok(me.0)
            || client::get(u, Prop::OnMap) != Ok(1)
            || !client::get(u, Prop::HealthPercent).is_ok_and(|hp| hp > 0)
            || !grant.allows_entity(domain, grouped(u))
        {
            return false;
        }
        let Ok(t) = client::get(u, Prop::Type) else {
            return false;
        };
        if !self
            .identities
            .and_then(|ledger| ledger.own(id.native))
            .is_some_and(|current| current.id == id && current.ty == t)
        {
            return false;
        }
        if AUTONOMOUS&&!ability::avoids(&self.ability_hazards,u,*cmd){return false;}
        let role = classify(TypeRef(t));
        let product = match *cmd {
            Request::Train(_, kind) | Request::Collect(_, kind) => Some(kind),
            _ => None,
        };
        if matches!(cmd, Request::Harvest { .. }|Request::RecoverHarvest{..}) && !self.economy {
            return false;
        }
        if product.is_some_and(|kind| {
            if !AUTONOMOUS && matches!(kind, Product::Naval | Product::Aircraft | Product::Maker) { return true; }
            if kind == Product::Miner {
                !self.economy
            } else {
                !self.reinforce
            }
        }) {
            return false;
        }
        let expected = product.map_or(Role::Yard, |p| Role::Building(p.factory()));
        let mobile_line = |kind| match kind {
            Product::Infantry => reinforce::infantry(me),
            Product::Miner | Product::Armor | Product::Maker => service::vehicle(me),
            Product::Naval => service::naval(me),
            Product::Aircraft => service::aircraft(me),
        };
        let matches_product = |ty, kind| {
            match kind {
                Product::Miner => classify(TypeRef(ty)) == Some(Role::Truck),
                Product::Maker => AUTONOMOUS&&matches!(classify(TypeRef(ty)),Some(Role::Maker(_)))
                    &&(matches!(cmd,Request::Collect(..))||expansion::recruit_admit(me,self.delegation,id,ty,self.expansion_recruit,self.observed_theater)),
                Product::Infantry | Product::Armor => reinforce::profile(TypeRef(ty)).is_some_and(|p| p.0 == kind)
                    || AUTONOMOUS&&kind==Product::Infantry&&specialist::is_specialist(ty)
                        &&(matches!(cmd,Request::Collect(..))||specialist::recruit_admit(me,ty,self.specialist_quote)),
                Product::Aircraft => client::get(TypeRef(ty), Prop::Category) == Ok(Category::Aircraft as i64),
                Product::Naval => {
                    let t = TypeRef(ty);
                    let mut buf = [0; 128];
                    client::get(t, Prop::Category) == Ok(Category::Vehicle as i64)
                        && client::name_of(NameKind::TechnoType, t.id(), &mut buf).ok()
                            .and_then(|name| rule(name, "Naval"))
                            .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "yes" | "true" | "1"))
                }
            }
        };
        if domain == Domain::Production
            && (role != Some(expected) || client::get(u, Prop::UnderConstruction) != Ok(0))
        {
            return false;
        }
        let units = [u];
        let order = match *cmd {
            Request::Expansion{a} if AUTONOMOUS&&self.combat&&a.plot.actor==id&&a.plot.ty==t
                &&expansion::admit(me,self.delegation,a,self.observed_expansion,self.observed_theater)=>{
                if let Some(p)=a.post{Order::move_to(&units,Cell(p.cell.0))}else{Order::deploy_mcv(&units)}
            }
            Request::InfantryPose{q} if AUTONOMOUS&&self.combat&&q.actor==id&&q.ty==t
                &&ground_ops::admit_pose(me,grant,q,self.observed_ground_ops,self.observed_front)=>{
                Order::new(Command::ToggleInfantryDeploy,0,0,&units)
            }
            Request::GuardGround{ty,at,before,target,destination} if AUTONOMOUS&&self.combat&&ty==t
                &&ground_ops::admit_guard(me,grant,id,ty,at,before,target,destination,self.observed_ground_ops,self.observed_front)=>{
                Order::guard(&units,Techno(NO_HANDLE))
            }
            Request::EvadeGround{ty,at,source,post} if AUTONOMOUS&&self.combat&&ty==t
                &&ground_ops::admit_evade(me,grant,id,ty,at,source,post,self.observed_ground_ops,self.observed_front)=>{
                Order::move_to(&units,Cell(post.cell.0))
            }
            Request::RepairVehicle{q} if AUTONOMOUS&&self.economy&&q.patient.id==id&&q.patient.ty==t
                &&!protected.contains(&q.depot.id.native)&&unselected(Techno(q.depot.id.native))
                &&!self.blocked_specialist.contains(&q.depot.id.native)
                &&self.reserve.is_some_and(|floor|client::get(me,Prop::Money).is_ok_and(|cash|
                    cash.saturating_sub(floor).saturating_sub(self.committed)>=q.reserve.saturating_add(1000)))
                &&self.identities.is_some_and(|ledger|maintenance::admit(me,grant,q,self.observed_maintenance,self.observed_theater,ledger))=>{
                Order::new(Command::Enter,q.depot.id.native,0,&units)
            }
            Request::HospitalApproach{a} if AUTONOMOUS&&self.combat&&a.q.patient.id==id&&a.q.patient.ty==t
                &&!self.blocked_specialist.contains(&a.q.facility.id.native)
                &&self.identities.is_some_and(|ledger|hospital::admit_approach(me,self.delegation,a,self.observed_hospital,self.observed_theater,ledger))=>{
                Order::move_to(&units,Cell(a.q.from.cell.0))
            }
            Request::Hospital{q} if AUTONOMOUS&&self.combat&&q.patient.id==id&&q.patient.ty==t
                &&!self.blocked_specialist.contains(&q.facility.id.native)
                &&self.identities.is_some_and(|ledger|hospital::admit(me,self.delegation,q,self.observed_hospital,self.observed_theater,ledger))=>{
                Order::new(Command::Enter,q.facility.id.native,0,&units)
            }
            Request::Ability{q} if AUTONOMOUS&&self.combat&&q.provider==id&&q.provider_ty==t
                &&ability::debit(q,self.observed_ability).is_some_and(|debit|debit==0||self.reserve.is_some_and(|floor|
                    self.economy&&client::get(me,Prop::Money).is_ok_and(|cash|cash.saturating_sub(self.committed).saturating_sub(floor)>=debit.saturating_add(3000))))
                &&ability::admit(me,self.delegation,q,self.observed_ability,self.observed_theater,&self.ability_protected)=>{
                Order::launch_super_weapon(TypeRef(q.ty),Cell(q.target.cell.0))
            }
            Request::Regroup{q} if AUTONOMOUS&&self.combat&&q.actor.id==id&&q.actor.ty==t
                &&self.identities.is_some_and(|ledger|long_game::admit(me,self.delegation,ledger,q,self.observed_long_game,self.observed_theater))=>{
                Order::move_to(&units,Cell(q.post.cell.0))
            }
            Request::RegionalSupport{s} if AUTONOMOUS&&self.combat&&s.actor.id==id&&s.actor.ty==t
                &&self.identities.is_some_and(|ledger|theater::admit(me,self.delegation,ledger,s,self.observed_theater))=>{
                Order::move_to(&units,Cell(s.post.cell.0))
            }
            Request::Specialist{who,at,action} if AUTONOMOUS&&self.combat&&who.id==id&&who.ty==t
                &&(!self.blocked_specialist.contains(&id.native)||matches!(action,skylyn::ra2::runtime::specialist::Action::GroupUnload{..}))
                &&self.identities.is_some_and(|ledger|specialist::admit(me,self.delegation,ledger,who,at,action,self.observed_specialists))=>{
                use skylyn::ra2::runtime::specialist::Action;
                match action{
                    Action::Stage{post,..}=>Order::move_to(&units,Cell(post.cell.0)),
                    Action::Board{carrier,..}=>Order::new(Command::Enter,carrier.id.native,0,&units),
                    Action::Unload{..}|Action::GroupUnload{..}=>Order::new(Command::UnloadPassengers,0,0,&units),
                    Action::GroupBoard{q}=>if q.site.mode==skylyn::ra2::runtime::specialist::group::Mode::Garrison{
                        Order::capture_building(&units,Techno(q.site.raw))
                    }else{Order::new(Command::Enter,q.site.raw,0,&units)},
                    Action::Capture{target}|Action::Repair{target}|Action::Infiltrate{target}
                        =>Order::capture_building(&units,Techno(target.raw)),
                }
            }
            Request::Mobility{ty,at,action} if AUTONOMOUS&&self.combat&&ty==t
                &&self.identities.is_some_and(|ledger|mobility::admit(me,self.delegation,ledger,u,t,at,action,self.observed_mobility))=>{
                use skylyn::ra2::runtime::mobility::Action;
                match action{
                    Action::Fire{target}|Action::Launch{target,..}=>Order::attack(&units,Techno(target.id)),
                    Action::Sail{post,..}|Action::Ferry{post,..}|Action::Patrol{post,..}|Action::Escort{post,..}
                        =>Order::move_to(&units,Cell(post.cell.0)),
                    Action::Recover{pad}=>Order::new(Command::Enter,pad.id.native,0,&units),
                }
            }
            Request::FallBack { ty, post }
                if !AUTONOMOUS && self.combat && t == ty && front::withdrawal(u, TypeRef(t), post) =>
            {
                Order::move_to(&units, Cell(post.cell.0))
            }
            Request::Attack { ty, goal }
                if !AUTONOMOUS && self.combat
                    && ty == t
                    && client::get(u, Prop::Target) == Ok(goal.target)
                    && client::get(u, Prop::TargetInRange) == Ok(1)
                    && front::valid(me, u, TypeRef(t), goal, self.observed_front) =>
            {
                Order::attack(&units, Techno(goal.target))
            }
            Request::Engage { ty, at, victim }
                if AUTONOMOUS && self.combat && ty == t
                    && engagement::admit(u,TypeRef(t),at,victim,None,self.observed_front) =>
            {
                Order::attack(&units, Techno(victim.contact.target))
            }
            Request::CombatMove { ty, at, victim, post, style }
                if AUTONOMOUS && self.combat && ty == t
                    && engagement::admit(u,TypeRef(t),at,victim,Some((post,style)),self.observed_front) =>
            {
                Order::move_to(&units,Cell(post.cell.0))
            }
            Request::ReconMove {ty,at,goal,post}
                if AUTONOMOUS && self.combat && ty==t
                    && engagement::admit_recon(u,TypeRef(t),at,goal,post,self.observed_front) =>
            {
                Order::move_to(&units,Cell(post.cell.0))
            }
            Request::Scout { ty, cell }
                if !AUTONOMOUS
                    && self.combat
                    && ty == t
                    && front::ready(u)
                    && (0..8).any(|i| {
                        client::get(vera20k_sdk::Waypoint::number(i), Prop::Cell) == Ok(cell.0)
                    }) =>
            {
                Order::attack_move(&units, Cell(cell.0))
            }
            Request::Advance { ty, goal }
                if !AUTONOMOUS && self.combat
                    && ty == t
                    && front::valid(me, u, TypeRef(t), goal, self.observed_front) =>
            {
                Order::attack_move(&units, Cell(goal.cell.0))
            }
            Request::Deploy { from, into, at }
                if t == from
                    && self.initial_sites.iter().any(|q|q.actor==id&&q.from==from&&q.into==into
                        &&q.at==at&&u64::try_from(client::frame()).ok()==Some(q.tick))
                    && role == Some(Role::Maker(into))
                    && idle(u)
                    && client::get(u, Prop::Cell) == Ok(at.0)
                    && line(me) == Some(Line::Empty) =>
            {
                Order::deploy_mcv(&units)
            }
            Request::RecoverHarvest{ty,at,cell}
                if AUTONOMOUS&&ty==t&&role==Some(Role::Truck)
                    &&self.observed_economy.is_some_and(|f|f.at==self.frame&&f.miners.iter().any(|s|s.id==id&&s.ty==ty&&s.at==at&&s.stalled))
                    &&economy_ops::stalled(u,at)&&client::get(Cell(cell.0),Prop::Revealed)==Ok(1)&&service::zone(TypeRef(t)).is_some_and(|z|service::reachable(Cell(at.0),Cell(cell.0),z))=>{
                Order::harvest(&units,Cell(cell.0))
            }
            Request::Harvest { ty, cell }
                if ty == t
                    && role == Some(Role::Truck)
                    && service::legal(u, TypeRef(t), Cell(cell.0)) =>
            {
                Order::harvest(&units, Cell(cell.0))
            }
            Request::Collect(ty, kind)
                if mobile_line(kind) == Some(Line::Ready(ty)) && matches_product(ty, kind) =>
            {
                Order::take_product(kind.native_take_index())
            }
            Request::Queue(ty) | Request::Train(ty, _)
                if (AUTONOMOUS && product.is_some() || line(me) == Some(Line::Empty))
                    && product.is_none_or(|kind| !matches!(kind, Product::Naval | Product::Aircraft)
                        || AUTONOMOUS && self.auxiliary_quotes.contains(&(ty,kind)))
                    && (product.is_some() || classify(TypeRef(ty))!=Some(Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Shipyard))
                        || AUTONOMOUS && self.shipyard_preflight.is_some_and(|(product,cell)|product==ty&&placeable(me,ty,cell))
                            && client::get(me,Prop::PowerOutput).ok().zip(client::get(me,Prop::PowerDrain).ok())
                                .zip(client::get(TypeRef(ty),Prop::Power).ok())
                                .is_some_and(|((o,d),p)|o.saturating_sub(d).saturating_add(p.min(0))>=0))
                    && (product.is_some() || self.regional_preflight.is_none_or(|(yard,quoted,site)|
                        yard!=id||quoted!=ty||placeable(me,ty,site)))
                    && (product.is_some() || building_line_type(TypeRef(ty)))
                    && (product.is_some()|| economy_ops::offer_admit(me,ty))
                    && product.is_none_or(|kind| {
                        mobile_line(kind) == Some(Line::Empty) && matches_product(ty, kind)
                    })
                    && (product!=Some(Product::Maker)||client::budget_left()>=FIND_RESERVE)
                    && buildable(
                        ty,
                        Find::types(TypeRef(ty))
                            .seen_by(me)
                            .where_prop(Prop::Buildable, Op::Eq, 1),
                    )
                    && client::get(TypeRef(ty), Prop::Cost).is_ok_and(|cost| {
                        let floor = match product {
                            Some(Product::Maker)=>self.reserve.map(|r|r.saturating_add(7000)),
                            Some(Product::Infantry | Product::Armor | Product::Naval | Product::Aircraft) => self.reserve,
                            _ => Some(0),
                        };
                        cost > 0
                            && floor.is_some_and(|r| {
                                client::get(me, Prop::Money).is_ok_and(|m| {
                                    m.saturating_sub(r).saturating_sub(self.committed) >= cost
                                })
                            })
                    }) =>
            {
                Order::queue_production(TypeRef(ty))
            }
            Request::QueueDefense(ty)
                if AUTONOMOUS && defense_line_type(TypeRef(ty))
                    && service::defense(me) == Some(Line::Empty)
                    && self.defense_preflight.iter().flatten().any(|&(product,cell)| product==ty && placeable(me,ty,cell))
                    && buildable(ty,Find::types(TypeRef(ty)).seen_by(me)
                        .where_prop(Prop::Buildable,Op::Eq,1))
                    && client::get(TypeRef(ty),Prop::Cost).is_ok_and(|cost|cost>0
                        && client::get(me,Prop::Money).is_ok_and(|m|m.saturating_sub(self.committed)>=cost))
                    && line(me).and_then(|b|defense::grid(me,b,Line::Empty))
                        .zip(client::get(TypeRef(ty),Prop::Power).ok())
                        .is_some_and(|(grid,draw)| !grid.breaks_reserve(draw)) =>
            {
                Order::queue_production(TypeRef(ty))
            }
            Request::PlaceDefense(ty,c)
                if AUTONOMOUS && defense_line_type(TypeRef(ty))
                    && service::defense(me) == Some(Line::Ready(ty))
                    && placeable(me,ty,c) =>
            {
                Order::place_ready_building(TypeRef(ty),Cell(c.0))
            }
            Request::Place(ty, c)
                if building_line_type(TypeRef(ty)) && line(me) == Some(Line::Ready(ty))
                    && client::get(u, Prop::Cell).is_ok_and(|base| {
                        if AUTONOMOUS {
                            placeable(me, ty, c)
                        } else {
                            site(me, ty, Cell(base)) == Some(c)
                        }
                    }) =>
            {
                Order::place_ready_building(TypeRef(ty), Cell(c.0))
            }
            _ => return false,
        };
        if AUTONOMOUS {
            client::log(&format!("proposal {} {:?}", id.native, cmd));
        }
        // Snapshot commitment was captured before Runtime::advance; accepted
        // purchases in this callback must also be reserved at the native gate.
        let new_commitment = match *cmd {
            Request::RepairVehicle{q}=>q.reserve,
            Request::Ability{q}=>match ability::debit(q,self.observed_ability){Some(d)=>d,None=>return false},
            Request::Queue(ty) | Request::QueueDefense(ty) | Request::Train(ty, _) => match client::get(TypeRef(ty), Prop::Cost) {
                Ok(cost) if cost > 0
                    && self.purchase_quotes.get(&ty) == Some(&Some(cost)) => cost,
                _ => return false,
            },
            _ => 0,
        };
        let accepted = client::budget_left() >= MIN_BUDGET
            && u64::try_from(client::frame()).ok()==Some(self.frame) && unselected(u)
            && send(me, &order,u,domain,grant,dual);
        if accepted { self.committed = self.committed.saturating_add(new_commitment); }
        accepted
    }
}
pub(super) fn tick(st: &mut State, now: u64) {
    let Some(session) = st.run.as_ref() else {
        return;
    };
    let Some(me) = allowed_viewer().filter(|m| m.0 == session.viewer && now < session.expires)
    else {
        st.cancel();
        announce("SkyLyn: opening expired or authority lost");
        return;
    };
    if now < session.next {
        return;
    }
    if session.identities.has_gap(){
        st.session=st.session.saturating_add(1);
        st.epoch=st.epoch.saturating_add(1);
        let Some(session)=st.run.as_mut()else{return;};
        let flags=(session.runtime.transport_events_enabled(),session.runtime.spy_events_enabled(),session.runtime.ability_events_enabled());
        let pending=session.runtime.suspend_production();
        session.runtime=Runtime::new(now,st.session,st.epoch);
        session.runtime.restore_production(pending);
        session.runtime.set_transport_events(flags.0);
        session.runtime.set_spy_events(flags.1);
        session.runtime.set_ability_events(flags.2);
        // Gap remains marked until a complete observation replaces identities.
    }
    st.run.as_mut().unwrap().next = now.saturating_add(15);
    let mut identities = st.run.as_ref().unwrap().identities.clone();
    let fuel_before = client::budget_left();
    let Some(mut f) = survey(st, me, now, &mut identities) else {
        let session = st.run.as_mut().unwrap();
        session.skipped_snapshots += 1;
        session.identities.mark_gap();
        if AUTONOMOUS && now % 600 < 15 {
            client::log("skylyn incomplete survey");
        }
        return;
    };
    if current_grant(me,st.delegation).is_none(){
        st.cancel();return;
    }
    if AUTONOMOUS && client::budget_left() < 225_000 {
        f.front = None;
    }
    if AUTONOMOUS && client::budget_left() < 155_000 {
        let session=st.run.as_mut().unwrap();
        session.skipped_snapshots += 1;
        session.identities=identities; // census succeeded; no writer ran
        return;
    }
    let Some(session) = st.run.as_ref() else {
        return;
    };
    if AUTONOMOUS && now % 600 < 15 {
        client::log(&format!(
            "snapshot seq={} own={} pages={} capture_ops={} skipped={} visible_complete={} cash={} assets={} offers={} mobile={} truck={} contact={}",
            f.stamp.revision,
            f.own_handles.len(),
            f.own_pages,
            fuel_before.saturating_sub(client::budget_left()),
            session.skipped_snapshots,
            f.front.as_ref().is_some_and(|front| front.complete),
            f.cash,
            f.assets.len(),
            f.offers.len(),
            f.district
                .as_ref()
                .and_then(|d| d.roster.as_ref())
                .map_or(0, |r| r.mobile.len()),
            f.assets.iter().filter(|a| a.role == Role::Truck).count(),
            f.front.as_ref().map_or(0, |v| v.contacts.len())
        ));
    }
    if AUTONOMOUS && f.front.is_some() && now % 600 < 30 {
        let front = f.front.as_ref().unwrap();
        client::log(&format!(
            "skylyn tactical frame={now} units={} contacts={} complete={} remaining_ops={}",
            front.units.len(),
            front.contacts.len(),
            front.complete,
            client::budget_left()
        ));
    }
    // Bind every payable product to the exact quote from this projection.
    // If the native price changes, the writer must refuse and resurvey rather
    // than book different debt from Runtime. Paid delivery needs no quote.
    let mut purchase_quotes: BTreeMap<i64, Option<i64>> = BTreeMap::new();
    let mut record = |ty, cost| {
        purchase_quotes.entry(ty).and_modify(|old| {
            if *old != Some(cost) { *old = None; }
        }).or_insert(Some(cost));
    };
    for q in &f.offers { record(q.product, q.cost); }
    for q in [f.defense.air, f.defense.ground, f.defense.ring].into_iter().flatten() {
        record(q.offer.product, q.offer.cost);
    }
    if let Some(d) = &f.district {
        if let Some((ty, cost)) = d.truck { record(ty, cost); }
        if let Some(r) = &d.roster {
            for c in &r.choices { record(c.ty, c.cost); }
        }
    }
    if let Some(a) = &f.aux_production.air {
        for c in &a.candidates { record(c.ty, c.cost); }
    }
    if let Some(s) = &f.aux_production.sea {
        for c in &s.candidates { record(c.ty, c.cost); }
    }
    if let Some(q)=&f.aux_production.expansion_recruit{record(q.ty,q.cost);}
    if let Some(q)=f.aux_production.specialist_recruit{record(q.ty,q.cost);}
    let protected=st.protected.for_house(me.0);
    let mut writer = Port {
        frame:f.now,
        protected:&protected,
        expansion_recruit:f.aux_production.expansion_recruit.as_ref(),
        observed_expansion:f.aux_production.expansion.as_ref(),
        initial_sites:&f.aux_production.initial_sites,
        observed_long_game:f.aux_production.long_game.as_ref(),
        observed_ability:f.aux_production.ability.as_ref(),
        ability_hazards:session.runtime.ability_hazards(f.now),
        ability_protected:{let mut b=session.runtime.ability_protected();b.extend(protected.iter().copied());b},
        observed_economy:f.aux_production.economy.as_ref(),
        observed_maintenance:f.aux_production.maintenance.as_ref(),
        observed_ground_ops:f.aux_production.ground_ops.as_ref(),
        observed_hospital:f.aux_production.hospital.as_ref(),
        observed_theater:f.aux_production.theater.as_ref(),
        specialist_quote: f.aux_production.specialist_recruit,
        observed_specialists: f.aux_production.specialists.as_ref(),
        blocked_specialist: session.runtime.specialist_blocked(),
        observed_mobility: f.aux_production.operations.as_ref(),
        observed_front: f.front.as_ref(),
        defense_preflight: [f.defense.air, f.defense.ground, f.defense.ring]
            .map(|q| q.map(|q| (q.offer.product, q.site))),
        regional_preflight:f.aux_production.regional.as_ref().map(|q|(q.yard,q.product,q.site)),
        shipyard_preflight:f.aux_production.shipyard.map(|q|(q.offer.product,q.site)),
        auxiliary_quotes:f.aux_production.air.iter().flat_map(|a|a.candidates.iter().map(|c|(c.ty,Product::Aircraft)))
            .chain(f.aux_production.sea.iter().flat_map(|a|a.candidates.iter().map(|c|(c.ty,Product::Naval)))).collect(),
        committed: if AUTONOMOUS { session.runtime.committed_for(&f) } else { session.runtime.committed() },
        purchase_quotes,
        identities: Some(&identities),
        economy: session.economy,
        combat: session.combat,
        reinforce: session.reinforce,
        reserve: f.district.as_ref().and_then(|d| d.roster.as_ref()?.reserve),
        session: st.session,
        me: me.0,
        delegation: st.delegation,
    };
    let session = st.run.as_mut().unwrap();
    let review_fuel=client::budget_left();
    let expansion_sample=AUTONOMOUS&&(f.aux_production.expansion_recruit.is_some()||f.aux_production.expansion.is_some());
    let result = session.runtime.advance(&f, &mut writer);
    if AUTONOMOUS&&client::budget_left()>=MIN_BUDGET{
        for outcome in session.runtime.ability_outcomes().iter().filter(|o|o.at==now){
            client::log(&format!("skylyn ability-witness sent={} activation={} observed={} kind={:?} center={} effect={:?}",
                outcome.sent,outcome.launched,outcome.at,outcome.kind,outcome.center.cell.0,outcome.effect));
        }
    }
    if AUTONOMOUS&&client::budget_left()>=MIN_BUDGET{
        for o in session.runtime.long_game_regroup_outcomes().iter().filter(|o|o.at==now){
            client::log(&format!("skylyn regroup-witness sent={} observed={} actor={:?} type={} post={} result={:?}",
                o.sent,o.at,o.actor,o.ty,o.post.cell.0,o.result));
        }
    }
    if AUTONOMOUS&&client::budget_left()>=MIN_BUDGET&&(now%600<15
        ||f.aux_production.long_game.as_ref().is_some_and(|g|g.ore_probe.is_some())){
        client::log(&format!("skylyn long-game tick={} posture={:?} ore-panels={:?} shared-sight={} regroup-active={} report={:?}",
            now,session.runtime.long_game_posture(now),session.runtime.long_game_ore_status(now),
            session.runtime.long_game_recent(now).len(),session.runtime.long_game_priority().len(),result));
    }
    if expansion_sample&&client::budget_left()>=MIN_BUDGET{
        client::log(&format!("skylyn expansion-review tick={now} recruit={} plot={} before_writer={} after_writer={} report={result:?}",
            f.aux_production.expansion_recruit.is_some(),f.aux_production.expansion.is_some(),review_fuel,client::budget_left()));
    }
    session.identities = identities;
    match result {
        Report::Complete => {
            st.cancel();
            announce("SkyLyn: opening complete")
        }
        Report::Stopped(reason) => {
            st.cancel();
            announce(&format!("SkyLyn: {reason}"))
        }
        Report::Submitted => client::log("SkyLyn: opening submitted"),
        Report::Observed => client::log("SkyLyn: opening effect observed"),
        Report::Waiting => {}
    }
}
