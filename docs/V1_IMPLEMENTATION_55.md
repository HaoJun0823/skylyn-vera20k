# SkyLyn v1.0 — Continuation 55

## Objective

Connect the Continuation 54 siege-counter rule kernel to the MCV Site Risk policy path. Previously the weapon kernel existed independently while `FireEnvelope::ground_fire_reach` was supplied by an unspecified adapter.

## Changes

### 1. FireEnvelope rule bridge

Added `FireEnvelope::resolve_ground_weapons(gunner, weapons, leptons_per_cell)`.

It computes the target-specific ground-fire reach using `l0::siege_counter::valid_ground_reach` and writes the result into `ground_fire_reach`. The caller must supply weapon and launcher projections resolved against the prospective target's armour from the current RuleSet.

The existing `control_reach` remains separate. This preserves the distinction between direct damage and mind-control reach.

### 2. YardSurvey integration

`YardSurvey::read` already derives:
- current route danger from active entities' direct/control reach;
- yard footprint-expanded direct-fire threats;
- longer-lived settlement-gun envelopes for dangerous batteries, including currently unpowered buildings.

The new bridge supplies its ground-fire input from the migrated weapon semantics rather than requiring a caller to invent a raw reach number.

### 3. Tests

Added two candidate integration tests:
- A target-effective 18-cell weapon becomes a YardSurvey threat and settlement envelope expanded by the two-cell footprint margin.
- A zero target-armour interaction multiplier produces no ground-fire threat.

## Boundary

No native RuleSet parser/adapter was added. The host still resolves current enemy type, weapon slots, projectile AG, target armour interaction, missile family/parameters and Gunner's current occupant weapon. This continuation connects the pure rule kernel to Site Risk; it does not claim live engine integration.

## Validation

Continuation 54 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 50.
- Candidate `#[test]` functions across active Rust source and `tests/`: 147.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
