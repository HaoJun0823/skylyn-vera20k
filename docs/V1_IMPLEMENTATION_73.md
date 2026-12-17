# SkyLyn v1.0 — Continuation 73

## Batch objective

Migrate the independent Defense-strip planning and final request gate from Legacy `assist/build.rs::queue_defense_in_parallel` into the active defense policy.

## Changes

Updated `src/ra2/l0/defense.rs` with two pure decisions.

### Parallel defense plan

Added `parallel_defense_plan` and `ParallelDefensePlan` to preserve:

- Immediate anti-air need when one or two approaching aircraft exceed the current AA count.
- Immediate anti-ground need for a nearby psychic threat when no ground tower exists.
- Solvent and prosperous baseline thresholds, including AA/ground targets and the nine-structure ring ceiling.
- Recovery, emergency-spending, director permission, alternate cash-asset, and power-short gates.
- Remote-asset scan timing and the 30-tick fortification cadence when ordinary defense is quiet.
- Specialized armament priority: urgent air first; otherwise urgent ground or the balanced baseline choice.

The host still projects visible threats, armed-building counts, cash sources, director state, and cadence state.

### Final Defense-strip request admission

Added `parallel_defense_request_admitted` to combine the final producer facts: separate Defense queue availability, blackout and same-frame request checks, power-reserve safety, native buildability, producer, cooldown, existing production, and legal placement. It also applies the two-strip shared-wallet check after yard, quality, and optional mobilization reserves; urgent defense waives those reserves as Legacy does.

## Candidate tests

Added three source-level candidate tests covering urgent/baseline choice, emergency override, scan cadence, and final queue/budget gates. They were not executed.

## Validation status

- Active Rust source files: 61.
- Candidate `#[test]` functions: 243. This is a source count, not a passing-test count.
- Preserved Legacy files: 472.
- `tools/verify_extraction.py`: passed for all 472 recorded Legacy hashes/lengths and active-source dependency/import/command boundaries.
- Continuation 73 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compile, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

This ports the independent Defense-strip policy but does not call it from the native Legacy producer or an RA2 Controller. The host must project the real queue, site, power, candidate, threat, and outbox facts, then submit an admitted request.

## Next batch

Continue migrating remaining Legacy build and assist policy families, recording partial coverage accurately. Defer end-to-end execution and optimization until the functional inventory is ready for review.
