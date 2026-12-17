# AutoPlay v4 migration inventory — Continuation 75

This batch records four Legacy Assist policy families as partially connected active algorithms. It does not claim native integration or executed proof.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/readiness.rs` | Ordered unavailable/exclusive/detached/borrowed projection and compact readiness counts | `src/ra2/l0/readiness_policy.rs` | Core projection migrated; live owner reconciliation and diagnostics remain host-owned |
| `assist/mobilization.rs` | Disabled-by-default opening-wave state, line-quality filter, infrastructure admission, and vehicle selection | `src/ra2/l0/mobilization_policy.rs` | Pure state and selection policy migrated; native rule/census/purchase adapters remain |
| `assist/combinations.rs` | Gunner incremental value, open-topped passenger weapon value, and visible-front scoring | `src/ra2/l0/combination_policy.rs` | Scoring migrated; native slot and weapon-match resolution remain |
| `assist/convergence.rs` | Local threat and income ranking, continuous stall evidence, bounded front deferral | `src/ra2/l0/convergence_policy.rs` | Evidence state migrated; visibility/health reads and target selection remain host-owned |

## Preserved semantic boundaries

- Readiness does not infer ownership from an ID; every specialist, service, reconnaissance, and warp fact must come from the host.
- Mobilization does not invent a buildable type, producer, price, or available unit.
- Combination scoring accepts native-resolved direct weapon matches and does not treat special effects as generic DPS.
- Convergence consumes only current visible-building health evidence and cannot manufacture a target, kill, or attack authorization.

## Explicitly not complete

- Native Controller calls, RuleSet/Observation projection, command submission, and receipt reconciliation.
- Remaining Legacy strategy families and top-level orchestration.
- Compilation, test execution, formatting, WASM loading, and gameplay verification.
