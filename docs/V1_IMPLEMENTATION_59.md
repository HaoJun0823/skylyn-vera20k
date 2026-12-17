# SkyLyn v1.0 — Continuation 59

## Objective

Close the remaining semantic gap between Continuation 58's standalone Mind Control reach function and the dangerous-battery/site-risk path. A host should not have to independently calculate and manually copy the Mind Control reach into `BatteryRulesProjection`.

## Changes

### 1. `l0/siege_counter.rs`

Added `BatteryRulesProjection::from_weapons(is_building, is_base_defense, weapons, leptons_per_cell)`.

It derives `mind_control_reach` from the exact weapon projection list using `mind_control_reach`, while retaining the same weapon list for generic AG battery reach. This preserves:
- `None`: no eligible Mind Control weapon;
- `Some(0)`: eligible Mind Control weapon exists, even if its range is zero;
- positive `Some(range)`: maximum rounded-up range.

### 2. `l0/site_risk.rs`

Added `YardEnemyFacts::resolve_battery_weapons`, which:
1. constructs the battery projection from current object/building flags and weapon facts;
2. derives Mind Control reach from those weapon facts;
3. computes dangerous-battery classification;
4. writes the independent settlement reach.

This closes a caller-side omission risk while leaving native RuleSet and Observation lookup in the adapter.

### 3. Tests

Added three candidate tests:
- Battery projection derives Mind Control reach from its weapon slots and classifies a control building.
- A mobile Mind Control actor has a control reach but is not a dangerous settlement battery.
- Site Risk resolves a Mind Control building without requiring a separately supplied numeric reach.

## Integration boundary

The host must still supply current building category, `IsBaseDefense`, all relevant weapon projections, Warhead flags and range values. This is not yet a native RuleSet/Observation adapter, nor does it prove the MCV loop is live in the game. The controller already contains durable maker review, blocked-site memory, task cancellation and receipt-aware deployment settlement; those remain dependent on host-resolved facts and native order execution.

## Validation

- Continuation 58 archive ZIP-tested before editing.
- Legacy 472-file integrity and static Cargo/import/command-boundary verifier rerun.
- Candidate test count and active source count recorded below.
- Cargo compile, test execution, formatting and WASM loading remain unverified because the environment does not permit launching Cargo.
- No Legacy source, research root, frozen architecture or license terms modified.

## Packaging inventory

- Active Rust source files: 50.
- Candidate `#[test]` functions across active Rust source and `tests/`: 163.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0; all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This verifier does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
