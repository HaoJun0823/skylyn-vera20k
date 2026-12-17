# SkyLyn v1.0 — Continuation 80

## Basis

Increment on the actual delivered Continuation 79 source package. The frozen
SkyLyn v1.0 research architecture and the original AutoPlay source are
unchanged. This is the first explicit ordinary-front assignment slice after
the read-only assault query (79). It uses the existing L2 Coordinator, L3
ActorBank, L4 Executor and Gateway; it is not a second brain or native writer.

## New active source

| Path | Responsibility |
|---|---|
| `src/ra2/l0/ordinary_policy.rs` | Ordinary ground-target native/evidence admission, current local combat points, 120% superiority floor, extra 20% allocation margin, ten-cell assembly, regional depth/refinery/perimeter/power ranking, nearest 12 + rotating 12 target probe window, per-member current route/trade safety and unstarted progress reference |
| `src/ra2/l0/asset_policy.rs` | Strategic capture value and remaining capital, income/foreign/repair/public modifiers, travel cost, local clearance/muster demand, bounded retry formula, current observed site status and bounded recon-cell-only memory |
| `src/ra2/l0/asset_recovery_policy.rs` | Captured or genuinely threatened remote yard, alternative living anchor, positive complete yard census, native origin/perimeter exit witnesses, deterministic pinned post selection and exact successor return-route review |
| `src/ra2/world.rs` | Three optional current host projections (ordinary, asset operations, yard recovery); defaults are absent, not fabricated facts |
| `src/ra2/controller.rs` | Explicit opt-in L1 ordinary/asset/recovery planning entry points and pre-proposal review through existing task/command paths |

## L1/L2 ordinary operation path

1. L1 requests one exact visible hostile target, an assembly reference,
   delegated actor population, minimum cohort size and finite time budget.
2. L0 evaluates the current legal CombatFrame and typed OrdinaryFrame:
   conventional unit availability, valid lifetime identities, current
   authority, native compatibility/engagement, role-specific target
   exclusion, ammo/trade/approach/safe stationary witnesses, observed local
   defence points, home emergency and local assembled strength.
3. L2 drops actors already committed to non-guard tasks, service, teams,
   paid production or unresolved native transitions. A front less than or
   equal to 18 cells from another still-open same-session front is rejected.
4. `Controller::plan_ordinary_front` uses a single
   `Coordinator::assign_replacing` call for the actual selected actors.
   Existing ordinary tasks are normal exclusive single-actor Attack tasks;
   only default guard leases may be replaced. The front metadata contains
   task IDs and review parameters, not separate leases or a synthetic actor.
5. Before each update's ordinary proposals, L2 observes all front tasks
   and then recomputes admissible current strength. A member which paused,
   was revoked, is otherwise committed, has unknown evidence or cannot
   safely contribute is not counted. Below-floor or stale front blocks all
   new ordinary proposals. A safe adequate remainder does not authorize an
   unsafe member. Existing per-actor Actor/L4/Gateway budget and authorization
   checks still apply.
6. The same-tick duplicate-update guard remains intact. Target disappearance
   is unknown, not a kill; current positive destruction completes the tasks.
   Paused tasks retain their identity, and explicit front cancellation
   releases only matching tasks. No independently renewed paused member can
   bypass group admission. To change/restart a paused front, explicitly
   cancel it and submit a new authorized request.

The initial slice launches an *already assembled* cohort; gathering,
individual rally posts, reinforcement replacements and automatic target
reanchoring remain future work. Ordinary Attack uses the existing Cautious
risk contract, not the special forecast-approved siege exemption. L0
`Unstarted` and target ranking are available to decision consumers, not
a new global scheduler. 64 open front records, 512 actors, 2048 targets and
32768 projected pairs are bounded extraction safety limits. The original
ordinary director did not impose a strategic maximum front count.

## Asset operations

