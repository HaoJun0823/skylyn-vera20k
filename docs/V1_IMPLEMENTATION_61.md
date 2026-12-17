# SkyLyn v1.0 — Continuation 61

## Objective

Migrate a larger connected slice of Legacy `assist/build.rs` special-structure discovery and economic production prerequisites, using rule flags rather than hard-coded RA2 type names.

## Source behavior audited

Source: `legacy/vera20k/src/sim/strategy/assist/build.rs`.

### Special structures

- `unit_repair_building`: first matching building in the eligible `class_types` order.
- `ore_purifier_building`, `industrial_plant_building`, `cloning_vats_building`: among eligible owned building types, choose minimum `(cost, type ID)`.
- `robot_control_building`: among eligible owned building types, require `PowersUnit` to resolve to a `powered_unit` that this house owns; choose minimum `(cost, type ID)`.
- `spy_satellite_building`: scan all building types (not only `class_types`), require `SpySat`, exact `CanBuild::Yes`, and an available producer; choose minimum `(cost, type ID)`.
- Structure counts include both standing owned entities and ready-but-not-yet-deployed structures.
- `harvester`: consider eligible owned vehicle gatherer types in native array order; retain the first preference if it is legal, otherwise choose the first later candidate that is exactly buildable and has a producer, falling back to the first preference if none is currently legal.

## Changes

Added `src/ra2/l0/special_buildings.rs` and exported it from `l0/mod.rs`.

Public projections and pure functions:
- `StructureRules`, `StructureCandidate`, `Buildability`;
- `unit_repair_building`;
- `ore_purifier_building`;
- `industrial_plant_building`;
- `cloning_vats_building`;
- `robot_control_building`;
- `spy_satellite_building`;
- `StructureCounts`, `count_structures`;
- `HarvesterCandidate`, `harvester`.

The adapter supplies RuleSet flags, native CanBuild status, ownership, cost, producer availability, powered-unit relationship, and stable type-array order. The kernel does not guess names or issue build orders.

## Tests

Added eleven candidate tests covering:
- rule-flag selection and deterministic cost/type tie-breaks;
- first eligible repair structure order;
- powered-unit ownership gate;
- SpySat exact buildability/producer gate and its distinct all-building-type enumeration;
- standing plus ready counts;
- exclusion of non-building and foreign/non-gatherer candidates;
- harvester preferred/fallback behavior.

## Remaining integration boundary

This is a pure policy migration, not the native RuleSet adapter. The host still must resolve the flags (`UnitRepair`, `OrePurifier`, `FactoryPlant`, `Cloning`, `PowersUnit`, `SpySat`, `PoweredUnit`, `ResourceGatherer`), `CanBuild`, producer presence, costs, ownership, and the disjoint standing/ready observations. It does not yet connect these selectors to proactive build steps, strategic fund gates, construction queue receipts, or MCV expansion decisions.

## Validation

- Continuation 60 archive ZIP-tested before editing.
- 472-file Legacy SHA-256/length and static Cargo/import/command-boundary verifier rerun.
- Cargo compile/test/format and WASM loading remain unverified because this environment denies launching Cargo.
- No Legacy source, research root, frozen architecture, or license terms modified.

## Packaging inventory

- Active Rust source files: 52.
- Candidate `#[test]` functions across active Rust source and `tests/`: 179.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
