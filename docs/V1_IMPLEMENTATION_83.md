# SkyLyn v1.0 — Continuation 83

## Basis

Increment on the delivered Continuation 82 cumulative source archive. The
user-supplied research architecture, VERA20K AutoPlay v4 archived files,
adapter, core ownership API, Gateway and native Action vocabulary are
unchanged. This slice connects more of the legacy special-unit and economic
raid behavior to the existing L1/L2/L3/L4 split; it is not a complete
specialist or strategic automation port.

## Psychic threat projection and fixed-target crush

`World::special` contains optional current per-actor `special::SpecialFrame`
records. A frame is bound to the current tick, lifetime ActorId, actual
native source cell and map extent. A complete legal current visible survey,
positive native ground mobility/orderability, known immunity and deployment
state, and Forces authority are required. Controller identities and positions
must intersect the current CombatFrame. Their reach is actual rule-resolved
control reach, not a fabricated generic weapon distance. Positive immunity
removes control geometry only; native path and destination facts are still
required. Bounds: 128 controllers and 128 post/approach/crush entries per
actor (separate collections).

`Controller::plan_special` explicitly admits a native Reach or exact Attack
task through ordinary task allocation and retains the special permission for
that task/revision. Guard, mining, transport, capture, service, ordinary front
and other roles do not acquire this permission. A synthetic graph is not
supported. When the actor no longer has current projection facts, no
unchecked fallback command is allowed.

- Standing warning band: nearest current susceptible controller with
  Chebyshev distance <= native control radius + 1; prospective danger
  corridor radius + 2. Current actual ready direct fire outside that band
  is permitted without an approach, but other approaches need positive
  current safety and a clear corridor.
- Emergency exit: legacy eight directions and 6/8/10/12/14-cell post choices,
  outward alignment then distance and deterministic tie-break. L3 selects
  only from native-proven post CellKeys, positive route and destination
  safety and explicit emergency interrupt permission. All current effective
  controllers are checked, not only the nearest; newly entering another
  control box is forbidden. The two selected exits per task revision have
  90-tick active windows and 150-tick cooldowns. Changing the objective or
  extending its L2 deadline is prohibited. Once clear, return to the original
  task subject to its own current route/attack gates.
- Stationary standoff: only from the single-cell warning band outside actual
  control radius, with current compatible ready direct output, a strictly
  longer modeled direct reach, explicit stationary counter proof, no other
  actual control overlap, and lawful interruption (or native already
  holding the same attack). An explicit Attack never changes its target;
  an explicitly permitted Reach may issue this local shot without changing
  its destination or crediting unrelated firing as Reach progress.
- Crush: only exact still-hostile adjacent infantry on a currently visible
  native walkable, reachable cell, with actor capability and native pair
  compatibility, no current native attack mission, no actual/projected
  protected prize, controlled friend or invulnerability, and positive safe
  leg and clear control corridor. The existing Attack remains the goal; the
  emitted action is the original native Move, not damage simulation or a
  fabricated crush command. Only positive observed destruction satisfies
  Attack. Generic compatible gun admission still applies to the original
  Attack; gunless crush-only units are not admitted in this slice.
- L4 independently rechecks each local special action and the normal special
  task's native Travel/Attack. It preserves an actual held stationary fire
  mission and forbids other combat diversions for a special task. On the same
  task/revision, a positively lost native Move may retry after 45 ticks;
  unknown native destination does not authorize retry. Existing Gateway
  per-actor throttles and global attempts budget remain.

## Economic raid cohort, current approach and home withdrawal

`World::raid` is an optional current `RaidFrame`; `raid::ranked` and
`Controller::raid_advice` are read-only suggestions for an explicitly given
population and home. The six legacy economy roles rank by actual native
traits: stationary slave mine, mobile slave mine, harvester, refinery,
exposed unarmed non-defense power structure, exposed unarmed non-defense
factory. A building needs a positive perimeter witness, and all targets
need exact current hostile identity/position, positive native pair
admission, reachable firing/perimeter post, pursuit safety and negative
prize/controlled-friend/invulnerability evidence. No type-name strings or
remembered enemy ID become new attacks.

