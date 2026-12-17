# SkyLyn v1.0 — Continuation 52

## Objective

Harden the autoplay-v4 Site Risk adapter DTO against malformed native projections. Safety decisions must not interpret impossible weapon ranges or health values as valid facts.

## Changes

### 1. Support health domain

`SupportFacts::eligible` now requires health in `600..=1000` permille, in addition to Known(true) availability, Infantry/Vehicle slot and Known(false) aircraft classification.

A health value above 1000 is no longer accidentally accepted as an exceptionally healthy defender.

### 2. Frame validation

`YardSurvey::read_current` rejects the entire frame when:
- any visible entity has negative ground-fire reach;
- any visible entity has negative control reach;
- any known support health exceeds 1000 permille.

Returning `None` causes the caller to defer the review. It does not quietly clamp malformed adapter facts into a potentially safe result.

### 3. Tests

Added candidate tests for:
- negative rule-derived range rejection;
- impossible support health rejection at the frame boundary;
- direct ineligibility of health above 1000 permille.

## Boundary

This validates adapter-supplied values; it does not implement native RuleSet parsing, warhead/armour effectiveness, power state, Census enumeration or Outbox/command integration. Those remain host-adapter responsibilities.

## Validation

Continuation 51 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 136.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
