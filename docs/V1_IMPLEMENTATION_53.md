# SkyLyn v1.0 — Continuation 53

## Objective

Continue the autoplay-v4 Site Risk observation migration by removing ambiguous first-record-wins handling for duplicate native identities.

## Changes

### 1. Deterministic identity normalization

`YardSurvey::read_current` now normalizes visible enemies and Census support facts through ordered maps keyed by native entity identity.

- An exact repeated record for the same identity is collapsed to one.
- A repeated identity with different facts is rejected as an invalid frame.
- The maker's own identity remains excluded from both lists.
- Output ordering is stable by native identity.

A conflicting enemy report can differ in position, reach, building/mobile/operational classification or dangerous-battery classification. A conflicting support report can differ in position, availability, health, slot or aircraft classification. None is silently resolved by input order.

### 2. Fail-closed behavior

On conflicting identity facts, `read_current` returns `None`; the caller must defer site review. This prevents a stale/ambiguous duplicate from masking a dangerous enemy position or artificially increasing local support.

### 3. Tests

Added three candidate tests:
- Conflicting enemy reports for one identity reject the frame.
- Conflicting support reports for one identity reject the frame.
- Exact duplicate enemy/support reports collapse to one each.

## Boundary

This remains a validated observation contract. It does not implement native RuleSet weapon/warhead/armour resolution or a live Observation/Census adapter. The native host must supply canonical same-frame facts.

## Validation

Continuation 52 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 139.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