The site status distinguishes Unseen, Threatened, Open, Owned, Unavailable
and Unresolved. Capture scoring only uses currently visible resolved facts.
Bounded memory returns map **cells only** for future scouting; no remembered
entity may be attacked or captured. Missing observations do not prove
destruction or ownership. Public nonhostile candidates may be ranked, but
the current active CaptureFrame contract supports positively hostile targets
only; no neutral Capture or speculative purchase is activated.

`Controller::plan_asset_capture` filters the explicitly supplied engineers
through current site and actor/target approach evidence; it delegates to
the existing Capture task allocation (exclusive target claim). Existing
CaptureBook and receipt reconciliation remain the only native attempt owner.
New proposals require a current site/route review, while a positively
observed ownership change still completes the actual task. No new independent
capture state machine or simulated ownership transfer was introduced.
Full asset clearance/muster/recruitment/exploitation scheduling and site
failure/backoff bookkeeping are still partial; memory is an opt-in service.

## Asset recovery

`Controller::plan_remote_yard_recovery` requires a distinct surviving owned
yard and native safe/reachable prospective origin and perimeter exit.
Remote self-built healthy outposts are not salvage candidates. The legacy
health/attacker criteria allow a truly threatened isolated outpost, while a
captured remote yard can qualify without that emergency. Existing planned or
unresolved conversion excludes the candidate anchor. A new remote recovery
is serialized while any pack is awaiting its exact successor.

The chosen home identity, post key and coordinates are pinned. Before each
new Pack or return Move, the Controller rechecks the current corresponding
native evidence. A current exact PackReceipt still binds the successor
through `recovery::successor` — never "nearest new unit". Return requires a
currently owned successor, surviving anchor and actual successor-to-post
route. A coordinate reached after loss of the pinned anchor does not mark
the remote return complete; it remains blocked until current conditions are
valid, or the finite task pauses. No silent reanchor or native ability writes
are introduced. Existing lower-level explicit recovery APIs remain, so this
new remote-salvage evidence gate applies specifically to the new entry point.

## Architecture cross-check and limitations

- KNOW-02 / DEC-01 / RES-01: L0 only advises; explicit L1 target; Coordinator
  remains the exclusive Task owner. Metadata does not acquire or renew a grant.
- AUTH-01/02/03/04: plan and current per-proposal review respect actual scope
  and native eligibility; L4 still sees the current authority epoch/revision.
- KNOW-03/04 / EFFECT-01/02: projections, task submission, current effect and
  verified lifetime transition are different evidence. No guessed hidden
  facts, native orders, or synthetic progress.
- TASK-01/02/03: independent task identities, genuine observed progress,
  finite wait/pause, explicit release. Group resume/reassembly is incomplete;
  paused group renewal requires explicit replan rather than per-task resume.
- Already accepted native orders are not retroactively withdrawn by an L2
  veto. No guarantee of physical stop, return, or tactical safety is made.
- All new host projection fields must be populated by real legal RuleSet /
  Observation reads; the existing Move-only WASM guest does not populate
  them. Real Controller execution with an adapter and actual gameplay
  remain unverified. Candidate tests use synthetic source-level World fixtures.

## Validation

- 87 active Rust sources, 282 candidate Rust tests (20 added in
  `tests/ordinary_80_contract.rs`). Existing explicit World fixture updated
  for the optional projection fields.
- 66 Assist inventory records, 15 explicitly unreviewed; touched records
  remain partial algorithm connections, not end-to-end migration.
- Independent legacy SHA-256/length checks against the original VERA20K ZIP,
  existing Python import/command checker, migration reference checks and
  output ZIP integrity checks performed.
- `cargo test --offline` and `cargo fmt --check` attempted, but cargo is
  unavailable here. No Rust compilation, formatting, test execution, WASM
  loading or gameplay verification is claimed.

## Next batch

Continue capture_access, joint_ops and tactical avoidance/micro/unstuck policy.
Implement a persistent L2 gathering/reinforcement front lifecycle and
operation-aware resume/reanchor after the native projections are available.
Integrate actual host data and command receipts, then execute Rust tests and
WASM/host scenario verification; audit remaining Assist inventory.
