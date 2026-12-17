# SkyLyn v1.0 — Continuation 65

## Migration strategy change

The migration is now being executed in larger functional batches. The priority is feature coverage and Legacy behavior parity; nonessential refactoring is deferred until the migration inventory is complete. The frozen v1.0 architecture and original Legacy source remain unchanged.

## Batch A — strategic/superweapon building policy

Added `src/ra2/l0/strategic_buildings.rs` and exported it from `l0/mod.rs`.

Migrated pure policy from Legacy `assist/build.rs`:
- strategic power classification (`strategic_kind`);
- offensive strike grant detection, including the nuke-silo rule flag;
- damaging-base subset classification;
- support-power grant detection;
- missing strategic power set difference;
- strategic facility candidate admission;
- first-strike-only vs additional facility selection;
- damage-first, missing-power-count, stable-type-ID ranking;
- replacement production capacity (`can_replace_units`);
- independent two-strip committed-budget admission.

The adapter supplies the interpreted SuperWeapon kinds, current ownership/provider sets, native buildability, production/producer facts, and candidate cost.

## Batch B — production and special facility policy

Added `src/ra2/l0/facility_policy.rs` and exported it from `l0/mod.rs`.

Migrated:
- missing AircraftType factory selection (the Legacy helper does not invent missing factories for other domains);
- naval UnitType factory selection with house ownership, native buildability, producer, caller admission and coastal site evidence;
- special structure counts for OrePurifier, FactoryPlant, Cloning, PowersUnit, SpySat and strategic facilities, including ready-but-not-deployed buildings;
- base defended predicate;
- country-exclusive token predicate.

Candidate ordering is preserved for configured shipyard preferences. The host still resolves actual RuleSet flags, native type-array order, ownership, production state, factory type and coastal placement.

## Tests

Added 14 candidate tests across the two new modules, covering strategic power classification, strike/support distinction, facility ranking and admission, missing-power set semantics, replacement capacity, dual-strip budget, factory selection, naval site validation, census counts, base defense and country exclusivity.

## Validation

- Continuation 64 archive ZIP-tested before editing.
- `python3 tools/verify_extraction.py` rerun to check all 472 preserved Legacy file hashes/lengths and static Cargo/import/command boundaries.
- Rust compilation, unit-test execution, rustfmt and WASM loading remain unverified in this environment.
- No Legacy source, research root, frozen architecture, or license terms modified.

## Remaining integration boundary

The two new modules are pure L0 policies and are not yet wired into every native caller. Native observation and RuleSet projection, controller orchestration and Outbox receipts remain to be migrated/audited. The next batches should continue through the remaining large helper families in `assist/build.rs` and then other Legacy strategy modules, rather than optimize these modules prematurely.

## Package inventory

- Active Rust source files: 55.
- Candidate `#[test]` functions across active Rust source and `tests/`: 211.
- Preserved Legacy files: 472.
- Static verifier exit code: 0.

`python3 tools/verify_extraction.py` confirms all 472 Legacy files match their recorded SHA-256/length values and static Cargo/import/command-boundary checks pass. This does not compile Rust or execute tests. No compile, test, WASM or gameplay success is claimed.