Actor origin and native mobility, grant, eligibility, health >= 700/1000,
positive points, complete legal visible-threat survey and clear stand/leg
are required. `eligible` signifies service/ownership/native ground
admission, rather than a second health threshold: a wounded raider still
needs current withdrawal proof. Fixed weapons and dangerous batteries use
square reach + 1, effective controller reach + 2; ordinary mobile fire
uses the existing circular segment test with reach + 1. The prospective
attack leg is to the host-certified firing post, not the occupied building
center. Host-provided threat radii are per-actor; zero means a resolved
non-threat, not missing native data. Positive current no-rebuilding is
required. Admission demands at least two healthy members within 28 cells of
the target, a single actual 9-cell anchor-local cohort, and enemy points
<= 2/3 of cohort points. This is deliberately stricter than aggregating
disconnected local pairs from legacy. Rank then average target distance
and exact ID determine suggestion order. Positive exact native route to the
requested home is also required to launch, with no automatic home selection.

`Controller::plan_raid` requires a finite explicit L1 request (target,
population, home, deadline, no-progress limit). It atomically reserves one
real independent exact-target Attack per admitted member in L2, replacing
only default guards. Active service, production, team, capture/recovery,
or incompatible authority commitments cannot be displaced. The operation
records member tasks but has no group weapon capability or direct command
sink. At most 32 operations, 128 actors, 256 targets, 8192 pairs and 128
threats per actor. No duplicate active target or member allocation.

Before member proposals on each new simulation tick, the Controller
reviews the operation. Positive unsafe standing or pursuit, health below
700, known overmatch, rebuilding, actual capture reservation, positive
target protection/allegiance change, or loss of a member causes an
irreversible transition from Raiding to Withdrawing. A missing target
alone is not destruction or a danger witness, but observed standing threat
still triggers withdrawal when the target is missing. Unknown facts block
new unverified attack proposals. When no positive danger is seen, current
admitted cohort/trade and pair facts are still rechecked. This is a
conservative group-level decision; it does not assert that the original
legacy emergency withdrawal was a formal squad operation.

For each live member with positive current native return proof, the exact
Attack lease is replaced by a real Reach of the L1 named home, retaining the
original finite deadline and no-progress limit, in an atomic replacement
transaction. Withdrawing actors without current verified return leg keep
blocked Attack leases (no new attack proposals) until evidence becomes
available or the budget ends. The return test conservatively uses square
bounds even for mobile fire; an already threatened actor may exit outward,
but not enter a new threat or end inside one. It does not invent waypoints
or override service/authority constraints. The final command scope permits
only the exact target Attack while raiding or exact native home Move while
returning; ordinary L3/L4 alternate diversion posts cannot pass this gate.
A genuinely conflicting ordinary walk projection can block the home
proposal rather than be bypassed. The same native home Move may retry only
with positively lost mission and the existing 45-tick interval. Observed
arrival, not command acceptance, completes Reach. Individual resume of
operation tasks is not permitted; cancelling the current member or root
cancels the operation, and no automatic raid relaunch is performed.

## Validation and limitations

- 92 active Rust source files; 329 candidate tests, including 18 added in
  `tests/special_raid_83_contract.rs`. Tests cover evacuation selection,
  same-goal continuation, control corridor/immunity, stale evidence,
  warning-band counter, fixed-target scope, attempt budget, crush as Move,
  role rank, health/strength ratio, atomic admission, explicit withdrawal
  even after target loss, stale frame, missing retreat witness and
  allegiance/cancel handling. They are authored tests, not run results.
- `python tools/verify_extraction.py --original-zip <original AutoPlay ZIP>`
  passed recorded SHA-256/length and original archive equality for all 472
  legacy paths; Cargo manifests and active-source import/command boundary
  checks passed. Original Legacy, adapters and core stay unchanged.
- Rust/Cargo/rustfmt were unavailable in this workspace: compile, formatting,
  test execution, WASM loading and real VERA20K gameplay remain unverified.
  The unchanged guest probe still implements Move only. New host-specific
  SpecialFrame and RaidFrame facts must be populated from legitimate
  Observation / RuleSet and native path/service/missions; no fake engine
  bridge or unsupported new native command has been added.
- Blocking a new attack does not revoke/cancel an already executing engine
  mission. A genuine withdrawal requires a subsequent verified Move
  submission accepted by the native engine. Missing/stale facts, unsafe
  home, authority loss, quota and terminal budget can prevent that; this
  module does not imply guaranteed escape or invulnerability.
- Further specialist abilities, gunless crush admission, deploy/parasite,
  automated raider/scout assignment and home selection, actual host
  projection and native tactical runtime, full economy/expansion and
  remaining unreviewed source families are not complete.
