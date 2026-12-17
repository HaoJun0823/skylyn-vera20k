# SkyLyn v1.0 — Continuation 50

## Objective

Advance the autoplay-v4 Site Risk migration at the Observation boundary. The pure `YardSurvey::read` existed, but callers could supply an arbitrary slice without a frame-level freshness/identity guard. Add an explicit adapter-facing observation contract that fails closed on stale facts and sanitizes duplicate/self contacts.

## Changes

### 1. `YardObservationFrame`

Added to `src/ra2/l0/site_risk.rs`:
- observation tick;
- maker identity and current cell;
- prospective yard footprint dimensions;
- current visible-enemy facts;
- eligible-support candidate facts.

The contract explicitly requires the adapter to populate enemies from the current visible-enemy iterator, not historical contacts.

### 2. `YardSurvey::read_current`

Added a freshness-checked constructor:
- Requires `observed_at == now`.
- Rejects zero-sized yard footprints.
- Excludes the maker's own entity identity from the enemy list.
- Deduplicates enemy contacts by native entity identity before threat projection.
- Delegates actual threat/footprint/support semantics to the existing pure `YardSurvey::read`.

On stale or invalid input it returns `None`; the caller must defer review rather than infer safety.

### 3. Tests

Added two candidate tests:
- Stale observation and invalid footprint are rejected.
- Maker self-contact and repeated enemy identity cannot duplicate threat pressure.

## Important boundary

This is not a concrete VERA20K SDK adapter. The current repository has no native Observation/RuleSet host crate or adapter source in this extraction. The host must still resolve:
- current visible enemy identities/cells and operational status;
- target-specific weapon/warhead/armour reach and mind-control reach;
- dangerous-battery classification;
- current maker yard type/foundation dimensions;
- full `Census::available`, health, slot and aircraft eligibility.

The frame API makes those obligations explicit and prevents stale/duplicate inputs from being silently treated as current. It does not claim the native data extraction is complete.

## Validation

Continuation 49 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; environment restrictions are recorded. No Legacy source, research root, frozen architecture or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 134.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
