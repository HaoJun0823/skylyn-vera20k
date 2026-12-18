//! Opt-in movement and autonomous base opening. Submission occurs on render only.
#[path = "../../shared/host.rs"]
mod host;
use host::Port;
fn unselected(u: Techno) -> bool {
    client::get(u, Prop::Selected) == Ok(0)
}
fn current_grant(me:House,planned:Delegation)->Option<Delegation>{
    (allowed_viewer()==Some(me)).then_some(planned)
}
fn send(me:House,order:&Order,actor:Techno,domain:Domain,planned:Delegation,dual:bool)->bool{
    if !seat::current(planned,current_grant(me,planned),domain,grouped(actor))
        ||dual&&!planned.domain_enabled(Domain::Production){return false;}
    Client::order(order).is_ok()
}
const OPEN: &str = "SkyLynOpening";
use skylyn::{
    core::{
        ActorId, Authority, CommandSink, Delegation, Domain, Fact, GroupScope, TaskId, TaskState,
    },
    ra2::{Action, CellKey, Controller, Goal, Intent, Mode, UnitFacts, World, l0, lifecycle},
};
use std::{cell::RefCell,collections::BTreeMap};
use skylyn::ra2::runtime::seat;
use vera20k_sdk::client;
use vera20k_sdk::client::prelude::*;
use vera20k_sdk::{Category, CommandIssuer, Event, Find, Op, Order};

const ARM: &str = "SkyLynMoveProbe";
const CANCEL: &str = "SkyLynCancelProbe";
const SCOPE: &str = "SkyLynGroupScope";
const MIN_BUDGET: i32 = 90_000;
const MAX_SCAN_PAGES: u16 = 16;
const HOLD: &str = "SkyLynManualHold";

#[derive(Clone)]
struct Request {
    actor: ActorId,
    viewer: i64,
    goal: Goal,
    expires: u64,
}
struct State {
    session: u64,
    epoch: u64,
    delegation: Delegation,
    brain: Controller,
    pending: Option<Request>,
    active: Option<(ActorId, TaskId, i64)>,
    last_frame: Option<u64>,
    run: Option<host::Session>,
    suspended: BTreeMap<i64,host::SuspendedOrders>,
    protected:seat::ManualHolds,
    hold_key:i32,
    front_key: i32,
    reinforce_key: i32,
    economy_key: i32,
    open_key: i32,
    arm_key: i32,
    cancel_key: i32,
    scope_key: i32,
}
impl Default for State {
    fn default() -> Self {
        Self {
            session: 1,
            epoch: 1,
            delegation: Delegation::default(),
            brain: Controller::default(),
            pending: None,
            active: None,
            last_frame: None,
            run: None,
            suspended:BTreeMap::new(),
            protected:Default::default(),
            hold_key:-1,
            front_key: -1,
            reinforce_key: -1,
            economy_key: -1,
            open_key: -1,
            arm_key: -1,
            cancel_key: -1,
            scope_key: -1,
        }
    }
}
impl State {
    fn cancel(&mut self) {
        self.brain.cancel_all();
        self.pending = None;
        self.active = None;
        self.epoch = self.epoch.saturating_add(1);
        self.delegation.forces = false;
        self.delegation.production = false;
        self.delegation.abilities = false;
        if let Some(session) = self.run.take() {
            self.suspended.insert(session.viewer,session.suspend());
        }
        // No Stop: cancelling the controller does not undo an admitted native action.
    }
}
thread_local! { static STATE:RefCell<State>=RefCell::new(State::default()); }

