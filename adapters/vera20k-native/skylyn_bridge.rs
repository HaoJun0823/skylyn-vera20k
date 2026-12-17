//! Opt-in, offline, one-actor native smoke brain for the supplied v4 engine.
//! It consumes public Observation/Outbox only; ControlBoard owns every write.
//! This deliberately does not select a full-match strategy, attack, or build.
use skylyn::core::{ActorId, Authority, CommandSink, Domain, Fact, TaskId, TaskState};
use skylyn::ra2::{Action, CellKey, Controller, Goal, Intent, Mode, UnitFacts, World, lifecycle};
use vera20k_core::rules::locomotor_type::{LocomotorKind, MovementZone};
use vera20k_core::rules::object_type::ObjectCategory;
use vera20k_core::rules::ruleset::RuleSet;
use vera20k_core::sim::control::{Brain, Goal as NativeGoal, Observation, Outbox};
use vera20k_core::sim::control::brain::ORDINARY_RANK;
use vera20k_core::sim::control::observation::OwnEntity;
use vera20k_core::sim::intern::InternedId;
use vera20k_core::sim::mission::MissionType;

const SESSION: u64 = 1; // fresh Brain per headless match; never persisted
const WAIT_FOR_ACTOR: u64 = 120;
const DEADLINE: u64 = 480;
const NO_PROGRESS: u64 = 180;
type Cell = (u16, u16);

// The native host names cells by (u16,u16), not SDK handles. This bijection
// is local to this adapter, not a wasm handle or a guessed path-grid index.
fn cell_key((x, y): Cell) -> CellKey {
    CellKey((i64::from(x) << 16) | i64::from(y))
}
fn xy((x, y): Cell) -> (i32, i32) {
    (i32::from(x), i32::from(y))
}
fn actor_id(raw: u64) -> Option<ActorId> {
    // StableIdCursor starts at 1 and never reuses an ID in a native match.
    if raw == 0 { return None; }
    Some(ActorId { session: SESSION, native: i64::try_from(raw).ok()?, incarnation: 0 })
}

// Narrow ordinary-ground subset. No yard maker, miner, naval, air,
// transport, engineer or special locomotor gets implicitly granted.
fn eligible(rules: &RuleSet, obs: &Observation<'_>, row: &OwnEntity) -> bool {
    let actor = row.entity_id;
    let Some(ty) = obs.object_type(rules, row.type_id) else { return false; };
    row.orderable && row.health > 0 && obs.forces_enabled()
        && !obs.owned_by_hand(actor)
        && obs.owns_object(actor)
        && obs.inside_transport(actor).is_none()
        && obs.passenger_count(actor) == 0
        && obs.own_factory_handoff(rules, actor).is_none()
        && !obs.own_repair_service(rules, actor)
        && !obs.is_deployed(actor) && !obs.has_parasite(actor)
        && !ty.harvester && !ty.naval && !ty.considered_aircraft
        && ty.deploys_into.is_none() && ty.passengers == 0 && ty.speed > 0
        && match ty.category {
            ObjectCategory::Vehicle => matches!(ty.id.as_str(), "MTNK" | "HTNK" | "LTNK")
                && ty.locomotor == LocomotorKind::Drive
                && matches!(ty.movement_zone, MovementZone::Normal | MovementZone::Crusher
                    | MovementZone::Destroyer | MovementZone::CrusherAll),
            ObjectCategory::Infantry => matches!(ty.id.as_str(), "E1" | "E2")
                && ty.locomotor == LocomotorKind::Walk
                && matches!(ty.movement_zone, MovementZone::Normal | MovementZone::Infantry
                    | MovementZone::InfantryDestroyer),
            _ => false,
        }
}

fn target_legal(rules: &RuleSet, obs: &Observation<'_>, row: &OwnEntity, to: Cell) -> bool {
    let Some(ty) = obs.object_type(rules, row.type_id) else { return false; };
    // Observe both native grids. can_reach alone is permissive without a grid.
    if !obs.has_ground_grid() || !obs.has_zone_grid()
        || !obs.is_cell_in_playfield(to.0, to.1)
        || !obs.is_cell_visible(to.0, to.1)
        || !obs.is_ground_walkable(to.0, to.1)
        || !obs.can_reach(ty.movement_zone, row.cell, to)
    { return false; }
    // Check own and currently visible contacts only, never the global object
    // occupancy helper (it includes unseen objects). Ground/path admission
    // still belongs to the native board; this is not a reservation.
    !obs.own_entities().any(|r| r.health > 0 && r.cell == to)
        && !obs.visible_enemy_entities().any(|r| r.cell == to)
        && !obs.neutral_structures().any(|r| r.cell == to)
}

