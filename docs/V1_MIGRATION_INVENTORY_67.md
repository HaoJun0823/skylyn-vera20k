# AutoPlay v4 migration inventory — Continuation 67

This inventory records policy coverage added in this batch. It does not mark native Legacy orchestration as ported.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::declared_tech_allowed`, `automatic_tech_allowed`, `explicit_tech_exclusion` | Declared/automatic tech-limit semantics and explicit exclusion evidence | `src/ra2/l0/technology.rs` | Migrated |
| `assist/build.rs::role_tech_excluded` | Pending-work, owned-provider tech cap, and all-provider native rejection proof | `src/ra2/l0/technology.rs` | Policy migrated; host facts required |
| `assist/build.rs::refinery_tech_excluded`, `worker_tech_excluded`, `alternate_income` | First-bay and alternate-income exclusion policy | `src/ra2/l0/technology.rs` | Policy migrated; live census/rules projection remains host work |
| `assist/build.rs::research_type` | Rule-derived optional research classification | `src/ra2/l0/technology.rs` | Migrated |
| `assist/build.rs::research_generator`, `research_power_price` | Deficit-covered generator selection and no-deficit zero price | `src/ra2/l0/technology.rs` | Policy migrated; deficit and candidate legality supplied by host |
| `assist/build.rs::research_admissible`, `optional_tech_admissible` | Native candidate gate, blackout/tech/dependent-unit checks, generator and funding horizon | `src/ra2/l0/technology.rs` | Policy migrated; actual native permission remains host-owned |
| `assist/build.rs::refresh_research_wait`, `note_research_wait` | Fixed appointment, timeout, retry, and release decision | `src/ra2/l0/technology.rs` | Policy migrated; bank/reserve effects remain host-owned |
| `assist/build.rs::report_tech_frontier` | Candidate classification counters | `src/ra2/l0/technology.rs` | Counters migrated; log cadence/output remain host-owned |
| `assist/build.rs::proactive_tech_step` | Lab/radar proactive selection and thresholds | `src/ra2/l0/technology.rs` | Selector migrated; final native execution remains host-owned |

## Explicitly not complete

- Calls from the native AutoPlay controller into the new module.
- Native RuleSet/Observation/Outbox projection and production receipt reconciliation.
- Adjacent economy recovery and construction-reserve orchestration.
- Remaining `assist/build.rs` helpers and other Legacy strategy files.
- Cross-module behavior comparison, compile repair, WASM execution, and game verification.
