# AutoPlay v4 migration inventory — Continuation 69

This inventory records policy coverage added in this batch. Native Legacy orchestration remains outside the active pure-policy layer.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::next_building_for` priority prelude | Power shortfall, first refinery, factory recovery, power margin, emergency defense | `src/ra2/l0/build_policy.rs` | Candidate arbitration migrated; native candidate search remains host-owned |
| `assist/build.rs::next_building_for` fallback and power splices | Foreign tech before build plan, missing-power fallback, blackout and consumer/defense grid handling | `src/ra2/l0/build_policy.rs` | Arbitration migrated; candidate sources and host execution remain external |
| `assist/expand.rs::expansion_price` | Maker plus first-structure cushion and minimum price | `src/ra2/l0/expansion_policy.rs` | Migrated |
| `assist/expand.rs::expansion_is_worth_saving_for` | Emergency, standing yard, maker, income, ore, home defense, and economy viability | `src/ra2/l0/expansion_policy.rs` | Policy migrated; observation projections remain host-owned |
| `assist/expand.rs::wants_a_maker` | Unknown-map behavior, reachable expansion site, and wallet threshold | `src/ra2/l0/expansion_policy.rs` | Migrated |
| `assist/build.rs::invest_second_base` | Gate, maker-support fallback, fixed maker+800 purchase target, queue wait, and two-minute bank/retry state | `src/ra2/l0/expansion_policy.rs` | Policy migrated; native queue and bank side effects require host receipt |

## Explicitly not complete

- Calls from native `build_next` into the new selector and expansion policy.
- Native candidate enumeration for `available_core`, foreign technology, and `plan::answer_where_available`.
- Production queue submission, MCV purchase receipts, bank settlement, and yard-reserve mutation.
- Remaining building helpers and other Legacy strategy modules.
- Compile repair, WASM execution, and gameplay verification.
