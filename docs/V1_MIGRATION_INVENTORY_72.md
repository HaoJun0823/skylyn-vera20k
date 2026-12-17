# AutoPlay v4 migration inventory — Continuation 72

This batch connects specialized candidate selectors to the ordered build-plan policy. Native type/rule projection and execution remain adapter work.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/plan.rs::pick_available` defense branch | Anti-air, country-exclusive, and general defense ranking | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/defense.rs` | Connected to plan candidate dispatch |
| `assist/plan.rs::pick_available` strategic branches | First-strike and additional missing-power candidate choice | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/strategic_buildings.rs` | Connected to plan candidate dispatch |
| `assist/plan.rs::pick_available` Shipyard branch | Two-bay gate plus ordered native coastal factory selection | `src/ra2/l0/plan_policy.rs`, `src/ra2/l0/facility_policy.rs` | Connected; host supplies ordered facts |
| `assist/expand.rs::yard_maker_support` | Usable-maker suppression, maker/prerequisite order, missing prerequisite and native producer gate | `src/ra2/l0/expansion_policy.rs`, `src/ra2/l0/plan_policy.rs` | Selector migrated and connected; maker/rule projection remains host-owned |

## Explicitly not complete

- Native Controller calls, live RuleSet/Observation projection, request submission, and held-step receipt/state management.
- Remaining `assist/build.rs` helpers and other Legacy strategy files.
- Compile repair, test execution, WASM loading, and gameplay verification.
