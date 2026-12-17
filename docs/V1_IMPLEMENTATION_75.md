# SkyLyn v1.0 — Continuation 75

## Batch objective

Migrate four remaining Legacy Assist policy families in one batch: living-army readiness, the optional opening mobilization wave, passenger/carrier weapon combinations, and local convergence/front-stall evidence.

## Changes

Added and exported four active Rust modules:

- `src/ra2/l0/readiness_policy.rs`
- `src/ra2/l0/mobilization_policy.rs`
- `src/ra2/l0/combination_policy.rs`
- `src/ra2/l0/convergence_policy.rs`

Together they add 616 lines of policy and state code without modifying any preserved Legacy source.

### Living-army readiness projection

`project_readiness` reconstructs Legacy's ordered ownership projection from host-verified unit facts. It separates:

- hard specialist claims and native service holds;
- exclusive actors that cannot return to ordinary squads;
- joint-operation actors detached from the main army;
- temporarily borrowed guards and muster units;
- borrowed defenders whose strength remains observable before their loan is excluded;
- reconnaissance, warp-transit, and superweapon-transition holds.

`readiness_counts` provides the compact roster, available-strength, and available attack-member census used by strategic diagnostics.

Ferry prize discovery, reconnaissance owner reconciliation, and detailed native order diagnostics still require the host's live tables and observations.

### Opening mobilization policy

The complete bounded mobilization state machine is retained with Legacy's disabled-by-default feature flag, 9,000-frame deadline, 45-frame sampling cadence, three-vehicle/650-point release threshold, and recovery behavior when production or yards disappear.

The migrated line-vehicle score rejects miners, aircraft, naval units, Gunner carriers, spawned weapons, suicide/area/special-warhead modes, and weak anti-armour interactions. Candidate selection preserves the quality × strength ÷ cost ranking and stable lower-cost/type tie order.

During an active wave, core infrastructure remains admissible. Radar or Aircraft infrastructure is admitted early only when a real repeatable paradrop provider leaves two line vehicles funded.

Rule parsing, producer lookup, live readiness census, and native purchase submission remain host projections.

### Passenger and carrier combinations

The new combination policy preserves the distinction between two native interactions:

- Gunner carriers use the one passenger-selected chassis weapon and value only its incremental gain over the empty chassis.
- Open-topped carriers score the explicit passenger transport weapon, or the native primary/secondary alternatives when no explicit slot exists.

Only direct effects with known projectile evidence contribute generic sustained-fire value. Visible target matches inside the 32-cell front radius override the generic estimate, including a known-but-incompatible front that correctly scores zero.

Native Gunner slot resolution, OpenTransportWeapon lookup, and target-specific weapon matching remain host-owned.

### Local convergence and stalled-front evidence

The convergence module migrates:

- mobile local-threat classification without treating passive miners or spawned auxiliaries as alarms;
- refinery/harvester/yard proximity and bounded recall ranking;
- continuous 90-frame front sampling;
- meaningful 2–10% damage progress resets, clamped to 10–50 HP;
- 1,080-frame stall review, 1,200-frame bounded deferral, and observation-gap reset;
- gun-line exclusion with an explicit all-candidate fallback requirement.

Visibility must be established before the host supplies building health. The policy never converts missing observation into a kill and never emits an attack command.

## Candidate tests

No test code was added or executed in this batch. The existing 243 candidate `#[test]` functions remain a source count, not a passing-test count.

## Validation status

- Active Rust source files: 66.
- Candidate `#[test]` functions: 243.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, migration JSON, dependency/import, and command-boundary checks: passed.
- Continuation 75 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compilation, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

All four modules are pure policy. RuleSet/Observation projection, live owner reconciliation, native target and weapon resolution, command submission, and Controller scheduling remain outside this batch. The migration inventory therefore records these sources as partial algorithm connections rather than complete migrations.

## Next batch

Continue with larger groups of still-unreviewed Assist families, prioritizing census/composition/doctrine and reconnaissance/coordination state before any optimization pass. Controller wiring and compile repair remain deferred until functional coverage is substantially complete.