fn choose(rules: &RuleSet, obs: &Observation<'_>) -> Option<(OwnEntity, ActorId, Cell)> {
    let mut rows: Vec<_> = obs.own_entities().filter(|r| eligible(rules, obs, r)
        && matches!(r.mission.known(), Some(MissionType::Guard | MissionType::AreaGuard))
        && obs.destination(r.entity_id).is_none()
        && obs.own_destination_object(r.entity_id).is_none()
        && obs.attack_target(r.entity_id).is_none()).collect();
    rows.sort_by_key(|r| r.entity_id);
    for row in rows {
        let Some(id) = actor_id(row.entity_id) else { continue; };
        // Fixed ordering, no seeded randomness or user-specific guessed cell.
        // Distances 2-3 cells avoid the native close-enough/no-op threshold.
        for (dx, dy) in [(3,0),(0,3),(-3,0),(0,-3),(2,2),(-2,2),(2,-2),(-2,-2)] {
            let Ok(x) = u16::try_from(i32::from(row.cell.0) + dx) else { continue; };
            let Ok(y) = u16::try_from(i32::from(row.cell.1) + dy) else { continue; };
            let to = (x, y);
            if target_legal(rules, obs, &row, to) { return Some((row, id, to)); }
        }
    }
    None
}

fn snapshot(obs: &Observation<'_>, row: &OwnEntity, actor: ActorId) -> World {
    let mut world = World {
        tick: obs.tick(),
        authority: Authority { epoch: 1, ..Authority::default() },
        ..World::default()
    };
    world.authority.allowed.insert((actor, Domain::Forces));
    world.actors.insert(actor, UnitFacts {
        position: Fact::Known(cell_key(row.cell)), xy: Some(xy(row.cell)),
        movement: Fact::Known([Mode::Native].into_iter().collect()),
    });
    world.assist = Some(lifecycle::Frame {
        observed_at: obs.tick(), session: SESSION, complete_scope: Fact::Known(true),
        released: Default::default(), census: None, strategy: None,
    });
    // Private host facts (e.g. own_warp_in_progress) cannot be supplied by
    // this external policy. Do not fabricate an OrderFrame or attack proof.
    // Scope is complete ONLY for the one explicitly armed smoke actor.
    world
}

struct Writer<'a> {
    out: &'a mut Outbox,
    actor: ActorId,
    native: u64,
    to: Cell,
    admitted_to_outbox: bool,
    enabled: bool,
}
impl CommandSink<Action> for Writer<'_> {
    fn submit(&mut self, actor: ActorId, action: &Action) -> bool {
        if !self.enabled || self.admitted_to_outbox || actor != self.actor
            || *action != (Action::Move { to: cell_key(self.to), mode: Mode::Native })
            || self.out.ordered_this_frame(self.native)
        { return false; }
        // This boolean means the Outbox accepted a proposal, NOT native
        // admission. The actual Board calls orders_admitted/refused/etc.
        self.admitted_to_outbox = self.out.want(
            self.native, ORDINARY_RANK, NativeGoal::Move { cell: self.to });
        self.admitted_to_outbox
    }
}

#[derive(Clone, Copy)]
struct Run {
    actor: ActorId,
    native: u64,
    ty: InternedId,
    to: Cell,
    task: TaskId,
    staged_at: Option<u64>,
    queued: bool,
}
impl Run {
    fn matches(&self, receipts: &[(u64, NativeGoal)]) -> bool {
        receipts.contains(&(self.native, NativeGoal::Move { cell: self.to }))
    }
}

#[derive(Default)]
pub struct SkyLynSmoke {
    controller: Controller,
    run: Option<Run>,
    first_tick: Option<u64>,
    last_tick: Option<u64>,
    finished: bool,
}
impl SkyLynSmoke {
    fn finish(&mut self, reason: &str) {
        if self.finished { return; }
        if let Some(run) = self.run.take() {
            eprintln!("SKYLYN_SMOKE failed actor={} to={},{} reason={reason}",
                run.native, run.to.0, run.to.1);
        } else {
            eprintln!("SKYLYN_SMOKE failed reason={reason}");
        }
        self.controller.cancel_all();
        self.finished = true;
    }
    fn fail_receipt(&mut self, receipts: &[(u64, NativeGoal)], reason: &str) {
        if self.run.is_some_and(|r| r.staged_at.is_some() && r.matches(receipts)) {
            self.finish(reason);
        }
    }
}
impl Brain for SkyLynSmoke {
    fn name(&self) -> &'static str { "SkyLyn native smoke" }

