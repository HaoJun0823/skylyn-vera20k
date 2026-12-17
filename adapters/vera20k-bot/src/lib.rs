//! Simulation seat. No client imports and no privileged simulation actions.

use skylyn::{
    core::{ActorId, Authority, CommandSink, Delegation, Domain, Fact},
    ra2::CellKey,
};
use std::cell::RefCell;
use vera20k_sdk::{Category, Event, EventRecord, Find, NO_HANDLE, Op, Order, Trigger, prelude::*};
#[path = "../../shared/host.rs"]
mod host;
#[cfg(feature = "host-probes")]
mod probe;
const MIN_BUDGET: i32 = 90000;
mod client {
    use vera20k_sdk::{Find, Rules, Status};
    pub use vera20k_sdk::{budget_left, frame, get, log, lookup, name_of};
    pub fn rules_get<'a>(s: &str, k: &str, b: &'a mut [u8]) -> Result<&'a str, Status> {
        Rules::get(s, k, b)
    }
    pub fn find_page(q: &mut Find, o: &mut [i64], a: i64) -> Result<(usize, i64), Status> {
        q.page(o, a)
    }
}
fn allowed_viewer() -> Option<House> {
    let h = House(client::get(Global, Prop::SeatHouse).ok()?);
    (h.0 != NO_HANDLE
        && client::get(h, Prop::IsDefeated) == Ok(0)
        && client::get(h, Prop::ControlDomains).is_ok_and(|bits| bits & 3 == 3))
    .then_some(h)
}
fn unselected(_: Techno) -> bool {
    true
}
fn grouped(_: Techno) -> Option<bool> {
    Some(false)
}
fn announce(s: &str) {
    client::log(s)
}
fn send(h: House, order: &Order) -> bool {
    if allowed_viewer() != Some(h) {
        return false;
    }
    let ok = h.order(order).is_ok();
    client::log(if ok { "skylyn sent" } else { "skylyn rejected" });
    ok
}
#[derive(Default)]
struct State {
    session: u64,
    epoch: u64,
    delegation: Delegation,
    run: Option<host::Session>,
    suspended: Option<host::SuspendedOrders>,
    last: Option<u64>,
    subscribed: bool,
    #[cfg(feature = "host-probes")]
    probe_events: u8,
}
impl State {
    fn cancel(&mut self) {
        if let Some(session) = self.run.take() {
            self.suspended = Some(session.suspend());
        }
        self.epoch = self.epoch.saturating_add(1);
    }
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
const REFUSED: i32 = 1;
const ACCEPTED: i32 = 2;
fn receipt(e: &EventRecord) {
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        #[cfg(feature = "host-probes")]
        if st.probe_events < 8 {
            st.probe_events += 1;
            client::log(&format!(
                "phase2 U01 frame={} event={} house={} subject={} command={} id={} value2={}",
                e.frame, e.kind, e.house, e.subject, e.value, e.id, e.value2
            ));
        }
        if let Some(s) = st.run.as_mut().filter(|s| s.viewer == e.house) {
            s.receipt(e, vera20k_sdk::CommandIssuer::SimModule);
        }
    });
}
fn tick() {
    let Ok(now) = u64::try_from(vera20k_sdk::frame()) else {
        return;
    };
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let Some(me) = allowed_viewer() else {
            if st.run.is_some() {
                st.cancel()
            }
            return;
        };
        if st.last.is_some_and(|t| t > now) || st.run.as_ref().is_some_and(|s| s.viewer != me.0) {
            st.cancel();
        }
        if st.last.is_some_and(|t| t > now) {
            st.suspended = None;
        }
        st.last = Some(now);
        if !st.subscribed {
            for (event, key) in [(Event::ORDER_REFUSED, 1), (Event::COMMANDED, 2)] {
                let registration = Trigger::on(event).house(me).enqueue(key).done();
                #[cfg(feature = "host-probes")]
                client::log(&format!(
                    "phase2 U01 subscribe event={event} accepted={}",
                    registration.is_ok()
                ));
                let _ = registration;
            }
            st.subscribed = true;
        }
        if st.run.is_none() {
            host::invalidate();
            st.session = st.session.saturating_add(1);
            st.delegation = Delegation {
                production: true,
                forces: true,
                ..Default::default()
            };
            st.run = Some(host::Session {
                identities: Default::default(),
                skipped_snapshots: 0,
                viewer: me.0,
                combat: true,
                reinforce: true,
                economy: true,
                expires: u64::MAX,
                next: now,
                runtime: skylyn::ra2::runtime::Runtime::new(now, st.session, st.epoch),
            });
            let suspended = st.suspended.take();
            st.run.as_mut().unwrap().restore(suspended);
            announce("skylyn seat active");
        }
        host::tick(&mut st, now);
        #[cfg(feature = "host-probes")]
        probe::sample(me, now);
    });
}
vera20k_sdk::on_frame!(every = 5, tick);
vera20k_sdk::on_events!(REFUSED => receipt,ACCEPTED => receipt);

const AUTONOMOUS: bool = true;
