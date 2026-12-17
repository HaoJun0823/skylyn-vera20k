# SkyLyn v1.0 — Continuation 76

## Batch objective

Migrate the living-unit lifecycle around common army membership, capability-selected pilots, observed attack progress, controlled-prize recycling, one-frame fallback attacks, and read-only task/capability receipts. Reconcile the migration inventory for active policy modules that earlier batches had created but the central inventory still called unreviewed.

## New active modules

- `src/ra2/l0/army_policy.rs`
- `src/ra2/l0/pilot_policy.rs`
- `src/ra2/l0/recycle_policy.rs`
- `src/ra2/l0/fallback_policy.rs`
- `src/ra2/l0/task_receipt_policy.rs`
- `src/ra2/l0/capability_receipt_policy.rs`

The six modules add 908 lines of policy and state code and are exported through `src/ra2/l0/mod.rs`.

### Shared army projection

`project_army` supplies one census-order definition of the available main fist and preserves the first living member as the deterministic anchor. `ground_guards` intentionally uses the wider fighting roster while excluding human-controlled, in-service, and aircraft actors; a Guard order must not steal an aircraft's native rearm mission.

### Capability-selected pilots and AttackWatch

`pilot_for` restores the Legacy capability precedence without type-name branches:

1. Structures and harvesters.
2. Mind-control, spy/infiltration, engineer/capture, Gunner, transport, parasite, and deploy specialists.
3. Crushers, ordinary armed fighters, and unarmed occupiers.

Pilot target preference preserves armour priority for parasite/subdue and air priority for Gunner.

`AttackWatch` keeps actor-local observed execution state. A native attack receives progress only from real approach movement, improved distance, a rearm increase, or finite-ammo consumption. Target churn is not progress. After 900 continuously sampled frames without progress, the owner receives one stall signal and the actor/target pair receives a 450-frame retry hold. Observation gaps longer than 120 frames reset the work window.

### Controlled-prize recycling

The recycling policy keeps healthy combat prizes, MCVs, harvesters, engineers, spies, resource gatherers, spawned units, transports, and mind-control support platforms out of the grinder. A candidate requires confirmed own native control, a real grinder cursor, a route of at most 44 cells, safe endpoints, and no nearby visible enemy.

Ranking preserves shortest route, larger refund, then stable actor/grinder identity. Neutral vehicle control remains optional and bounded to a ten-cell observed reach, with census-order controller precedence and native control legality supplied by the host.

### One-frame fallback and receipts

Fallback recovery is limited to 32 reviewed actors and eight accepted alternatives. It can replace only a different Attack goal that existed before review; it cannot revive Capture, travel, deployment, specialist, or safety-replacement work.

The actor/target fact record keeps every Legacy exclusion explicit: service and ownership reservations, current useful native fire, ammo and factory handoff state, hostile visibility, native admission, capture-prize protection, trade quality, control-leg proof, and safe direct fire or supported battery contact.

`ReceiptLedger` then correlates only the same actor, target, and frame with the final L2 result. Missing prior-frame receipts are counted separately from queued, standing, deferred, refused, and scope-suppressed outcomes.

### Task and capability receipts

Task receipts preserve native activity precedence: attack target, destination or destination object, parked Guard/Deploy intent, other live intent, held, then unclaimed. Counts are split across the main roster, each real squad, no-squad actors, duplicate memberships, front assignments, and tracked job kind/phase.

Capability receipts reuse the exact host-projected contribution mask. They report sampled, available, main-fist, and per-squad coverage without recomputing a Gunner's dynamic passenger profile or crediting queued/held products as live supply. Missing actors remain explicit.

## Inventory reconciliation

Six previously active modules were still marked unreviewed in `docs/v1-migration-inventory.json`. Their status now records the existing partial policy connection:

- `assist/fortifications.rs` → `src/ra2/l0/fortification.rs`
- `assist/frontier.rs` → `src/ra2/l0/frontier.rs`
- `assist/naval.rs` → `src/ra2/l0/naval.rs`
- `assist/siege_counter.rs` → `src/ra2/l0/siege_counter.rs`
- `assist/site_risk.rs` → `src/ra2/l0/site_risk.rs`
- `assist/walls.rs` → `src/ra2/l0/walls.rs`

This is an inventory correction, not a claim that native Controller integration is complete.

## Candidate tests

No test code was added or executed. The 243 candidate `#[test]` functions remain a source count, not a passing-test count.

## Validation status

- Active Rust source files: 72.
- Candidate `#[test]` functions: 243.
- Preserved Legacy files: 472.
- Assist inventory entries: 66; 33 remain explicitly unreviewed, down from 45 before this batch.
- Legacy SHA-256/length, migration JSON, dependency/import, and command-boundary checks: passed.
- Continuation 76 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compilation, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

Rule/capability interpretation, living census construction, native target and cursor checks, safety projection, Outbox/L2 admission, log serialization, and command receipts remain host responsibilities. These modules are deterministic policy/state kernels and are therefore recorded as partial algorithm connections.

## Next batch

Continue with a larger strategic-reading group, prioritizing doctrine, terrain/strategic-board evidence, and reconnaissance state. Optimization and interface consolidation remain deferred until broad functional coverage is complete.
