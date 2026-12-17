# SkyLyn v1.0 — Continuation 86

## Basis and architectural boundary

Cumulative increment on Continuation 85. The research architecture, original
Legacy archive and data remain untouched. The native launch vocabulary and
sole CommandSink/Gateway path are unchanged. This increment connects a
two-phase Chronosphere sequence, optional Assist lifecycle reconciliation,
explicit player handoff, persistent strategic advice and bounded actual
Gateway disposition accounting. The existing SDK Move-only probe now
publishes a scope-only lifecycle frame for its exact explicit single-unit
grant. No production/attack/ability command is added to that native probe.

## Chronosphere source selection and ChronoWarp post-click

Legacy `assist/super_ops.rs`, `assist/orders.rs` distinguish the source
selection, separate native destination click, observed warp, and arrival.
`World.chrono` is a bounded current legal projection with exact source
lifetime and distinct native ability IDs for the pre/post click pair.
The adapter must certify the actual supported **unpaid** pair. Paid Ares
sequence tickets are intentionally not implemented. No name-based fallback
or generic single-area cast is allowed for a projected pair.

`chrono_ops::Candidate` reuses the existing L0 relative formation and
rear-landing score. Additional positive proof:
- Host-native cell keys, exact coordinates, consistent one-to-one mapping
  of keys to observed source/destination/origin/landing cells, in-bounds
  extent, visible, playable, walkable, connected and control-safe landings.
- Complete source footprint receiver set equals the selected member set
  (at least two); no extra receiver or drift. Every member is a current
  orderable mechanical ground, cargo-free, stationary, nonmanual,
  nonwarping actor with no native destination/attack target.
- Current visible hostile target with positive health, exact coordinate,
  positive native attack compatibility, not invulnerable or protected;
  actual L2 capture/asset/recovery claim remains a veto.
- All relative landing cells are distinct, unoccupied, safe, have
  positive native approach evidence and enough benefit to warrant the cast.
  Existing stricter native common admission and micro restrictions are not
  overridden. These may reject a historically useful inaccessible approach.

`Controller::plan_chrono` is explicit L1 selection of exact source/dest,
target, source–partner pair, score threshold, and finite deadline. It
atomically acquires the native source (Abilities) and every real member
(Forces) lease; only default guards can be replaced. No synthetic actor.
Root operation ID is the historical source task ID. While reserved, member
Attack tasks are blocked from generic observation/proposals, idle guards,
recruitment, production, and other operations. The source may have only
one effective lease at any time. `chrono_operation` exposes the actual
stage, exact attempts and currently confirmed arrivals, not speculative
completion. At most 16 active operations and 128 records are retained.

Stages:
1. Selecting: revalidate the frozen formation and ready native first click;
   zero attempt budget means no actual launch attempt.
2. SourcePending: the existing Gateway is called with an exact
   LaunchAttempt. Immediate sink acceptance OR rejection remains
   unresolved, never proof of selection; no blind retry.
3. Selected: exact later Selected receipt plus current native source
   selection bound to the original launch attempt, positive partner
   readiness, complete formation & legal landing review. Replace the
   exact active source lease with a partner Launch task (new TaskId);
   recheck and submit through the same Gateway, respecting its interval.
4. WarpPending / Arriving: exact second launch attempt; correlated Started
   receipt and independent per-member arrival receipts naming actor,
   original and expected landing keys, attempt/task/revision/tick.
   Arrival requires current actual position and coordinate, not warping,
   no native attack, positive eligibility. Mere displacement, charge
   change, arbitrary old receipt, partial group or clock delay cannot
   issue an offensive command. All members must be simultaneously
   confirmed, source selection cleared if still supplied, and current
   fixed target/gates still valid to hand the independent Attack leases
   back to L3/L4. Source task is then observed Satisfied. No automatic
   retarget. If target/gates fail at full arrival, cancel instead.
5. Stopped/Aborted: explicit cancel, scope loss, deadline/no progress
   stops automation immediately. Source/participants remain quarantined
   for unresolved submitted native effects; actual correlated no-effect
   source and absent selection, or exact positive clear, retires them.
   A rejected/no-effect post-click does not clear the first selection by
   itself. A source reset alone does not settle an ambiguous second-click
   warp. The host must positively certify no future displacement from
   that attempt. No automatic repeat from missing receipts or timeout.

Conservative choices: exact all-member formation rather than native
partial arrivals, no alternative landing, no post-click reissue, no
guarantee that host can currently supply these certificates. Native
rounding/scatter may fail exact arrival and require a confirmed clear.
A clear received before the required arrival review does not imply
successful arrival/attack. Previous `l0/chrono.rs` geometry remains
available separately.

