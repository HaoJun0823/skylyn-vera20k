# SkyLyn v1.0 — Continuation 69

## Batch objective

Migrate the high-level building-list priority chain and the second-base maker investment from Legacy `sim/strategy/assist/build.rs`, using the existing RA2 expansion query layer for observed ore and deployment sites. Preserve the order of recovery, defense, technology, and ordinary build-plan choices.

## Changes

### Building priority arbitration

Extended `src/ra2/l0/build_policy.rs` with `choose_build_order` and its host-fact types. The migrated order is:

1. Restore power during a shortfall.
2. Restore the first refinery.
3. Restore the weapons factory when there are no harvesters but a refinery remains.
4. Add strategic power margin.
5. Choose a nearby emergency defense, with a generator splice if it would break power reserve.
6. Prefer eligible foreign technology, then the normal build-list answer.
7. If no plan answer exists and the house owns no power, fall back to a generator.
8. Apply blackout, defense-grid, and ordinary consumer power splices to the selected answer.

The host still discovers candidate types in native rule-list order, evaluates the ordinary build plan, and submits production. The selector only arbitrates supplied candidates and retains the selected plan step.

### Second-base viability and purchase

Added `src/ra2/l0/expansion_policy.rs` and exported it from `l0/mod.rs`.

Migrated the expansion price floor, initialized-game viability gates (operating economy, home-defense points, safe distant ore, director/income/credit viability), unknown-map behavior, reachable-site admission, and maker purchase threshold. Added second-base action choice for a missing maker prerequisite, immediate maker purchase, or a saving appointment.

`ExpansionBank` preserves Legacy's two-minute fixed appointment, two-income-period saving limit, 450-frame retry gap, and nonrenewing same-target deadline. Native queue acceptance settles purchase state; the host handles unit submission, research-bank interruption, yard reserve updates, and deployment.

## Candidate tests

No tests were added or executed in this batch. The existing candidate test-function count remains a source count, not a passing-test count.

## Validation status

- Active Rust source files: 59.
- Candidate `#[test]` functions: 229.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, Cargo boundary, and active import/command static checks: passed.
- Continuation 69 ZIP integrity and all 472 archived Legacy hashes: passed after packaging.
- Rust compile, test execution, formatting, WASM loading, and gameplay: not verified.

## Remaining integration boundary

The new priority and expansion selectors are not connected to the native AutoPlay controller. The host must project the Legacy candidate queries and state facts, then reconcile queue receipts before changing bank/reserve state. `plan::answer_where_available`'s inner build-list algorithm and other production helpers remain in the broader migration.

## Next batch

Continue with the remaining building-plan candidate rules, including foreign technology and native producer/ownership filters, then cover other uncovered Legacy strategy modules. Defer behavior optimization until migration coverage is complete.
