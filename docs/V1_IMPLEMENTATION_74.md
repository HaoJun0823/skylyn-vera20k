# SkyLyn v1.0 — Continuation 74

## Batch objective

Migrate the request-execution half of Legacy `assist/build.rs::build_next`: bounded saving, queue ownership, final funding, mining reserve protection, site preflight, and the state changes around a submitted or deferred construction request.

## Changes

Added `src/ra2/l0/construction_policy.rs` and exported it from `src/ra2/l0/mod.rs`.

### Construction request state machine

`decide_construction_request` accepts one already-selected type and returns one of three explicit actions:

- `Declined(reason)` when native, queue, funding, power, reserve, or placement facts refuse it.
- `Saving` when an authorized bounded reserve is still accumulating real credits.
- `Queue { type_id, queue }` when the native Building or Defense strip may receive the request.

It preserves the independent Building/Defense strips, the early both-busy behavior, native `CanBuild`, producer, blackout, current production, request cooldown, and same-frame line proposal gates.

### Bounded investment and plan holds

Added the general one-minute investment bank used by optional research, including its fixed appointment, one measured-income funding horizon, displacement/expiry behavior, and 450-frame retry delay. Repeated selection of the same target cannot renew its deadline.

The decision also carries the 600-frame plan-step hold. A still-active hold keeps its original deadline; selecting a new step starts one fixed deadline. A failed site preflight clears the plan hold, yard reserve, and optional research appointment.

### Recovery, research, and reserve policy

Migrated the request-specific yard reserve branches for:

- First-refinery recovery.
- Focused outpost refinery saving.
- Power-short recovery.
- Missing mobilization factory and income-recovery Power/Weapons requests.
- Foreign technology, prerequisite generators, Radar/Aircraft/Tech, and strategic facilities through the bounded research bank.

The final funding gate distinguishes essential requests from discretionary construction, protects an active quality-unit reserve, and keeps the next required harvester funded unless the structure earns or powers the economy.

### Site preflight lifecycle

The host supplies the placement search result. A legal site clears the retry and continuation page. A failed search records the next scan page when available, starts the 150-frame retry window, releases optional research saving, and prevents purchase of a building that has nowhere to deploy.

The returned state update names every effect that the native adapter must apply: plan hold, yard reserve, research bank, research wait, site retry, and scan page.

## Candidate tests

No test code was added or executed in this batch. The existing candidate test-function count remains a source count, not a passing-test count.

## Validation status

- Active Rust source files: 62.
- Candidate `#[test]` functions: 243.
- Preserved Legacy files: 472.
- Legacy SHA-256/length and active dependency/import/command boundary checks: passed.
- Continuation 74 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compilation, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

Candidate discovery, native placement search, command submission, and receipt reconciliation remain host work. The new state machine makes those responsibilities explicit but is not yet called by the native AutoPlay controller.

## Next batch

Continue migrating remaining Legacy Assist feature families. After functional coverage is complete, connect the pure policies to the Controller and then perform compile repair and behavioral evaluation.