fn announce(s: &str) {
    let _ = Local::show_message(s, 0);
}
fn allowed_viewer() -> Option<House> {
    let me = Client::viewer();
    if me.0 == NO_HANDLE
        || Client::is_spectator()
        || client::get(Global, Prop::AutomationAllowed) != Ok(1)
        || client::get(me, Prop::IsDefeated) != Ok(0)
    {
        None
    } else {
        Some(me)
    }
}
fn grouped(obj: Techno) -> Option<bool> {
    match client::get(obj, Prop::ControlGroup).ok()? {
        -1 => Some(false),
        0..=9 => Some(true),
        _ => None,
    }
}
fn read_unit(me: House, id: ActorId, delegation: &Delegation) -> Option<UnitFacts> {
    let obj = Techno(id.native);
    if client::get(obj, Prop::Owner).ok()? != me.0
        || client::get(obj, Prop::OnMap).ok()? != 1
        || client::get(obj, Prop::HealthPercent).ok()? <= 0
        || !delegation.allows_entity(Domain::Forces, grouped(obj))
    {
        return None;
    }
    let ty = TypeRef(client::get(obj, Prop::Type).ok()?);
    if ty.0 == NO_HANDLE {
        return None;
    }
    let cat = client::get(ty, Prop::Category).ok();
    let mobile = cat.map(|c| {
        c == Category::Infantry as i64
            || c == Category::Vehicle as i64
            || c == Category::Aircraft as i64
    });
    let speed = client::get(ty, Prop::Speed).ok();
    let movement = l0::native_mobility(mobile, speed);
    let cell = Cell(client::get(obj, Prop::Cell).ok()?);
    if cell.0 == NO_HANDLE {
        return None;
    }
    Some(UnitFacts {
        position: Fact::Known(CellKey(cell.0)),
        xy: Some((cell.x() as i32, cell.y() as i32)),
        movement,
    })
}
fn snapshot(st: &State, id: ActorId, viewer: i64, now: u64) -> World {
    let mut world = World {
        tick: now,
        authority: Authority {
            epoch: st.epoch,
            ..Authority::default()
        },
        ..World::default()
    };
    if let Some(me) = allowed_viewer().filter(|me| me.0 == viewer) {
        if id.session == st.session && !st.protected.contains(viewer,id.native) {
            if let Some(facts) = read_unit(me, id, &st.delegation) {
                world.authority.allowed.insert((id, Domain::Forces));
                world.actors.insert(id, facts);
            }
        }
    }
    // Scope-only lifecycle: this is the complete grant for the single
    // explicitly armed probe, NOT a complete house census or strategy frame.
    // Actual player COMMANDED events still cancel synchronously in the adapter.
    world.assist = Some(lifecycle::Frame {
        observed_at: now,
        session: st.session,
        complete_scope: Fact::Known(true),
        released: Default::default(),
        census: None,
        strategy: None,
    });
    world
}
/// Only one explicitly selected own unit is accepted. Truncated enumeration
/// never masquerades as a complete selection.
fn selected_actors(me:House)->Option<Vec<i64>>{
    use skylyn::core::snapshot::{scan,Incomplete};
    let now=client::frame();
    let mut find=Find::objects().owned_by(me).where_prop(Prop::OnMap,Op::Eq,1);
    let rows=scan::<128>(MAX_SCAN_PAGES,|after,page|{
        if client::budget_left()<MIN_BUDGET{return Err(Incomplete::Budget);}
        client::find_page(&mut find,page,after).map_err(|_|Incomplete::Host)
    }).complete().ok()?;
    let mut selected=Vec::new();
    for raw in rows{
        if client::budget_left()<MIN_BUDGET{return None;}
        let obj=Techno(raw);
        match client::get(obj,Prop::Selected){
            Ok(0)=>{},
            Ok(1) if client::get(obj,Prop::Owner)==Ok(me.0)=>selected.push(raw),
            _=>return None,
        }
    }
    (client::frame()==now&&allowed_viewer()==Some(me)).then_some(selected)
}
fn selected_one(me:House)->Option<Techno>{
    let selected=selected_actors(me)?;
    (selected.len()==1).then(||Techno(selected[0]))
}
/// L4 movement execution. The writer is private to this adapter. No method
/// other than Native is implemented; fixture flight/burrow edges aren't
/// automatically mapped to native actions.
impl CommandSink<Action> for Port<'_> {
    fn submit(&mut self, id: ActorId, action: &Action) -> bool {
        let Some(me) = allowed_viewer().filter(|h| h.0 == self.me) else {
            return false;
        };
        if id.session != self.session || self.protected.contains(&id.native) || u64::try_from(client::frame()).ok()!=Some(self.frame) || client::budget_left() < MIN_BUDGET {
            return false;
        }
        let Some(facts) = read_unit(me, id, &self.delegation) else {
            return false;
        };
        if !facts
            .movement
            .known()
            .is_some_and(|m| m.contains(&Mode::Native))
        {
            return false;
        }
        match action {
            Action::Move {
                to,
                mode: Mode::Native,
            } if to.0 != NO_HANDLE => {
                let result = send(me, &Order::move_to(&[Techno(id.native)], Cell(to.0)),Techno(id.native),Domain::Forces,self.delegation,false);
                client::log(&format!(
                    "skylyn move submit: {}",
                    if result { "submitted" } else { "rejected" }
                ));
                result
            }
            _ => false,
        }
    }
}
fn start() {
    host::invalidate();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let session = st.session.saturating_add(1);
        *st = State {
            session,
            ..State::default()
        };
        let _ = Local::register_hotkey(ARM, "Ctrl+Alt+M");
        let cancellable = Local::register_hotkey(CANCEL, "Ctrl+Alt+X").is_ok()
            && Hotkey::id(CANCEL).is_ok_and(|id| id >= 0);
        let _ = Local::register_hotkey(SCOPE, "Ctrl+Alt+G");
        if cancellable&&Local::register_hotkey(HOLD,"Ctrl+Alt+H").is_ok(){
            st.hold_key=Hotkey::id(HOLD).unwrap_or(-1);
        }
        if cancellable && Local::register_hotkey("SkyLynEconomy", "Ctrl+Alt+E").is_ok() {
            st.economy_key = Hotkey::id("SkyLynEconomy").unwrap_or(-1);
        }
        if cancellable && Local::register_hotkey("SkyLynReinforce", "Ctrl+Alt+R").is_ok() {
            st.reinforce_key = Hotkey::id("SkyLynReinforce").unwrap_or(-1);
        }
        if cancellable && Local::register_hotkey("SkyLynFront", "Ctrl+Alt+F").is_ok() {
            st.front_key = Hotkey::id("SkyLynFront").unwrap_or(-1);
        }
        if cancellable && Local::register_hotkey(OPEN, "Ctrl+Alt+B").is_ok() {
            st.open_key = Hotkey::id(OPEN).unwrap_or(-1);
        } else {
            announce("SkyLyn opening key unavailable");
        }
        st.arm_key = Hotkey::id(ARM).unwrap_or(-1);
        st.cancel_key = Hotkey::id(CANCEL).unwrap_or(-1);
        st.scope_key = Hotkey::id(SCOPE).unwrap_or(-1);
    });
    client::log("SkyLyn: disarmed");
}
fn on_hotkey(e: &ClientEventRecord) {
    STATE.with(|state| {
        let mut st = state.borrow_mut();
        if st.cancel_key >= 0 && e.id == st.cancel_key {
            st.cancel();
            announce("SkyLyn: cancelled; no new orders");
            return;
        }
        if st.hold_key>=0&&e.id==st.hold_key{
            let Some(me)=allowed_viewer()else{return;};
            let Some(selected)=selected_actors(me)else{
                announce("SkyLyn: incomplete selection; manual holds unchanged");return;
            };
            let Some(held)=st.protected.toggle(me.0,&selected)else{
                announce("SkyLyn: select units to reserve or release");return;
            };
            // Cancel live grants without issuing Stop; already queued effects
            // remain in same-house recovery. Holds persist through rearming.
            st.cancel();
            announce(if held{"SkyLyn: selected units reserved for player"}
                else{"SkyLyn: selected holds released; rearm explicitly"});
            return;
        }
        if st.scope_key >= 0 && e.id == st.scope_key {
            st.cancel();
            st.delegation.group_scope = match st.delegation.group_scope {
                GroupScope::Inside => GroupScope::Outside,
                GroupScope::Outside => GroupScope::Inside,
            };
            announce(match st.delegation.group_scope {
                GroupScope::Inside => "SkyLyn: grouped only",
                GroupScope::Outside => "SkyLyn: ungrouped only",
            });
            return;
        }
        let combat = st.front_key >= 0 && e.id == st.front_key;
        let reinforce = combat || st.reinforce_key >= 0 && e.id == st.reinforce_key;
        let economy = reinforce || st.economy_key >= 0 && e.id == st.economy_key;
        if economy || st.open_key >= 0 && e.id == st.open_key {
            if st.run.is_some() {
                st.cancel();
                announce("SkyLyn: opening cancelled");
                return;
            }
            if st.active.is_some() || st.pending.is_some() {
                announce("SkyLyn: cancel movement first");
                return;
            }
            let Some(me) = allowed_viewer() else {
                announce("SkyLyn: automation not allowed");
                return;
            };
            let Ok(now) = u64::try_from(client::frame()) else {
                return;
            };
            st.cancel();
            st.session=st.session.saturating_add(1);
            st.delegation.forces = true;
            st.delegation.production = true;
            st.run = Some(host::Session {
                identities: Default::default(),
                skipped_snapshots: 0,
                economy,
                combat,
                reinforce,
                viewer: me.0,
                next: now,
                expires: now.saturating_add(10800),
                runtime: skylyn::ra2::runtime::Runtime::new(now, st.session, st.epoch),
            });
            let suspended = st.suspended.remove(&me.0);
            st.run.as_mut().unwrap().restore(suspended);
            announce(if combat {
                "SkyLyn: economy, production and ground combat delegated. Ctrl+Alt+X cancels"
            } else if reinforce {
                "SkyLyn: economy and ground production delegated. Ctrl+Alt+X cancels"
            } else if economy {
                "SkyLyn: opening, miner orders and replacement delegated. Ctrl+Alt+X cancels"
            } else {
                "SkyLyn: MCV and building queue delegated. Ctrl+Alt+X cancels"
            });
            return;
        }
        if st.run.is_some() {
            return;
        }
        if st.arm_key < 0 || e.id != st.arm_key {
            return;
        }
        if st.pending.is_some() || st.active.is_some() {
            announce("SkyLyn: cancel the current probe first");
            return;
        }
        let Some(me) = allowed_viewer() else {
            announce("SkyLyn: automation not allowed");
            return;
        };
        let Some(unit) = selected_one(me) else {
            announce("SkyLyn: select exactly one own unit");
            return;
        };
        if st.protected.contains(me.0,unit.0){
            announce("SkyLyn: held unit; release with Ctrl+Alt+H first");return;
        }
        let Ok(target) = Cursor::cell() else {
            return;
        };
        if target.0 == NO_HANDLE {
            return;
        }
        let Ok(now) = u64::try_from(client::frame()) else {
            return;
        };
        let id = ActorId {
            session: st.session,
            native: unit.0,
            incarnation: 0,
        };
        // Probe uses current SDK identity only; no transformation/capture
        // tracking is attempted. The manual one-task grant ends on any loss
        // of visibility/control of this own entity.
        let grant = Delegation {
            forces: true,
            ..st.delegation
        };
        if !read_unit(me, id, &grant)
            .and_then(|u| u.movement.known().cloned())
            .is_some_and(|m| m.contains(&Mode::Native))
        {
            announce("SkyLyn: unit not authorized or mobility unknown");
            return;
        }
        st.delegation = grant;
        st.pending = Some(Request {
            actor: id,
            viewer: me.0,
            goal: Goal::Reach {
                cell: CellKey(target.0),
                xy: (target.x() as i32, target.y() as i32),
            },
            expires: now.saturating_add(60),
        });
        announce("SkyLyn: move intent armed");
    });
}
fn on_sim_event(e: &ClientEventRecord) {
    let Some(sim) = e.sim_event() else {
        return;
    };
    STATE.with(|state| {
        if let Some(session) = state.borrow_mut().run.as_mut() {
            session.receipt(sim, CommandIssuer::ClientModule);
        }
    });
    // This one-task probe yields to explicit player input at the host boundary,
    // not inside Actor's policy. An event is not a correlated attempt receipt.
    if sim.kind == Event::COMMANDED && CommandIssuer::from_id(sim.id) == Some(CommandIssuer::Player)
    {
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            if st.run.as_ref().is_some_and(|o| o.viewer == sim.house) {
                // The native event is per actor when subject is nonzero.
                // A house-wide order still yields the entire opening.
                if sim.subject!=NO_HANDLE&&allowed_viewer()==Some(House(sim.house))
                    &&client::get(Techno(sim.subject),Prop::Owner)==Ok(sim.house){
                    st.protected.reserve(sim.house,sim.subject);
                }
                st.cancel();
                announce("SkyLyn: player control");
                return;
            }
            let matches = st
                .pending
                .as_ref()
                .is_some_and(|r| r.actor.native == sim.subject && r.viewer == sim.house)
                || st
                    .active
                    .is_some_and(|(id, _, viewer)| id.native == sim.subject && viewer == sim.house);
            if matches {
                if sim.subject!=NO_HANDLE&&allowed_viewer()==Some(House(sim.house))
                    &&client::get(Techno(sim.subject),Prop::Owner)==Ok(sim.house){
                    st.protected.reserve(sim.house,sim.subject);
                }
                st.cancel();
            }
        });
    }
}
fn render(_dt: f32, _alpha: f32) {
    let Ok(now) = u64::try_from(client::frame()) else {
        return;
    };
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.last_frame.is_some_and(|t| now < t) {
            st.cancel();
            st.suspended.clear();
            st.protected.clear_match();
            st.session = st.session.saturating_add(1);
            st.brain = Controller::default();
        }
        st.last_frame = Some(now);
        if st.run.is_some() {
            host::tick(&mut st, now);
            return;
        }
        if st.pending.is_none() && st.active.is_none() {
            return;
        }
        if allowed_viewer().is_none() {
            st.cancel();
            return;
        }
        if client::budget_left() < MIN_BUDGET {
            return;
        }
        if let Some(req) = st.pending.take() {
            if now >= req.expires {
                st.cancel();
                return;
            }
            let world = snapshot(&st, req.actor, req.viewer, now);
            let intent = Intent {
                goal: req.goal,
                candidates: vec![req.actor],
                deadline: now.saturating_add(600),
                no_progress_limit: 180,
            };
            match st.brain.plan(intent, &world) {
                Ok(task) => st.active = Some((req.actor, task, req.viewer)),
                Err(_) => {
                    st.cancel();
                    announce("SkyLyn: cannot assign move");
                    return;
                }
            }
        }
        let Some((id, task, viewer)) = st.active else {
            return;
        };
        let world = snapshot(&st, id, viewer, now);
        let protected=st.protected.for_house(viewer);
        let mut writer = Port {
            frame:now,
            protected:&protected,
            expansion_recruit:None,
            observed_expansion:None,
            initial_sites:&[],
            observed_long_game:None,
            observed_ability:None,
            ability_hazards:Vec::new(),
            ability_protected:std::collections::BTreeSet::new(),
            observed_economy:None,
            observed_maintenance:None,
            observed_ground_ops:None,
            observed_hospital:None,
            observed_theater:None,
            observed_specialists: None,
            blocked_specialist: Vec::new(),
            specialist_quote: None,
            observed_mobility: None,
            observed_front: None,
            defense_preflight: Default::default(),
            regional_preflight:None,
            shipyard_preflight:None,
            auxiliary_quotes:Vec::new(),
            committed: 0,
            purchase_quotes: Default::default(),
            identities: None,
            economy: false,
            combat: false,
            reinforce: false,
            reserve: None,
            me: viewer,
            session: st.session,
            delegation: st.delegation,
        };
        st.brain.update(&world, &mut writer, 1);
        let result = st.brain.l2.task(task).map(|t| t.state);
        if let Some(status) = result.filter(|state| !state.active()) {
            announce(match status {
                TaskState::Satisfied => "SkyLyn: observed destination reached",
                TaskState::Cancelled => "SkyLyn: delegation released",
                _ => "SkyLyn: move not confirmed by deadline or progress",
            });
            st.cancel();
        }
    });
}
vera20k_sdk::on_start!(start);
vera20k_sdk::on_render!(render);
vera20k_sdk::on_client_event!(
    ClientEvent::Hotkey => on_hotkey,
    ClientEvent::SimEvent => on_sim_event,
);

const AUTONOMOUS: bool = false;
