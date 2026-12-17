# SkyLyn V1 · Continuation 87 — Native smoke bridge and test gate

## Scope and actual changes

C87 moves from internal algorithm inventory to an **opt-in headless native
integration slice**, not a full replacement of AutoPlay. The supplied
VERA20K v4 `cd3087b954` source has a public external Brain port. This
increment places a new SkyLyn Brain in its separate autoplay policy crate,
selected only by `autoplay-match --brain skylyn-smoke`. Existing `retail`
(default) and `v2` branches are unchanged; the core engine is unmodified.

- Native host calls `Brain::think` with read-only `Observation`.
- Deterministic one-actor choice: own, native-orderable, idle/area-guard
  stock ordinary infantry or tank, unclaimed by player/team, positive
  health, no known transport/repair/factory handoff, conventional ground
  locomotor. The smoke waits at most 120 native ticks for a visible,
  currently walkable and zone-reachable nearby destination.
- Canonical native tuple is encoded reversibly into the adapter's
  `CellKey` (not a WASM Cell handle). StableIdCursor is documented as
  monotonic per native match (`src/sim/world/substrate.rs`); a fresh brain
  owns its single session and never rebinds an armed ID. Owner/type/lifetime
  and scope are rechecked each observed tick.
- One explicitly scoped Forces grant enters `Controller::plan(Reach)`,
  Actor/L4, and Gateway. The writer accepts only one exact Move for that
  actor/cell, via native Outbox::want. No direct command stream, no SIM
  mutation, no parallel original brain, no production or abilities domain.
- Outbox acceptance is *not* L2 admission. Native callbacks correlate the
  actor and full Goal; refused/deferred/suppressed/standing-without-queue
  stop the probe; manual handoff cancels it. A different receipt does not
  change this task. No retry or automatic Stop, Guard or fresh actor.
- Actual native queue admission precedes later observed position and
  SkyLyn task Satisfied. If no matching receipt or no progress/deadline,
  fail closed. Native exact-cell arrival is required; near-cell arrival
  without exact evidence is not success. Cancellation does not undo
  an already issued native command.
- The adapter uses scope-only Assist observations. It deliberately does NOT
  construct an OrderFrame from facts private to core (e.g. warp/service
  internals), a tactical CombatFrame, or a complete strategic census. Full
  native gate proofs and host wiring remain work. This single submission
  uses the original Board admission; it does not bypass the Board.

## Files

- `adapters/vera20k-native/skylyn_bridge.rs`: native policy integration with
  five candidate Rust unit tests (exact tuple/actor and receipt correlation,
  writer allow-list/budget, negative receipts/manual handoff).
- `tools/prepare_native_smoke.py`: validate pinned baseline hashes of 4
  engine files, reject unsafe archive entries, copy the original ZIP into a
  NEW isolated destination and install the bridge + SkyLyn dependency;
  original source ZIP never modified. The modified engine lockfile adds the
  dependency-free path package without refreshing other resolutions.
- `tools/run_native_smoke.py`: native offline harness, process status and
  exact four-stage correlation gate, exclusive trace log.
- `tools/validate_release.py`: explicit static tests, Rust core/host tests,
  optional SDK wasm build; missing cargo cannot yield compile PASS.
- `tools/test_native_smoke.py`: 12 executed Python adversarial/static
  tests for installer anchors and trace checks. These are not native Rust
  simulation tests.

## Actual verification in this environment

| Check | Result |
|---|---|
| All 472 selected Legacy files checked against original ZIP | PASS |
| Four exact native baseline hashes, 9,149 safe ZIP entries, patch anchors and TOML/lockfile consistency | PASS |
| Full original engine ZIP extracted into a separate temporary test tree and patched | PASS |
| 8,678 nonmodified regular engine files compared byte-for-byte via SHA-256, 99 active Rust source files and bridge copied intact | PASS |
| Python negative/positive contract tests | PASS (12/12) |
| Rust core test compilation/run (400 source candidates) | BLOCKED: cargo/rustc not installed |
| Native bridge Rust candidate tests (5) and engine build | BLOCKED: compiler unavailable |
| Actual native queue, observed arrival, headless gameplay | NOT RUN |
| SDK Wasm compilation / load / interactive gameplay | NOT RUN |

C87 has **99** active engine-independent Rust files and **400** existing
core candidate tests; C87 adds **1** external native Rust adapter file
containing **5** additional candidate tests. No new claim of migrated
algorithm completion or executed Rust tests. See `C87_VALIDATION.json`
for current gate output.

## Remaining release blockers

Full current live-world projection for all L0/L1/L2 policies; native Attack,
production/placement, capture, transport, economy, superweapon and
Chronosphere command/receipt paths; user controls/HUD interactive routing,
full lifecycle and deterministic match comparison; Ares paid two-stage
receipt model; original scenario tests and actual gameplay parity. The
separate SDK guest remains Move-only and experimental. The new headless
mode is a test slice, not a replacement game client or full automation
release. See Chinese test runbook `TEST_START_87.md`.
