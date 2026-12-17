# AutoPlay v4 migration inventory — Continuation 71

This batch records ordered-plan policy coverage. Native projection and execution remain separate from the migrated decisions.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/plan.rs::STEPS` | Exact ordered 23-step plan with repeated capacity steps | `src/ra2/l0/plan_policy.rs` | Table migrated |
| `assist/plan.rs::answer_where_available` | Held-step precedence, admission, economy/size checks, gate bypass, first eligible choice | `src/ra2/l0/plan_policy.rs` | Pure arbitration migrated; host projects the inputs |
| `assist/plan.rs::want`, `open`, `tech_force_ready`, `owned` | Dynamic defense/economy targets, cash/income gates, support and strategic quotas | `src/ra2/l0/plan_policy.rs` | Policy migrated; census and ownership counts remain host-owned |
| `assist/plan.rs::pick_available` core branch | Native core preference and prerequisite-group fallback; optional preferred Tech provider | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/build_candidates.rs` | Policy migrated using host-projected candidates |
| `assist/plan.rs::pick_available` class fallback | Naval threshold, Aircraft native order, cheapest legal role fallback | `src/ra2/l0/plan_policy.rs` | Policy migrated; Defense/Support/strategic preferred candidates remain adapter inputs |

## Explicitly not complete

- Native Controller calls, RuleSet/Observation projection, selected-build submission, and held-step receipt/state management.
- Specialized candidate enumeration and ranking for Defense, Support, and strategic buildings.
- Other remaining `assist/build.rs` helpers and other Legacy strategy files.
- Compile repair, test execution, WASM loading, and gameplay verification.
