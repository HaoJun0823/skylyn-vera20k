# SkyLyn v1.0 — Continuation 58

## Objective

Increase per-round migration scope and answer the growing uncertainty around overall completeness. This continuation adds the remaining distinct Mind Control rule path from the Legacy siege/tactics behavior and records a module-by-module migration triage of the Legacy Assist tree.

## Implementation

### 1. `l0/siege_counter.rs`

Added `mind_control_reach` over adapter-resolved weapon projections.

Legacy semantics preserved:
- Ignore `NeverUse` weapons.
- Require the weapon's Warhead to be Mind Control.
- Do not require positive damage.
- Do not require an anti-ground projectile.
- Convert maximum range to cells using ceiling division.
- Preserve `Some(0)` for a valid zero-range Mind Control weapon.

The last point matters because Legacy `dangerous_battery` checks whether Mind Control reach is `Some`, not whether the numeric reach is positive.

### 2. `l0/site_risk.rs`

Added `FireEnvelope::resolve_control_weapons`.
- Computes control reach separately from direct ground damage.
- Explicitly clears the control envelope for a target known to be immune.
- Requires the native adapter to resolve target immunity; the pure kernel does not guess.

### 3. Migration inventory

Added `docs/V1_MIGRATION_INVENTORY_58.md`, a tree-level triage of all 56 Legacy Assist module declarations, with likely active counterparts and evidence status. It deliberately distinguishes a related active module from proven semantic parity. It lists outstanding adapter, lifecycle, behavior parity and runtime validation obligations.

## Tests

Added three candidate tests:
- Mind Control reach is independent of weapon damage and projectile AG.
- `Some(0)` is preserved; `NeverUse` is excluded.
- Site Risk control reach respects target immunity.

## Validation and limits

- 50 active Rust source files.
- 160 candidate `#[test]` functions across active Rust source and `tests/`.
- 472 preserved Legacy files.
- Legacy SHA-256/length, Cargo manifest/import and command-boundary static verifier passes.
- `cargo test --offline` and `cargo fmt --check` could not execute because the environment denied launching `cargo`.
- No Rust compile, executed tests, WASM load or gameplay success is claimed.

The inventory is a triage, not a completion percentage. No Legacy source, research root, frozen architecture or license terms are modified.

Packaging inventory: 50 active Rust files; 160 candidate test functions; 472 preserved Legacy files.
