# SkyLyn v1.0 — Continuation 67

## Batch objective

Migrate the technology-tree, optional research, tech-exclusion, and research-wait policies from Legacy `sim/strategy/assist/build.rs` into the active pure RA2 policy layer. Keep native RuleSet, observation, queue, producer, power, and command facts in the host adapter. Preserve the Legacy source snapshot.

## Changes

Added `src/ra2/l0/technology.rs` and exported `technology` from `src/ra2/l0/mod.rs`.

### Technology limits and exclusion evidence

Migrated the distinction between declared and automatic technology checks, including unknown/negative house ceilings and the explicit `-1` type exclusion sentinel. Added a fail-closed role-exclusion policy that requires known provider types, no pending production evidence, an owned provider family explicitly capped by house tech, and native `CanBuild::No` for every possible provider.

Added the refinery first-bay exemption, worker-source exclusion, and alternate-income recognition policies. The host must project category arrays, ownership, pending products, recurring cash assets, native admission, and measured income.

### Research classification, power, and admission

Migrated the rule-derived research-building classification, generator selection by native rule-list order, zero-cost no-deficit case, one-income-period funding window, blackout rejection, dependent-unit tech checks, and site-retry deadline.

The policy accepts already-resolved power deficit and generator availability. The adapter remains responsible for `RuleSet`, producer, ownership, native `CanBuild`, and actual wallet facts.

### Research wait and proactive selection

Added 900-tick appointment and retry constants, fixed-deadline target tracking, active-bank release intent, expired research retry tracking, and tech-frontier classification counts. The host still performs bank interruption, reserve cleanup, logging, and cadence.

Added the proactive lab/radar selector with Legacy's six-fighter and four-healthy-ground-hull gates, economy and emergency gates, cheapest listed-candidate ordering, core fallback order, lab-before-radar priority, ownership checks, and final director permission.

## Candidate tests

No tests were added or executed in this batch. The existing candidate test-function count remains a source count, not a passing-test count.

## Validation status

- Active Rust source files: 58.
- Candidate `#[test]` functions: 229.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, Cargo boundary, and active import/command static checks: passed.
- Continuation 67 ZIP integrity and archived Legacy hashes: passed.
- Rust compile, test execution, formatting, WASM loading, and gameplay: not verified.

## Remaining integration boundary

This batch supplies pure decisions; it does not connect them to the native AutoPlay controller. The host must project complete facts and apply returned wait-release effects against the research bank, yard reserve, and plan hold. Native production receipts and actual game behavior remain unverified.

## Next batch

Continue migration beyond the technology family, covering the remaining `assist/build.rs` production helpers and the next uncovered Legacy strategy modules. Keep integration and optimization for the post-migration review.
