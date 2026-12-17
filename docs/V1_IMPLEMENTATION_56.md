# SkyLyn v1.0 — Continuation 56

## Objective

Restore the Legacy `siege_counter` Gunner behavior. A Gunner's current firepower belongs to its current occupant, not to the Gunner type's weapon records.

## Changes

### 1. Shared weapon validation

Refactored `siege_counter` weapon validation into a shared internal `weapon_ground_reach` predicate. It retains the existing gates:
- known positive damage;
- not NeverUse or Suicide;
- anti-ground projectile;
- effective target-specific warhead;
- `MinimumRange < Range`;
- positive range after leptons-to-cells conversion.

### 2. Explicit occupant path

Added `occupant_ground_reach(Option<(WeaponProjection, LauncherProjection)>, leptons_per_cell)`.

- `Some` evaluates only the currently observed occupant weapon.
- `None` returns zero reach.
- `valid_ground_reach(gunner = true, ...)` continues returning zero for type-level slots.

### 3. Site Risk bridge

Added `FireEnvelope::resolve_gunner_occupant_weapon`, which writes the occupant-derived reach into `ground_fire_reach`. It intentionally does not infer the occupant or weapon; the native Observation adapter must provide the current occupant weapon projection.

### 4. Tests

Added three candidate tests:
- Gunner type-level slots remain excluded while an occupant weapon is accepted.
- Missing occupant and invalid occupant weapon yield zero.
- Site Risk bridge replaces stale reach with the observed occupant reach and clears it when occupant evidence is absent.

## Boundary

No native Observation occupant lookup or RuleSet weapon resolution has been implemented. The adapter must still call the live occupant observation API, resolve the occupant's actual weapon and associated projectile/warhead/launcher facts, and pass that projection. This is semantic migration and an adapter contract, not a claim of live engine integration.

## Validation

Continuation 55 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 50.
- Candidate `#[test]` functions across active Rust source and `tests/`: 150.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
