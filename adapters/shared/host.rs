//! Shared seat projection. No partial census may authorize expenditure.
pub(super) struct Port<'a> {
    pub(super) identities: Option<&'a IdentityLedger>,
    pub(super) observed_front: Option<&'a skylyn::ra2::runtime::front::Front>,
    pub(super) economy: bool,
    pub(super) combat: bool,
    pub(super) reinforce: bool,
    pub(super) reserve: Option<i64>,
    pub(super) committed: i64,
    pub(super) me: i64,
    pub(super) session: u64,
    pub(super) delegation: Delegation,
}

#[path = "host/front.rs"]
mod front;
#[path = "host/reinforce.rs"]
mod reinforce;
#[path = "host/service.rs"]
mod service;
use super::*;
use skylyn::core::snapshot::{IdentityLedger, Incomplete, Scan, scan};
use skylyn::core::{Gateway, NativeReceipt};
use skylyn::ra2::runtime::reinforce::Product;
use skylyn::ra2::runtime::{
    Asset, HostSnapshot, Line, Offer, Order as Request, Report, Role, Runtime,
};
use std::collections::BTreeMap;
use vera20k_sdk::{CommandIssuer, Event, EventRecord};

pub(super) struct SuspendedOrders {
    viewer: i64,
    gateway: Gateway<Request>,
}
impl Session {
    pub(super) fn suspend(mut self) -> SuspendedOrders {
        SuspendedOrders {
            viewer: self.viewer,
            gateway: self.runtime.take_pending_orders(),
        }
    }

