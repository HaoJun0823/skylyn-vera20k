# AutoPlay v4 migration inventory — Continuation 68

This inventory records decision policies added this batch; native Legacy orchestration is still not marked ported.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::proactive_vision_step` | Unique satellite, research-bank, surplus, power, and site retry admission | `src/ra2/l0/strategic_buildings.rs` | Policy migrated; native facts supplied by host |
| `assist/build.rs::strategic_funds` | Quality/miner reserve and one-income-period strategic funding | `src/ra2/l0/strategic_buildings.rs` | Migrated |
| `assist/build.rs::funded_milestone` | Operational/military gate, purifier-first investment, strike ranking, generator splice decision | `src/ra2/l0/strategic_buildings.rs` | Selection migrated; outbox and bank effects remain host-owned |
| `assist/build.rs::proactive_strike_step` | Held-target, damaging facility, missing-power, cost and ID order | `src/ra2/l0/strategic_buildings.rs` | Selector migrated; native request remains host-owned |
| `assist/build.rs::recovery_price_unfundable` | Conservative no-current-funding proof with live and pending recovery sources | `src/ra2/l0/economy.rs` | Policy migrated; source facts projected by host |
| `assist/build.rs::refinery_recovery_hold` | Full, partial, or released first-bay reserve by native queue and exhausted site evidence | `src/ra2/l0/economy.rs` | Decision migrated; reserve mutation remains host-owned |

## Explicitly not complete

- Native controller calls into the new policies.
- Live rule/census/outbox projection and production receipt reconciliation.
- Remaining building-production order, second-base, and expansion helpers.
- Remaining Legacy strategy files, compile repair, WASM execution, and game verification.
