//! Simulation seat. No client imports and no privileged simulation actions.

use skylyn::{
    core::{ActorId, Authority, CommandSink, Delegation, Domain, Fact},
    ra2::CellKey,
};
use std::{cell::RefCell,collections::{BTreeMap,BTreeSet}};
use skylyn::ra2::runtime::seat;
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
        && client::get(h, Prop::IsDefeated) == Ok(0))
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
fn native_grant(h:House)->Option<Delegation>{
    if allowed_viewer()!=Some(h){return None;}
    seat::delegation(client::get(h,Prop::ControlDomains).ok()?)
}
fn current_grant(h:House,planned:Delegation)->Option<Delegation>{
    native_grant(h).filter(|live|*live==planned)
}
fn send(h:House,order:&Order,actor:Techno,domain:Domain,planned:Delegation,dual:bool)->bool{
    // The host's seat gate is not a substitute for the guest's domain grant.
    // Re-read at the last possible point, after all expensive preflight reads.
    let live=native_grant(h);
    if !seat::current(planned,live,domain,grouped(actor))
        ||dual&&!planned.domain_enabled(Domain::Production){return false;}
    let ok=h.order(order).is_ok();
    client::log(if ok{"skylyn sent"}else{"skylyn rejected"});
    ok
}
#[derive(Default)]
struct State {
    session: u64,
    epoch: u64,
    delegation: Delegation,
    run: Option<host::Session>,
    suspended: BTreeMap<i64,host::SuspendedOrders>,
    protected: seat::ManualHolds,
    last: Option<u64>,
    subscribed:BTreeSet<i64>,
    event_flags:BTreeMap<i64,(bool,bool,bool)>,
    #[cfg(feature = "host-probes")]
    probe_events: u8,
}
impl State {
    fn cancel(&mut self) {
        if let Some(session) = self.run.take() {
            self.suspended.insert(session.viewer,session.suspend());
        }
        self.epoch = self.epoch.saturating_add(1);
    }
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::default());}
const REFUSED: i32 = 1;
const ACCEPTED: i32 = 2;
const ENTERED:i32=3;
const EXITED:i32=4;
const SPIED:i32=5;
const LAUNCHED:i32=6;
fn launched(e:&EventRecord){
    let Ok(seat)=client::get(Global,Prop::SeatHouse)else{return;};
    let me=House(seat);
    let Ok(at)=u64::try_from(e.frame)else{return;};
    if me.0==NO_HANDLE||e.kind!=Event::SUPER_WEAPON_LAUNCHED||e.house!=me.0{return;}
    STATE.with(|cell|{
        let mut st=cell.borrow_mut();
        if st.last.is_some_and(|last|u64::try_from(client::frame()).is_ok_and(|now|now<last)){return;}
        if let Some(s)=st.run.as_mut().filter(|s|s.viewer==me.0){
            s.runtime.ability_event(at,e.id,e.cell);
        }else if let Some(s)=st.suspended.get_mut(&me.0){
            s.ability_event(me.0,at,e.id,e.cell);
        }
    });
}
// Event ingestion is observation only. Use the actual native SeatHouse
// even if current write delegation has been revoked; exact pending pair
// and house still gate attribution. Never issue new actions here.
fn spied(e:&EventRecord){
    let Ok(seat)=client::get(Global,Prop::SeatHouse)else{return;};
    let me=House(seat);
    let Ok(at)=u64::try_from(e.frame)else{return;};
    // Native spy may already have been removed when the event is queued.
    if me.0==NO_HANDLE||e.kind!=Event::SPIED_BY||e.house!=me.0{return;}
    STATE.with(|cell|{
        let mut st=cell.borrow_mut();
        if st.last.is_some_and(|last|u64::try_from(client::frame()).is_ok_and(|now|now<last)){return;}
        if let Some(s)=st.run.as_mut().filter(|s|s.viewer==me.0){
            s.runtime.spy_event(at,e.subject,e.other);
        }else if let Some(s)=st.suspended.get_mut(&me.0){
            s.spy_event(me.0,at,e.subject,e.other);
        }
    });
}
fn transfer(e:&EventRecord){
    use skylyn::ra2::runtime::specialist::{Transfer,TransferEvent};
    let Ok(seat)=client::get(Global,Prop::SeatHouse)else{return;};
    let me=House(seat);
    let Ok(at)=u64::try_from(e.frame)else{return;};
    let kind=match e.kind{Event::TRANSPORT_ENTERED=>Transfer::Entered,Event::TRANSPORT_EXITED=>Transfer::Exited,_=>return};
    if (e.value2!=1&&(e.value2!=0||e.value!=1))||me.0==NO_HANDLE||e.house!=me.0
        ||client::get(Techno(e.subject),Prop::Owner)!=Ok(me.0)
        ||e.value2==0&&client::get(Techno(e.other),Prop::Owner)!=Ok(me.0){return;}
    let event=TransferEvent{at,kind,passenger:e.subject,carrier:e.other,space:e.value,garrison:e.value2==1};
    STATE.with(|cell|{
        let mut st=cell.borrow_mut();
        if st.last.is_some_and(|last|u64::try_from(client::frame()).is_ok_and(|now|now<last)){return;}
        if let Some(s)=st.run.as_mut().filter(|s|s.viewer==me.0){
            s.runtime.transport_event(event);
        }else if let Some(s)=st.suspended.get_mut(&me.0){
            s.transport_event(me.0,event);
        }
    });
}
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
        // Detect rewind even when all domains or the seat itself are unavailable.
        if st.last.is_some_and(|t|t>now){
            st.cancel();
            st.suspended.clear();
            st.subscribed.clear();
            st.event_flags.clear();
            st.protected.clear_match();
            host::invalidate();
        }
        st.last=Some(now);
        let Some(me)=allowed_viewer()else{
            if st.run.is_some(){st.cancel();}
            st.delegation=Delegation::default();
            return;
        };
        let Some(grant)=native_grant(me)else{
            if now % 600 < 5 {
                client::log(&format!("skylyn native grant unavailable frame={now} raw={:?}",client::get(me,Prop::ControlDomains)));
            }
            if st.run.is_some(){st.cancel();}
            st.delegation=Delegation::default();
            return;
        };
        // Changes in *any* domain revoke the old proposal epoch. Retain only
        // same-house observational obligations; no old task leases survive.
        if st.run.as_ref().is_some_and(|s|s.viewer!=me.0)||st.delegation!=grant{
            if st.run.is_some(){st.cancel();}
            st.delegation=grant;
        }
        if !(grant.production||grant.forces||grant.abilities){return;}
        if st.subscribed.insert(me.0) {
            for (event, key) in [(Event::ORDER_REFUSED, REFUSED), (Event::COMMANDED, ACCEPTED)] {
                let registration = Trigger::on(event).house(me).enqueue(key).done();
                #[cfg(feature = "host-probes")]
                client::log(&format!(
                    "phase2 U01 subscribe event={event} accepted={}",
                    registration.is_ok()
                ));
                let _ = registration;
            }
        }
        if !st.event_flags.contains_key(&me.0){
            // The garrison may still be civilian at entry/ejection publication.
            // Ordinary cargo still requires both owners in transfer(); the new
            // garrison route accepts only exact pending passenger/site pairs.
            let entered=Trigger::on(Event::TRANSPORT_ENTERED).house(me).where_prop(Prop::Owner,Op::Eq,me.0).enqueue(ENTERED).done().is_ok();
            let exited=Trigger::on(Event::TRANSPORT_EXITED).house(me).where_prop(Prop::Owner,Op::Eq,me.0).enqueue(EXITED).done().is_ok();
            let spy=Trigger::on(Event::SPIED_BY).house(me).where_other(Prop::Owner,Op::Eq,me.0).enqueue(SPIED).done().is_ok();
            let ability=Trigger::on(Event::SUPER_WEAPON_LAUNCHED).house(me).enqueue(LAUNCHED).done().is_ok();
            st.event_flags.insert(me.0,(entered&&exited,spy,ability));
        }
        if st.run.is_none() {
            host::invalidate();
            st.session=st.session.saturating_add(1);
            st.epoch=st.epoch.saturating_add(1);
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
            let suspended = st.suspended.remove(&me.0);
            st.run.as_mut().unwrap().restore(suspended);
            let (events,spy_events,ability_events)=st.event_flags.get(&me.0).copied().unwrap_or_default();
            st.run.as_mut().unwrap().runtime.set_transport_events(events);
            st.run.as_mut().unwrap().runtime.set_spy_events(spy_events);
            st.run.as_mut().unwrap().runtime.set_ability_events(ability_events);
            client::log(&format!("skylyn seat active raw_domains={:?} grant={grant:?}",client::get(me,Prop::ControlDomains)));
        }
        host::tick(&mut st, now);
        #[cfg(feature = "host-probes")]
        probe::sample(me, now);
    });
}
vera20k_sdk::on_frame!(every = 5, tick);
vera20k_sdk::on_events!(REFUSED => receipt,ACCEPTED => receipt,ENTERED => transfer,EXITED => transfer,SPIED => spied,LAUNCHED => launched);

const AUTONOMOUS: bool = true;
