# AutoPlay v4 migration inventory — Continuation 84

| Legacy source | Migrated in this increment | Active path | Still incomplete |
|---|---|---|---|
| `assist/census.rs` | Complete current own/visible/line roster interface, five pools, physical stock/limbo/handoff, native eligibility and current L2 exclusions, role ability and damage-scaled points, stable yard/repair anchor, actual economic live counts | `src/ra2/census.rs`, `src/ra2/controller.rs`, `src/ra2/economy.rs`, `src/ra2/l0/roles.rs` | Host census construction, stale last-seen threat/audit, all specialist traits and native role projection |
| `assist/expand.rs` | Derive second-base value from actual census, current safe remote ore and explicit prospective native producer/plot, maker/support L1 purchase or finite same-tick saving advice using existing bank | `src/ra2/expansion_funding.rs`, `src/ra2/controller.rs`, `src/ra2/expansion.rs`, `src/ra2/l0/expansion_policy.rs` | Full autonomous journey, native map/placement projection and direct MCV deployment integration, multi-stage economic orchestration |
| `assist/regional_production.rs` | Actual current front shortage, idle same-line producer selection, conservative 450-tick alternate cooldown, exact ProductionBook delivery identity, verified native handoff into same ordinary front | `src/ra2/regional.rs`, `src/ra2/controller.rs`, `src/ra2/l0/ordinary_policy.rs`, `src/ra2/production.rs` | Engine primary toggle protocol (no native action added), full specialist/naval/air/engineer selection, automatic output and native host projection |

Three previously preserved/unreviewed records become
`partial_algorithm_connected`. 60/66 reviewed or partially connected;
six remain preserved/unreviewed. This is source inventory coverage,
not a completed or executed feature percentage. All 472 archived legacy
paths remain byte-identical to original AutoPlay v4.