## Assist lifecycle and strategic observation

`World.assist: Option<lifecycle::Frame>`: explicit session, current tick,
complete grant scope and actual manual releases. Once opted in, absent,
stale, incomplete, conflicting session or regressed epoch scope cannot
downgrade command admission to the earlier unprojected mode. New native
submissions and default guards stop, while receipt review remains possible.
Scope-only frames require no strategic census. A new native match requires
a fresh Controller; do not transfer old pending task/attempt identities.

Manual release masks all domains for the exact actor lifetime, including
a duplicate render tick, before Coordinator authority reconciliation.
The release is sticky for the current grant epoch; absence in a later
frame does not regrant control. A positively current new grant epoch
can restore eligibility. Cancellation never claims to undo an already
submitted native effect. A duplicate render does not repeat submissions
or resample strategy. The core lease checks and native host recheck remain
authoritative.

Optional strategic review: complete current census and explicit strategic
facts, current visible raider/core threat identities (never memory as
attack target), legal remembered distant ore, current wallet and power,
positive complete host scope. The existing L0 Director observes once per
tick before new submissions. Physical force points come from live field
combat units, not available/recruitable count (a leased/manual unit is not
a casualty). Attack membership counts actual active applicable L2 Attack
leases, excluding prepared but uncommitted Chrono/Curtain members.
Return current `assist_report` (directive, emergency, current core
threat direction, expansion eligibility, physical points and change);
missing/inconsistent strategy is not a generated zero/positive directive.

A new core alarm, emergency transition or recovery/hold directive
interrupts the existing discretionary expansion saving appointment.
Existing queued or paid production is NOT cancelled. If strategy was
explicitly supplied, the current directive may veto new ore expansion
and expansion funding; caller's infantry/ground targets stay explicit.
No new autonomous L1 selection or arbitrary task reassignment.

`Gateway::FrameAudit` bounded once-per-tick accounting: actual returned
Submitted, Rejected, Deferred, Denied, Duplicate. The two host-attempt
dispositions consume native attempt budget; neither is a native queued
effect or task outcome. No fabricated standing/queued/accepted/effect
receipt. `Controller::command_audit` exposes the read-only counts and
duplicate renders preserve them. No change to core authority, revision,
claim, deduplication, retry or submit semantics.

## SDK seam

The optional existing VERA20K Copilot builds a scope-only
`lifecycle::Frame` for the single explicitly armed own movement grant.
Its player-command event still cancels immediately, its existing
AutomationAllowed / ownership / group / health / native mobility checks
remain, and the private native writer still only supports Native Move.
No claim of a house-wide census or full guest operation. Chronosphere,
typed area effects, native receipt production, full lifecycle snapshots,
and all advanced commands still need real SDK/engine bridge work.
No new external SDK API or dependency assumed.

## Legacy test cross-reference

`V1_LEGACY_TEST_MAP_86.md` enumerates all 111 explicit tests in the last
three preserved test modules (38 build, 24 composition, 49 orders).
54 have related active contract fixtures, 35 related L0 semantics, 22
explicit material native behavior gaps. These are traceability categories,
not test results or one-to-one port claims. The original tests stay intact.
66/66 inventory records now have review or mapping status; 63 are algorithm
or semantics reviews/partial connections, 3 are explicitly test mapping.

27 additional candidate tests (16 Chronosphere, 7 lifecycle/Gateway,
4 strategic/census integration), cumulative 400. Cover separate phase
correlation, partial/stale/wrong/conflicting receipt and grant loss,
actual landing legality and identity, atomic leases, capacity and ambiguous
rejection, no-effect/quarantine, duplicate rendering, sticky player release
and new epoch, scope loss, actual Gateway dispositions, physical census
points, current visible core alarm, expansion interruption and preservation
of existing production. Test source, not test pass.

## Remaining integration / validation

- Native RuleSet/Observation adapters must supply complete typed ability
  projections and correlated native phase/effect/arrival certificates.
  No `cargo`, `rustc` or `rustfmt` available here.
- The original complete Assist strategic pipeline, arbitrary full-house
  policy scheduling, specialized recovery/repair/garrison/scout/spy
  orders, full native admission receipts and paid Ares chrono sequences
  are still not all active. See test map and prior inventory records.
- Static verification only: original ZIP byte equality (472 archived
  selected paths), manifest/dependency/native-command boundary, changed
  source delimiter scan, complete World fixture fields, all inventory
  references valid, cumulative archive and CRC/content verification.
  No compile, format, test execution, WASM load, or live gameplay result.
