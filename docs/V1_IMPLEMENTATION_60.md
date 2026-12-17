# SkyLyn v1.0 — Continuation 60

## Objective

Broaden the migration slice beyond the expansion/siege path. This continuation migrates a meaningful part of Legacy `assist/build.rs` defensive-building selection: weapon-derived armament, defensive-ring census, and the urgent anti-air branch.

## Source behavior reviewed

Legacy source: `legacy/vera20k/src/sim/strategy/assist/build.rs`.

Functions/semantics:
- `armament`: skips `NeverUse`; derives range from weapon range rounded up to cells; reads AA/AG from the named projectile; if the weapon has no projectile section, Legacy defaults to AG.
- `armed_defenses`: counts only armed buildings, excludes the construction yard, counts AA-capable structures separately.
- `ANTI_AIR_SHARE = 3`.
- `defense_building` urgent AA branch: enemy air pressure or a preventive two-refinery/two-defense baseline; maintain the one-in-three AA share; among eligible AA candidates prefer dual-purpose ground capability, then cost.

## Changes

Added `src/ra2/l0/defense.rs` and exported it from `l0/mod.rs`.

Public pure-kernel API:
- `WeaponProjection`
- `Armed`
- `armament`
- `DefenseCounts`
- `armed_defenses`
- `ANTI_AIR_SHARE`
- `DefenseCandidate`
- `anti_air_choice`

The host supplies resolved weapon/projectile facts, current observed defensive buildings, current enemy-air evidence, refinery count, and candidates that already passed native legality/ownership/prerequisite/producer checks. The kernel does not inspect hidden objects or fabricate a build command.

## Tests

Added five candidate tests:
- `NeverUse` exclusion and missing-projectile AG default;
- AA/AG derived from projectile facts;
- construction yard and unarmed building exclusion from ring;
- enemy-air and preventive-cover gates;
- one-in-three mix and dual-purpose/cost ordering.

## Scope boundary

This is a substantial, executable pure-policy slice of Legacy `build.rs`, not the full build planner migration. Not yet migrated/connected here: named `[AI] BaseDefenses` fallback candidate discovery, country-exclusive defense selection, strategic funds and reserve gates, placement-site safety, queue submission, parallel queueing, and reconciliation of native production receipts. Native RuleSet/Observation/Census adapters remain necessary.

## Validation

- Continuation 59 ZIP integrity checked before editing.
- Legacy 472-file SHA-256/length verifier and static Cargo manifest/import/command-boundary checks rerun.
- Rust compile/test/format and WASM loading remain unverified; Cargo execution is denied in this environment.
- No Legacy source, research root, frozen architecture, or license terms changed.

## Packaging inventory

- Active Rust source files: 51.
- Candidate `#[test]` functions across active Rust source and `tests/`: 168.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
