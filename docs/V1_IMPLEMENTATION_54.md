# SkyLyn v1.0 — Continuation 54

## Objective

Begin restoring the autoplay-v4 `siege_counter` rule interpreter, rather than adding another Site Risk DTO validation layer.

## Changes

Added `src/ra2/l0/siege_counter.rs` and exported it from `ra2::l0`.

### Migrated pure semantics

- `max_range_cells`: ceil-rounds native range leptons to cells and clamps negative range to zero.
- `WarheadProjection::damages_target`: excludes mind-control, locomotor, Ivan bomb, parasite, bomb-disarm and temporal warheads; requires a target-specific positive interaction.
- `effective_ground_warhead`: when a spawner resolves to a missile family, evaluates the spawned missile's actual damage and warhead. An ineffective resolved missile does not fall back to the launcher's placeholder warhead. If no family resolves, the legacy normal-warhead fallback remains.
- `valid_ground_reach`: excludes Gunner type-level slots, never-use/suicide/zero-damage weapons, non-AG projectiles, ineffective target warheads, and weapons with `MinimumRange >= Range`; returns the greatest remaining range.

### Adapter boundary

`WeaponProjection`, `WarheadProjection`, `ProjectileProjection` and `LauncherProjection` are engine-independent facts. The native adapter must resolve:
- weapon records and their native range/minimum range;
- projectile AG capability;
- target armour's Warhead interaction/can-fire/multiplier;
- launcher Spawns value and missile-family parameters;
- the currently occupied weapon for Gunner entities.

The module does not parse INI, query hidden entities, or infer missing RuleSet data. Missing missile-family resolution follows the Legacy normal-warhead fallback, while unresolved target/weapon facts should not be represented as fabricated projections.

### Tests

Added six candidate unit tests for range rounding, V3-style spawned missile warhead resolution, invalid resolved missile behavior, unresolved spawner fallback, minimum-range/Gunner/projectile gates and special/zero-interaction warheads.

## Limitations

This is the pure rule kernel only. It is not yet wired into `YardSurvey::read_current`, the native RuleSet adapter, live AA/occupied-weapon observation, or Controller's battery selection. Legacy behavior for live Gunner occupant weapons and target-specific armour must be connected by the host adapter in a later continuation.

## Validation

Continuation 53 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 50.
- Candidate `#[test]` functions across active Rust source and `tests/`: 145.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
