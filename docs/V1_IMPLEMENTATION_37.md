# Continuation 37

Adds a read-only naval fire-candidate interpreter. `visible_fire_targets()` requires same-tick maritime and combat frames, a currently authorized own actor with positive afloat evidence and native movement, a hostile lifetime identity present in the current maritime visibility set, exact agreement between maritime cell coordinates and combat coordinates, and positive per-actor weapon compatibility and in-range facts.

The helper returns only current `(ActorId, Cell)` candidates. It does not issue attacks, reserve tasks, infer targets from `MaritimeMemory`, or promote remembered contacts into fire authorization. `Controller::maritime_fire_targets()` exposes this interpretation to the decision layer while leaving attack planning explicit.

Tests cover a valid current target, stale combat observations, combat contacts without current maritime visibility, coordinate disagreement, and unknown afloat state. This is candidate interpretation, not a completed autonomous naval combat loop. Rust compilation/test execution and native host/WASM integration remain unverified. No research-root, architecture, or license changes.

Static inventory at packaging: 46 active Rust source files and 95 `#[test]` functions across the test tree. These counts are source inventory only, not successful test execution. The available environment denied execution of both `rustc` and `cargo` with permission errors, so compilation and tests were not run.

## Remaining work assessment

This continuation closes only a narrow naval target-eligibility slice. The repository's migration plan still lists these major unfinished acceptance gates:

1. Compile the active Rust crate, run tests and formatting, and resolve all interface/type failures.
2. Build and load the pinned WASM guest; verify imports, authorization, render duplication, cancellation, denial, loss of authority, and native movement in a controlled game.
3. Implement and validate lawful observation/rule adapters, typed facts, full role/capability interpretation, and broader legacy L0 migration.
4. Complete economic/production loops and connect combat, mining, transport, capture, recovery, deployment, and ability tasks to real host observations and commands.
5. Complete navigation, threat, reconnaissance, safety, dodge, and naval task lifecycles; the current naval helper is candidate interpretation only, not an autonomous combat loop.
6. Validate MCV/asset recovery, cross-task root commitments, entity identity across transformations, and multi-actor transport/landing handoffs.
7. Validate deterministic/fair Bot projection and restore complete autonomous AssistBrain behavior; perform real replay/gameplay regression and performance checks.

No defensible overall completion percentage can be derived from file counts: `legacy/` contains preserved migration material, not completed active functionality. The current delivery remains an incomplete migration snapshot, not a playable or host-validated AutoPlay replacement.