    fn think(&mut self, rules: &RuleSet, obs: &Observation<'_>, out: &mut Outbox) {
        if self.finished { return; }
        let now = obs.tick();
        if self.last_tick.is_some_and(|t| now < t) { self.finish("clock_regression"); return; }
        if self.last_tick == Some(now) { return; }
        self.last_tick = Some(now);
        let start = *self.first_tick.get_or_insert(now);
        if !obs.forces_enabled() { self.finish("forces_disabled"); return; }

        if self.run.is_none() {
            let Some((row, actor, to)) = choose(rules, obs) else {
                if now.saturating_sub(start) >= WAIT_FOR_ACTOR { self.finish("no_eligible_actor_or_cell"); }
                return;
            };
            let world = snapshot(obs, &row, actor);
            let Ok(task) = self.controller.plan(Intent {
                goal: Goal::Reach { cell: cell_key(to), xy: xy(to) },
                candidates: vec![actor], deadline: now.saturating_add(DEADLINE),
                no_progress_limit: NO_PROGRESS,
            }, &world) else { self.finish("plan_refused"); return; };
            eprintln!("SKYLYN_SMOKE armed actor={} from={},{} to={},{} tick={now}",
                row.entity_id, row.cell.0, row.cell.1, to.0, to.1);
            self.run = Some(Run { actor, native: row.entity_id, ty: row.type_id, to,
                task, staged_at: None, queued: false });
        }
        let Some(run) = self.run else { return; };
        // Never rediscover/rebind an ID once armed. Loss of identity, native
        // authority, or service eligibility ends the session permanently.
        let Some(row) = obs.own_entities().find(|r| r.entity_id == run.native
            && r.type_id == run.ty && eligible(rules, obs, r))
        else { self.finish("actor_or_authority_lost"); return; };
        if run.staged_at.is_some() && !run.queued {
            self.finish("missing_native_receipt"); return;
        }
        let stage = run.staged_at.is_none();
        if stage && (row.cell == run.to || !matches!(row.mission.known(), Some(MissionType::Guard | MissionType::AreaGuard))
            || obs.destination(run.native).is_some() || obs.own_destination_object(run.native).is_some()
            || obs.attack_target(run.native).is_some() || !target_legal(rules, obs, &row, run.to)) {
            self.finish("pre_submit_recheck_failed"); return;
        }
        let world = snapshot(obs, &row, run.actor);
        let mut writer = Writer { out, actor: run.actor, native: run.native, to: run.to,
            admitted_to_outbox: false, enabled: stage };
        self.controller.update(&world, &mut writer, if stage { 1 } else { 0 });
        if writer.admitted_to_outbox {
            if let Some(r) = self.run.as_mut() { r.staged_at = Some(now); }
            eprintln!("SKYLYN_SMOKE staged actor={} to={},{} tick={now}", run.native, run.to.0, run.to.1);
        } else if stage {
            self.finish("gateway_no_proposal"); return;
        }
        match self.controller.l2.task(run.task).map(|t| t.state) {
            Some(TaskState::Satisfied) if run.queued && row.cell == run.to
                && run.staged_at.is_some_and(|t| now > t) => {
                eprintln!("SKYLYN_SMOKE arrived actor={} to={},{} tick={now}", run.native, run.to.0, run.to.1);
                self.controller.cancel_all();
                self.run = None;
                self.finished = true;
            }
            Some(state) if state.active() => {}
            _ => self.finish("task_ended_without_verified_arrival"),
        }
    }

