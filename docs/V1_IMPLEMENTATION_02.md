# SkyLyn v1.0 · Continuation 02

## Scope and baseline

This cumulative source continuation starts from the actual `SkyLyn_V1_Continuation01_Source.zip` (SHA-256 `4f29cc759677e8667001e1421a646c2d579d896b51616ce3f7370ea853533ee2`). The research root, its frozen v1.0 documents and its licensing are not included or changed. The implementation remains independently buildable, with the same Cargo package and pinned SDK dependency. The original AutoPlay source and experimental records remain in the implementation repository.

This is an implementation increment, not a claim of complete AutoPlay migration. The environment has no Rust toolchain or game runtime; the added Rust tests have not been executed. The pinned public SDK revision could not be retrieved through the available web access. The Copilot still has only the previously implemented native Move writer. New production, attack, hold, escort and tactical observations require a verified real host adapter; the deterministic test sinks are not a host implementation.

## Actual changes

| Responsibility | Active code | Behavior and limits |
|---|---|---|
| L0 | `ra2/l0/tactical.rs` | Legacy threat coverage, reload step ranking, shell exposure, bounded escape ranking and clearance arithmetic. Input requires per-actor legal observations. No new target/lease or native action is created by L0. |
| L0 | `ra2/l0/escort.rs`, `ra2/l0/mod.rs` | Legacy two-cell-behind follow-post geometry; current attack/escort eligibility uses positively interpreted capability evidence. Missing/unknown capability excludes the candidate. |
| L1 | `ra2/world.rs::Goal`, `ra2/controller.rs::Intent` | Explicit attack target and risk state; explicit protected identity and escort destination. No new autonomous grand strategy. |
| L2 | `core/coordination.rs` | Durable paused task, retained goal/progress, explicit resume with a new time budget and revision, atomic replacement of an existing guard, current authority/resource validation. |
| L2 | `ra2/guard.rs`, `ra2/team.rs`, `ra2/production.rs` | Exclusive default guard for observed, authorized actors; replacement by an explicitly assigned task; no guard before positive factory delivery release; unresolved production attempts quarantine both line and factory. Team membership retains individual actors. |
| L3 | `ra2/actor.rs`, `ra2/combat.rs` | Attack intent retains target and risk; local guard target selection uses actual in-range compatibility. Escort follows a named own unit using verified posts, never commands it. Local attack progress uses current approach or the same-target/same-weapon firing-cycle sample, not enemy health decreases. |
| L4 | `ra2/l4.rs`, `core/gateway.rs` | Action translation, bounded reload kite and shell dodge, original attack restoration, native command interval, revision checks and positive-observation-gated idempotent attack retry. No new direct native write path. |

### Task lifetime and authority

`Assigned`, `Running`, `Blocked` are active; `Paused` is not active and retains the original goal and historical best progress. Deadline, no progress and impossible conditions pause rather than erase an unfulfilled goal. `Satisfied` and authorized `Cancelled` are terminal. On pause, this implementation releases active leases; an explicit resume reacquires them atomically. Separate uncertain native effects remain quarantined. A guard may occupy a free actor while a different historical task is paused. A replacement is fully validated before any guard is cancelled. A failed assignment leaves prior leases intact.

An explicit L1 `resume_task` can renew a force task's deadline and revision under the same grant, if the original actor and currently observed goal remain eligible. No silent substitution is made. Grant loss or epoch change cancels the old generic task, including paused tasks; reauthorization requires new assignment rather than revival. The coarse whole-authority epoch remains inherited from Alpha 01. A caller and host must advance it for delegation changes. The gateway requires task identity and revision; delayed observation APIs must pass the original revision. `observe` is for current synchronous observation only. This implementation does not yet implement a revisioned L1 decision ledger for every kind of intent. Production retains its separate durable order, and generic leaf pauses are reconciled into that order.

### Default guard

A known on-map authorized Forces actor without an active assignment receives one standard guard in the L2 ledger. Guard is local and indefinite, not a new global mission. Its target selection is constrained to positively observed compatible in-range hostile contacts within six cells of the guard anchor. A noncombat or unknown-capability actor waits unless a supported Hold action is positively observed. There is no automatic assignment to an actor absent from authority. Factory products require positive handoff release before force tasks or guard are assigned.

