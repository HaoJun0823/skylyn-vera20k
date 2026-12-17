# SkyLyn v1.0 — Continuation 70

## Batch objective

Migrate native-aware building candidate filtering from Legacy `sim/strategy/assist/build.rs`, including ordered core structures, producer/ownership masks, foreign-yard technology, and the final funding gate for foreign prerequisites. Reuse the existing country-special token policy instead of duplicating it.

## Changes

Added `src/ra2/l0/build_candidates.rs` and exported it from `l0/mod.rs`.

### Core building candidates

Migrated:

- `core_role` classification for Power, Proc, Barracks, Factory, Radar, and Tech groups.
- `available_core` precedence: configured AI type list first, then the resolved prerequisite group's BuildingTypes alternatives, preserving host-provided native array order.
- `owned_core` counting with canonical type-ID deduplication.
- `available_structure` gating for native CanBuild, producer, current production, queue cooldown, blackout, site retry, research retry, and a settling positive-power grid.
- `first_buildable`'s Maybe/Yes and ownership behavior, plus `prefer_native_candidate`'s preferred-first fallback semantics.

### House ownership and captured technology

Added pure bit-mask policies for house ownership, Construction Yard/factory tech masks, foreign yards, foreign yard prerequisites, and foreign units. A captured producer grants a foreign roster only through its direct Construction Yard prerequisite mask; empty or unknown owner masks remain permissive where Legacy did.

### Foreign-yard technology progression

Added the foreign tech candidate selector. It preserves per-yard order, then Power/Barracks/Refinery/Weapons/Radar/Tech priority, then each configured type list. It skips owned/ready, unavailable, unproducible, in-production, and not currently fundable candidates. A native yard without its basic refinery/harvester economy suppresses this branch.

Candidate enumeration and rule parsing remain host work. The existing `facility_policy::country_special_tokens` implementation is reused; no duplicate was added.

## Candidate tests

No tests were added or executed in this batch. The existing candidate test-function count remains a source count, not a passing-test count.

## Validation status

- Active Rust source files: 60.
- Candidate `#[test]` functions: 229.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, Cargo boundary, and active import/command static checks: passed.
- Continuation 70 ZIP integrity and all 472 archived Legacy hashes: passed after packaging.
- Rust compile, test execution, formatting, WASM loading, and gameplay: not verified.

## Remaining integration boundary

The new policies are not yet called from the native AutoPlay controller. The host must project actual RuleSet arrays, type IDs, producer masks, native CanBuild facts, ownership, queue state, and measured income in the same order, then reconcile accepted production receipts. This batch does not port `plan::answer_where_available`'s full build-plan table.

## Next batch

Continue the remaining build-plan answer gates and candidate ranking, then widen coverage into the other Legacy strategy files. Defer optimization until the migration inventory shows feature coverage.
