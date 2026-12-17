# SkyLyn v1.0 — Continuation 57

## Objective

Increase the migration slice by restoring the complete Legacy `dangerous_battery` and `battery_reach` behavior and connecting it to `YardSurvey`'s long-term settlement projection.

## Legacy semantics audited

Source: `legacy/vera20k/src/sim/strategy/assist/siege_counter.rs` and `legacy/vera20k/src/sim/strategy/assist/site_risk.rs`.

- `dangerous_battery` is true only for a Building and when either `IsBaseDefense` is true or `mind_control_reach(...).is_some()`.
- `battery_reach` is the maximum of generic AG `ground_reach` and mind-control reach.
- Generic `ground_reach` requires a weapon that is not `NeverUse`, has positive damage, and has an AG projectile. It does not use the target-armour-specific Warhead filter used by `valid_ground_reach`.
- `YardSurvey::read` retains dangerous battery reach for future settlement planning even when the building is currently unpowered. Current route/combat threat still uses operational state.

## Changes

### 1. `siege_counter.rs`

Added:
- `BatteryRulesProjection`
- `BatteryAssessment`
- `battery_ground_reach`
- `assess_battery`

The projection keeps engine queries outside the pure kernel. It explicitly distinguishes generic battery reach from target-specific immediate fire reach.

### 2. `site_risk.rs`

`YardEnemyFacts` now carries `settlement_reach`, separate from `FireEnvelope::ground_fire_reach` and `control_reach`.

Added `YardEnemyFacts::resolve_battery_rules`, which fills:
- `dangerous_battery`;
- `settlement_reach`.

`YardSurvey::read` now uses only this dedicated settlement reach for future settlement envelopes. It no longer approximates long-term battery reach from the current target-specific immediate threat envelope.

`read_current` rejects negative settlement reach.

### 3. Tests

Added seven candidate tests across the rule kernel and Site Risk bridge:
- base-defense buildings are dangerous;
- non-base Mind Control buildings are dangerous;
- mobile Mind Control actors are not settlement batteries;
- battery reach is max(AG ground, Mind Control);
- generic battery ground reach does not incorrectly apply target-specific Warhead filtering;
- unpowered batteries remain in future settlement coverage but do not become current threats;
- negative settlement reach rejects the observation frame.

## Native adapter boundary

The host still must resolve `ObjectCategory::Building`, `IsBaseDefense`, weapon slots, Weapon damage/`NeverUse`, projectile AG, and `mind_control_reach` from the current RuleSet. The pure kernel does not infer power state or query hidden objects. `operational` remains a current-threat observation fact, not a dangerous-battery classification input.

## Validation

Continuation 56 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 50.
- Candidate `#[test]` functions across active Rust source and `tests/`: 157.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