    pub(super) fn restore(&mut self, pending: Option<SuspendedOrders>) {
        if let Some(pending) = pending.filter(|p| p.viewer == self.viewer) {
            self.runtime.restore_pending_orders(pending.gateway);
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
}
pub(super) fn invalidate() {
    ROLES.with(|c| c.borrow_mut().clear());
    ARMY.with(|c| c.borrow_mut().clear());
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
    let t = client::get(me, Prop::Factory_Building_Type).ok()?;
    Some(
        match (
            client::get(me, Prop::Factory_Building_Queued).ok()?,
            client::get(me, Prop::Factory_Building_Ready).ok()?,
            t,
        ) {
            (0, 0, 0) => Line::Empty,
            (1, 0, t) if t != 0 => Line::Busy(t),
            (1, 1, t) if t != 0 => Line::Ready(t),
            _ => Line::Contested,
        },
    )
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
    let n = loop {
        pages += 1;
        if pages > 4 {
            return None;
        }
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        let (n, next) = read_page(&mut q, &mut page, after).ok()?;
        if n > 0 || next == 0 {
            break n;
        }
        if next == after {
            return None;
        }
        after = next;
    };
    page.get(..n)?
        .iter()
        .copied()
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
    let tactical = AUTONOMOUS && session.combat && (now / 15) % 2 == 1;
    let line = line(me)?;
    let own = pages::<32>(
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
    for raw in handles {
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        let unit = Techno(raw);
        if client::get(unit, Prop::HealthPercent).ok()? > 0 {
            rows.push((raw, client::get(unit, Prop::Type).ok()?));
        }
    }
    let front_contacts = if tactical && client::budget_left() >= FIND_RESERVE {
        front::contacts(me)
    } else {
        None
    };
    let stamp = identities
        .observe(
            st.session,
            now,
            u64::try_from(client::frame()).ok()?,
            rows.iter().copied(),
        )
        .ok()?;
    let mut objects = vec![];
    for &(raw, ty) in &rows {
        if client::budget_left() < MIN_BUDGET {
            return None;
        }
        let id = identities.own(raw)?.id;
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
        if st.delegation.allows_entity(domain, grouped(u)) {
            auth.allowed.insert((id, domain));
        }
        assets.push(Asset {
            id,
            ty,
            role,
            cell,
            ready,
        });
    }
    if line == Line::Empty
        && (st.run.as_ref()?.runtime.needs_offers(&assets)
            || AUTONOMOUS && !tactical && st.run.as_ref()?.runtime.idle() && now % 60 < 15)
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
                return None;
            }
            let t = TypeRef(raw);
            if let Role::Building(item) = classify(t)? {
                offers.push(Offer {
                    item,
                    product: raw,
                    cost: client::get(t, Prop::Cost).ok()?,
                    power: client::get(t, Prop::Power).ok()?,
                });
            }
        }
    }
    let mut target = None;
    if let Some((id, ty)) = st.run.as_ref()?.runtime.placing()
        && line == Line::Ready(ty)
        && let Some(a) = assets.iter().find(|a| a.id == id)
        && client::budget_left() >= MIN_BUDGET
    {
        target = site(me, ty, Cell(a.cell.0));
    }
    let cash = client::get(me, Prop::Money).ok()?;
    let district = if session.economy {
        let mut d = service::district(me, &assets, &auth, cash, !tactical)?;
        if st.run.as_ref()?.reinforce {
            d.roster = Some(reinforce::roster(
                me,
                &objects,
                !tactical
                    && (line == Line::Empty || AUTONOMOUS)
                    && assets.iter().any(|a| {
                        a.role
                            == Role::Building(skylyn::ra2::l0::plan_policy::BuildPlanItem::Weapons)
                            && a.ready
                    })
                    && (d.vehicle == Line::Empty || AUTONOMOUS)
                    && assets.iter().any(|a| a.role == Role::Truck),
            )?)
        }
        Some(d)
    } else {
        None
    };
    let front = if st.run.as_ref()?.combat
        && (!AUTONOMOUS || tactical && front_contacts.is_some() && client::budget_left() >= 230_000)
    {
        front::survey(
            me,
            st.delegation,
            &assets,
            district.as_ref()?.roster.as_ref()?,
            &mut auth,
            front_contacts,
        )
    } else {
        None
    };
    if u64::try_from(client::frame()).ok()? != stamp.tick {
        return None;
    }
    Some(HostSnapshot {
        stamp,
        own_handles: rows.into_iter().map(|(handle, _)| handle).collect(),
        own_pages: page_count,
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
        let u = Techno(id.native);
        let domain = if matches!(
            cmd,
            Request::FallBack { .. }
                | Request::Attack { .. }
                | Request::Scout { .. }
                | Request::Advance { .. }
                | Request::Deploy { .. }
                | Request::Harvest { .. }
        ) {
            Domain::Forces
        } else {
            Domain::Production
        };
        if id.session != self.session
            || client::budget_left() < MIN_BUDGET
            || client::get(u, Prop::Owner) != Ok(me.0)
            || client::get(u, Prop::OnMap) != Ok(1)
            || !client::get(u, Prop::HealthPercent).is_ok_and(|hp| hp > 0)
            || !self.delegation.allows_entity(domain, grouped(u))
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
        let role = classify(TypeRef(t));
        let product = match *cmd {
            Request::Train(_, kind) | Request::Collect(_, kind) => Some(kind),
            _ => None,
        };
        if matches!(cmd, Request::Harvest { .. }) && !self.economy {
            return false;
        }
        if product.is_some_and(|kind| {
            if kind == Product::Miner {
                !self.economy
            } else {
                !self.reinforce
            }
        }) {
            return false;
        }
        let expected = product.map_or(Role::Yard, |p| Role::Building(p.factory()));
        let mobile_line = |kind| {
            if kind == Product::Infantry {
                reinforce::infantry(me)
            } else {
                service::vehicle(me)
            }
        };
        let matches_product = |ty, kind| {
            if kind == Product::Miner {
                classify(TypeRef(ty)) == Some(Role::Truck)
            } else {
                reinforce::profile(TypeRef(ty)).is_some_and(|p| p.0 == kind)
            }
        };
        if domain == Domain::Production
            && (role != Some(expected) || client::get(u, Prop::UnderConstruction) != Ok(0))
        {
            return false;
        }
        let units = [u];
        let order = match *cmd {
            Request::FallBack { ty, post }
                if self.combat && t == ty && front::withdrawal(u, TypeRef(t), post) =>
            {
                Order::move_to(&units, Cell(post.cell.0))
            }
            Request::Attack { ty, goal }
                if self.combat
                    && ty == t
                    && client::get(u, Prop::Target) == Ok(goal.target)
                    && client::get(u, Prop::TargetInRange) == Ok(1)
                    && front::valid(me, u, TypeRef(t), goal, self.observed_front) =>
            {
                Order::attack(&units, Techno(goal.target))
            }
            Request::Scout { ty, cell }
                if AUTONOMOUS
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
                if self.combat
                    && ty == t
                    && front::valid(me, u, TypeRef(t), goal, self.observed_front) =>
            {
                Order::attack_move(&units, Cell(goal.cell.0))
            }
            Request::Deploy { from, into, at }
                if t == from
                    && role == Some(Role::Maker(into))
                    && idle(u)
                    && client::get(u, Prop::Cell) == Ok(at.0)
                    && line(me) == Some(Line::Empty) =>
            {
                Order::deploy_mcv(&units)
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
                Order::take_product(if kind == Product::Infantry { 2 } else { 3 })
            }
            Request::Queue(ty) | Request::Train(ty, _)
                if (AUTONOMOUS && product.is_some() || line(me) == Some(Line::Empty))
                    && product.is_none_or(|kind| {
                        mobile_line(kind) == Some(Line::Empty) && matches_product(ty, kind)
                    })
                    && buildable(
                        ty,
                        Find::types(TypeRef(ty))
                            .seen_by(me)
                            .where_prop(Prop::Buildable, Op::Eq, 1),
                    )
                    && client::get(TypeRef(ty), Prop::Cost).is_ok_and(|cost| {
                        let floor = match product {
                            Some(Product::Infantry | Product::Armor) => self.reserve,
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
            Request::Place(ty, c)
                if line(me) == Some(Line::Ready(ty))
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
        client::budget_left() >= MIN_BUDGET && send(me, &order)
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
    st.run.as_mut().unwrap().next = now.saturating_add(15);
    let mut identities = st.run.as_ref().unwrap().identities.clone();
    let fuel_before = client::budget_left();
    let Some(mut f) = survey(st, me, now, &mut identities) else {
        let session = st.run.as_mut().unwrap();
        session.skipped_snapshots += 1;
        if AUTONOMOUS && now % 600 < 15 {
            client::log("skylyn incomplete survey");
        }
        return;
    };
    if AUTONOMOUS && client::budget_left() < 225_000 {
        f.front = None;
    }
    if AUTONOMOUS && client::budget_left() < 155_000 {
        st.run.as_mut().unwrap().skipped_snapshots += 1;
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
    let mut writer = Port {
        observed_front: f.front.as_ref(),
        committed: session.runtime.committed(),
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
    let result = session.runtime.advance(&f, &mut writer);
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
