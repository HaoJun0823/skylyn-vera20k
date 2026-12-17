# SkyLyn v1.0 — Continuation 43

## Objective

Continue the autoplay-v4 AssistBrain migration by restoring target-specific weapon/warhead interpretation semantics used by `site_risk.rs`. The active extraction does not yet contain the legacy engine's `RuleSet`, `ObjectType`, `WeaponType`, `WarheadType`, or `Observation` APIs, so this continuation introduces an explicit rule-normalized fact contract rather than fabricating a native adapter.

## Source lineage

- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::reach_against`
- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::potential_ground_reach`
- `legacy/vera20k/src/sim/strategy/assist/siege_counter.rs::max_range_cells`
- `legacy/vera20k/src/sim/strategy/assist/siege_counter.rs::effective_ground_warhead`
- `legacy/vera20k/src/sim/strategy/assist/siege_counter.rs::valid_ground_reach`

## Changes

Added to `src/ra2/l0/site_risk.rs`:

- `WarheadInteraction`: explicit target-armour interaction result and all special non-ground-damage exclusions.
- `WeaponRuleFacts`: range, minimum range, damage, never-use, suicide, spawner and anti-ground projectile facts.
- `SpawnedMissileFacts`: actual spawned missile damage and warhead interaction when the spawn family is resolved.
- `GroundWeaponFacts`: effective warhead selection, ceil-rounded range conversion, potential threat reach, and tactical valid counter reach.
- `WeaponSource`: separates authored weapon records from Gunner's currently observed occupant weapon.
- `weapon_source_ground_reach`: prefers a compatible observed occupant weapon and only falls back to authored records when the occupied weapon cannot be resolved/confirmed.

Important behavior preserved:

1. Maximum range rounds upward to cells; minimum range is not subtracted from maximum range.
2. Potential threat reach excludes `never_use`, non-positive damage, non-AG projectiles, incompatible warheads and special warhead effects.
3. Valid counter reach additionally excludes suicide weapons and weapons whose minimum range is greater than or equal to maximum range.
4. A resolved spawner family uses the actual spawned missile's damage/warhead. A resolved missile with zero damage is rejected; it does not silently fall back to the launcher's placeholder warhead. If no spawned family is resolved, the authored weapon warhead fallback remains.
5. A Gunner uses the observed occupant weapon/range only when a compatible observed weapon is positively confirmed; otherwise authored fallback records are used, matching the legacy fallback contract.

## Explicit limitations

This is a rule-normalized policy contract, not a live ruleset adapter. It does not parse native rules, resolve weapon names, missile family IDs, target armour IDs, projectile definitions, or object types. The active extraction currently has no native rules API to call. Likewise, `WeaponSource::GunnerObserved` requires the host to provide actual occupant weapon compatibility and native occupied range; no fake occupant is inferred.

Still outstanding:

- Native `RuleSet`/`ObjectType`/`WeaponType`/`WarheadType` mapping into these facts.
- Missile spawn-family lookup against actual game rules.
- Real Gunner `GetWeapon`/occupied reach observation.
- Full `YardSurvey::read` composition from visible enemy observations and Census.
- Complete Census availability predicate and `review_makers` persistent MCV review.

## Tests

Added four candidate unit tests for ceil-rounded range/minimum range, special and zero-multiplier warhead filtering, spawned missile warhead resolution, and Gunner observed-occupant priority/fallback.

## Validation

Continuation 42 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun before packaging. Cargo compile/test/format are attempted; any unavailable toolchain is recorded without claiming success. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 120.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because the environment denied execution of `cargo`. No compile, test, WASM or gameplay success is claimed.