Guard radius (6 cells), 180-frame no-observation budget, and the decision to release active leases on pause are implementation choices, not frozen architectural constants. The current native guest has no verified Hold/Attack action, so a passive guard does not guarantee cancellation of an already admitted native action. The one-unit movement probe still ends its explicit delegation when its requested move is satisfied, paused or cancelled.

### Combat and escort

The target's disappearance does not imply destruction. Only a current explicit `Destroyed` observation for the exact lifetime identity completes Attack. Changed allegiance pauses instead of counting a kill. An observed goal effect does not establish AI causal credit. The fire-cycle progress heuristic requires the same target/weapon/attempt and a time interval; it is evidence of task-related activity, not proof of a hit. Progress caused by unrelated target HP loss is not counted. Approach evidence requires actual own-position change toward a stable observed target position. Full causal accounting is not implemented.

L4 can divert an ongoing attack once for a verified reachable short post, only while a current combat frame supports the target and movement. It uses legacy shell blast and reload-step ranking. It records the diversion only on actual gateway attempt. It restores the original attack after reaching the post or a finite time limit (up to 30 frames, then subject to gateway admission). A 45-frame interval bounds repeated diversions. An Advance risk state forbids backward kite and only permits a dodge with no increase in distance to target, at most 15 frames estimated travel. These intervals are implementation choices. A stale/missing frame never licenses a new attack or evasion. An identical Attack can be retried after 45 frames only if a current native target observation positively shows the original intent is not in effect. This is an idempotent attack-only retry in Controller, not a production retry. No guarantee of actual native movement, hit, or timing is claimed.

The Escort goal has a fixed protected identity and destination. The escort follows the protectee, not a building footprint or guessed native target. It uses the migrated two-cell-behind post calculation and the original four-cell follow distance; a safe nearby fallback is allowed only among verified current posts. In-range local defense is allowed while close, without replacing the escort commitment. Both actual arrival of the protected unit and proximity of the escort are required for completion. The protected unit can be player-controlled: it is observed lawfully but never assigned or commanded by this task. This is a limited escort slice, not the old complete defensive-force borrowing policy or full capture/MCV extraction plan.

## Candidate tests and verification status

- `tests/ownership.rs`: pause preserves task identity and historical progress, old revision is denied after resume, revoked paused task cannot regain authority, failed atomic replacement leaves leases intact.
- `tests/combat_contract.rs`: V-03 original attack restored after dodge, reload-kite versus Advance, forward-compatible dodge, wrong progress attribution, explicit destroyed versus missing, stale observation, observed lost-intent retry, default guard and resumption, escort without taking command of the protectee, in-range and capability guard restrictions.
- Existing production/Team/movement tests are retained with updated pause/guard assertions.
- All these are candidate Rust tests, **UNTESTED** here. No real V-01–V-04 conformance pass is claimed.

The previous `docs/V1_IMPLEMENTATION_01.md` is historical. Its statements about generic terminal timeout and lack of guard describe the old snapshot, not current code. Use this record for Continuation 02. Run `cargo test --offline` and `cargo fmt --check` in a Rust 2024 toolchain; the new code may need formatting and compile fixes. Then build the pinned guest independently and supply real observation/receipt interfaces before enabling unsupported operations.

## Remaining work

Actual SDK adapter coverage and complete L0 live rules interpretation; full economy/build/production selection; remaining micro, combined units, specialist repair, naval and superweapon policies; verified capture and wall-breach access; transport and durable capture/pack/return operation; full Bot adapter; identity/authority and end-to-end conformance. Current escort does not implement cross-operation resource commitments or capture ownership conversion. Do not infer any of those functions from the added data types or tests. Legacy files remain available for migration.

## Executed static verification

- 472 original legacy-source manifest entries matched exact recorded SHA-256 and lengths.
- All 2938 archived legacy/data files matched Continuation 01 byte-for-byte; no previous files deleted.
- Original GPL-3.0-only LICENSE unchanged; Cargo/import boundary verifier passed.
- All declared active module paths and inventory references exist; removed TaskState variants have no remaining active code/test/adapter references.
- 24 active Rust source files; 40 candidate Rust tests (27 previously, 13 added in this continuation).
- Rust compilation, candidate tests, WASM construction and game execution: **UNTESTED / BLOCKED by toolchain/host availability**.
