# AutoPlay v4 migration inventory — Continuation 79

| Legacy source | Scope migrated this round | Active destination | Status |
|---|---|---|---|
| `assist/advance.rs` | Anchor, assembly, retries, rotation, cohort feedback, blackout and progress | `src/ra2/l0/advance_policy.rs`, `src/ra2/l0/safety_policy.rs` | Partial; persistent siege operation and Controller execution remain unmigrated |
| `assist/advance/assault.rs` | Local cohort prefixes/leader, exact-cohort direct-fire forecast, controller budget | `src/ra2/l0/assault_policy.rs`, `src/ra2/controller.rs` | Partial; explicit read-only current Controller query, not an assignment |
| `assist/advance/fire_support.rs` | Local screen and rear-post geometry | `src/ra2/l0/advance_policy.rs` | Partial; native standoff weapon choice and post/route projection absent |
| `assist/composition.rs` | Specialist ratios, feedback score, cross-region funding window | `src/ra2/composition.rs` | Partial; actual matchup purchases and native quote routing remain |
| `assist/safety.rs` | Route prefix, footprint/sensor survival, exposure, recovery/finish bounds | `src/ra2/l0/safety_policy.rs`, `src/ra2/l0/site_risk.rs` | Partial; no automatic recall/repair/controller or air sortie review |
| `assist/orders.rs` | Garrison reserve, local seat demand, pose and repair priorities, live claim predicates | `src/ra2/l0/orders_policy.rs` | Partial; no new native order writer |

19 of 66 Assist entries remain explicitly unreviewed. The machine-readable
inventory records active paths, not feature-complete or executed functionality.
All preserved source files remain unchanged.

## Architecture boundary

- L0 returns estimates, risk evidence and candidates; it does not own a unit.
- L1 owns whether to spend the force or yield new production; the funding
  state must not reserve money a second time or cancel a paid order.
- L2 is the only owner of actual resources. The Controller query checks
  availability without creating or changing a Task.
- L3 retains individual tactical choice; L4 and native authority still gate
  every command.
- Current legal facts and observations, never fog silence or old
  proposals, establish target identity, cohort availability, and progress.
