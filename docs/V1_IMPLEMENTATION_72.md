# SkyLyn v1.0 — Continuation 72

## Batch objective

Close the remaining specialized selectors used by Legacy `plan::pick_available` and call the already migrated policies from the ordered plan candidate dispatcher.

## Changes

Updated `src/ra2/l0/plan_policy.rs` and `src/ra2/l0/expansion_policy.rs`.

### Specialized plan candidates

- Defense now calls `defense_building_choice`, preserving the urgent/preventive anti-air branch, country-exclusive defense quota, then general ring-defense ranking.
- Offensive and support superweapon steps now call `choose_strategic_facility` with the corresponding first-strike filter and existing missing-power/damage ranking.
- Shipyard now reuses `facility_policy::naval_factory`, preserving the two-refinery/two-harvester plan threshold and requiring native legality, ownership, producer, site, and availability facts. The adapter preserves configured shipyard types before naval type-array alternatives.
- Support now scans eligible yard makers in native vehicle order and each maker's building prerequisites in native prerequisite order. It chooses the first missing prerequisite that is natively buildable and has a producer, and returns no support request when a usable yard maker already exists.

The plan dispatcher now invokes these selectors directly. Rule arrays, current census, ownership, producer status, and native availability remain host-projected facts.

## Candidate tests

Added three source-level candidate tests for yard-maker prerequisite ordering/eligibility and the specialized plan dispatch branches. They were not executed.

## Validation status

- Active Rust source files: 61.
- Candidate `#[test]` functions: 240. This is a source count, not a passing-test count.
- Preserved Legacy files: 472.
- `tools/verify_extraction.py`: passed for all 472 recorded Legacy hashes/lengths and active-source dependency/import/command boundaries.
- Continuation 72 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compile, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

The ordered plan remains a pure policy module, not a native Controller call. The adapter must project current census and ordered candidate facts, pass selected requests to native production, and retain/reconcile held-step state from accepted receipts. Other Legacy strategy families are still being migrated.

## Next batch

Continue widening functional coverage across the remaining Legacy build and assist policy, then revisit native orchestration and end-to-end behavior after migration coverage is substantially complete.
