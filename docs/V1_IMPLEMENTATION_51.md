# SkyLyn v1.0 — Continuation 51

## Objective

Continue the `review_makers` / YardSurvey input migration by making support projection identity-safe. Continuation 50 deduplicated visible enemy contacts but could still count a duplicated Census support entity more than once, potentially satisfying the local escort quota with one real unit.

## Changes

### 1. Native support identity

`SupportFacts` now carries the native `entity` identity alongside:
- current cell;
- Census availability;
- health permille;
- unit slot;
- aircraft classification.

The existing eligibility rule remains strict: available must be Known(true), health at least 600 permille, slot Infantry or Vehicle, and aircraft Known(false).

### 2. Frame-level support sanitization

`YardSurvey::read_current` now:
- excludes the maker identity from support candidates;
- deduplicates support candidates by native entity identity;
- continues deduplicating current visible enemies by identity;
- passes only the sanitized fact lists to the pure `YardSurvey::read` policy.

Unknown availability/health/slot/aircraft facts remain ineligible; they are not upgraded to known-safe.

### 3. Tests

Extended the identity sanitization test to include:
- a self-referential maker in support facts;
- the same support entity duplicated at two reported positions;
- exactly one projected support remaining.

Existing Census support tests continue to exercise the health threshold and role/availability gates.

## Boundary

This remains an engine-independent observation DTO. No native Census iterator or RuleSet/warhead/armour resolver exists in the extracted active tree. A concrete host adapter still has to populate the facts from the live game state.

## Validation

Continuation 50 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; execution restrictions are documented. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 134.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
