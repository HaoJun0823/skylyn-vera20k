# AutoPlay v4 migration inventory — Continuation 74

This batch records the construction-request lifecycle extracted from `build_next`. Native discovery and commands remain outside the pure policy.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::build_next` queue and native gates | Independent Building/Defense strips, both-busy preservation, native buildability, producer, blackout, production, cooldown, and same-frame request | `src/ra2/l0/construction_policy.rs` | Pure execution admission migrated |
| `assist/build.rs::build_next` yard reserve | Critical recovery, focused refinery, optional research, strategic, and prerequisite-generator reserve branches | `src/ra2/l0/construction_policy.rs` | Policy and bounded bank state migrated |
| `assist/build.rs::build_next` final budget | Essential/quality reserve distinction and harvester reserve protection | `src/ra2/l0/construction_policy.rs` | Pure funding decision migrated |
| `assist/build.rs::build_next` plan/research appointments | Fixed plan hold, research wait signals, one-minute investment appointment and retry | `src/ra2/l0/construction_policy.rs` | State transitions migrated; host applies effects |
| `assist/build.rs::build_next` site preflight result | Legal-site cleanup, scan-page continuation, retry delay, and failure cleanup | `src/ra2/l0/construction_policy.rs` | Result lifecycle migrated; native placement search remains host-owned |

## Explicitly not complete

- Native Controller calls, RuleSet/Observation projection, placement search, queue command, and receipt settlement.
- Remaining Legacy strategy families and orchestration.
- Compilation, test execution, WASM loading, and gameplay verification.
