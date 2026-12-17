# AutoPlay v4 migration inventory — Continuation 76

## Newly migrated policy kernels

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/army.rs` | Main-fist membership, deterministic anchor, and wider ground-guard roster | `src/ra2/l0/army_policy.rs` | Pure projection migrated; live census remains host-owned |
| `assist/pilots.rs` | Capability precedence, target preference, and actor-local native attack stall/retry state | `src/ra2/l0/pilot_policy.rs` | Policy/state migrated; native capability and execution observations remain |
| `assist/recycle.rs` | Prize retention, grinder pair admission/ranking, and bounded neutral-control choice | `src/ra2/l0/recycle_policy.rs` | Pure selection migrated; cursor, route, ownership, and commands remain host-owned |
| `assist/fallback.rs` | Vetoed-Attack replacement gates, bounded review, and exact L2 receipt ledger | `src/ra2/l0/fallback_policy.rs` | Admission/state migrated; safety projection and Outbox integration remain |
| `assist/task_receipt.rs` | Activity precedence, roster/squad/front aggregation, and job kind/phase counts | `src/ra2/l0/task_receipt_policy.rs` | Aggregation migrated; native reads and log output remain host-owned |
| `assist/capability_receipt.rs` | Static potential status and exact sampled/available/main/squad mask aggregation | `src/ra2/l0/capability_receipt_policy.rs` | Coverage aggregation migrated; rule profiles, production lines, and logging remain |

## Reconciled prior active modules

| Legacy source | Existing active destination | Recorded status |
|---|---|---|
| `assist/fortifications.rs` | `src/ra2/l0/fortification.rs` | Partial algorithm connection |
| `assist/frontier.rs` | `src/ra2/l0/frontier.rs` | Partial algorithm connection |
| `assist/naval.rs` | `src/ra2/l0/naval.rs` | Partial algorithm connection |
| `assist/siege_counter.rs` | `src/ra2/l0/siege_counter.rs` | Partial algorithm connection |
| `assist/site_risk.rs` | `src/ra2/l0/site_risk.rs` | Partial algorithm connection |
| `assist/walls.rs` | `src/ra2/l0/walls.rs` | Partial algorithm connection |

## Explicitly not complete

- Native Controller scheduling, RuleSet/Observation adapters, safety queries, Outbox writes, L2 admission, and receipt serialization.
- Remaining unreviewed Legacy Assist strategy families and top-level orchestration.
- Compilation, test execution, formatting, WASM loading, and gameplay verification.