    fn orders_admitted(&mut self, queued: &[(u64, NativeGoal)], standing: &[(u64, NativeGoal)]) {
        if let Some(run) = self.run.as_mut() {
            if run.staged_at.is_some() && run.matches(queued) && !run.queued {
                run.queued = true;
                eprintln!("SKYLYN_SMOKE queued actor={} to={},{} tick={}",
                    run.native, run.to.0, run.to.1, run.staged_at.unwrap());
                return;
            }
        }
        self.fail_receipt(standing, "unexpected_standing_not_new_queue");
    }
    fn orders_refused(&mut self, refused: &[(u64, NativeGoal)]) {
        self.fail_receipt(refused, "native_refused");
    }
    fn orders_deferred(&mut self, deferred: &[(u64, NativeGoal)]) {
        self.fail_receipt(deferred, "native_deferred");
    }
    fn orders_suppressed(&mut self, suppressed: &[(u64, NativeGoal)]) {
        self.fail_receipt(suppressed, "native_suppressed");
    }
    fn actors_handed_to_player(&mut self, actors: &[u64]) {
        if self.run.is_some_and(|r| actors.contains(&r.native)) { self.finish("player_handoff"); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tuple_encoding_distinguishes_axes_and_bounds() {
        assert_ne!(cell_key((1,0)), cell_key((0,1)));
        assert_eq!(cell_key((u16::MAX,u16::MAX)).0, 0xffff_ffff);
        assert!(actor_id(u64::MAX).is_none());
        assert!(actor_id(0).is_none());
    }
    #[test]
    fn writer_only_accepts_exact_single_move() {
        let mut out = Outbox::default();
        let actor = actor_id(7).unwrap();
        let mut w = Writer { out: &mut out, actor, native: 7, to: (1,2),
            admitted_to_outbox: false, enabled: true };
        assert!(!w.submit(actor_id(8).unwrap(), &Action::Move { to: cell_key((1,2)), mode: Mode::Native }));
        assert!(!w.submit(actor, &Action::Hold));
        assert!(!w.submit(actor, &Action::Move { to: cell_key((1,2)), mode: Mode::Flight }));
        assert!(!w.submit(actor, &Action::Move { to: cell_key((2,1)), mode: Mode::Native }));
        let yes = Action::Move { to: cell_key((1,2)), mode: Mode::Native };
        assert!(w.submit(actor, &yes));
        assert!(!w.submit(actor, &yes));
        assert_eq!(out.orders.len(), 1);
        assert_eq!(out.orders[0].actor, 7);
        assert_eq!(out.orders[0].goal, NativeGoal::Move { cell: (1,2) });
        assert!(out.intents.is_empty() && out.commands.is_empty());
    }
    #[test]
    fn receipt_needs_exact_actor_and_destination() {
        let r = Run { actor: actor_id(7).unwrap(), native: 7,
            ty: InternedId::from_index(0), to:(1,2), task:TaskId(1),
            staged_at:Some(3),queued:false };
        assert!(!r.matches(&[(8,NativeGoal::Move{cell:(1,2)})]));
        assert!(!r.matches(&[(7,NativeGoal::Move{cell:(2,1)})]));
        assert!(r.matches(&[(7,NativeGoal::Move{cell:(1,2)})]));
        let mut brain = SkyLynSmoke {run:Some(r),..Default::default()};
        brain.orders_admitted(&[(8,NativeGoal::Move{cell:(1,2)})],&[]);
        assert!(!brain.run.unwrap().queued);
        brain.orders_admitted(&[(7,NativeGoal::Move{cell:(1,2)})],&[]);
        assert!(brain.run.unwrap().queued && !brain.finished);
        brain.actors_handed_to_player(&[7]);
        assert!(brain.finished && brain.run.is_none());
    }
    #[test]
    fn disabled_or_already_owned_outbox_does_not_stage() {
        let mut out = Outbox::default();
        let actor = actor_id(7).unwrap();
        let mv = Action::Move { to: cell_key((1,2)), mode: Mode::Native };
        {
            let mut w = Writer { out: &mut out, actor, native:7,to:(1,2),
                admitted_to_outbox:false,enabled:false };
            assert!(!w.submit(actor,&mv));
        }
        assert!(out.orders.is_empty());
        out.order(7,NativeGoal::Guard);
        {
            let mut w = Writer {out:&mut out,actor,native:7,to:(1,2),
                admitted_to_outbox:false,enabled:true};
            assert!(!w.submit(actor,&mv));
        }
        assert_eq!(out.orders.len(),1);
        assert_eq!(out.orders[0].goal,NativeGoal::Guard);
    }
    #[test]
    fn matching_negative_receipts_end_probe_without_reissue() {
        let r = Run { actor: actor_id(7).unwrap(), native:7,
            ty:InternedId::from_index(0),to:(1,2),task:TaskId(1),
            staged_at:Some(3),queued:false };
        let other = [(7,NativeGoal::Move{cell:(2,1)})];
        let exact = [(7,NativeGoal::Move{cell:(1,2)})];
        let mut b=SkyLynSmoke{run:Some(r),..Default::default()};
        b.orders_refused(&other);
        assert!(!b.finished);
        b.orders_refused(&exact);
        assert!(b.finished && b.run.is_none());
        let mut b=SkyLynSmoke{run:Some(r),..Default::default()};
        b.orders_deferred(&exact);
        assert!(b.finished && b.run.is_none());
        let mut b=SkyLynSmoke{run:Some(r),..Default::default()};
        b.orders_suppressed(&exact);
        assert!(b.finished && b.run.is_none());
        let mut b=SkyLynSmoke{run:Some(r),..Default::default()};
        b.orders_admitted(&[],&exact);
        assert!(b.finished && b.run.is_none());
    }

}
