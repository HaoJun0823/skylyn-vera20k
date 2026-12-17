# AutoPlay v4 migration inventory — Continuation 73

This batch adds the pure planning and admission gates for the independent Defense production strip.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::queue_defense_in_parallel` threat and baseline gates | Approaching-air thresholds, psychic ground urgency, solvent/prosperous goals, emergency and power gates | `src/ra2/l0/defense.rs` | Decision policy migrated; observations projected by host |
| `assist/build.rs::queue_defense_in_parallel` optional scans | Quiet-only remote asset scan and 30-tick fortification cadence | `src/ra2/l0/defense.rs` | Cadence decision migrated; scheduler state remains host-owned |
| `assist/build.rs::queue_defense_in_parallel` final request gate | Independent queue, native legality, cooldown, production, power reserve, site, shared wallet, and reserve waivers | `src/ra2/l0/defense.rs` | Pure admission migrated; native submission remains host-owned |

## Explicitly not complete

- Native producer/Controller wiring and real Observation projection.
- Remaining `assist/build.rs` helpers and other Legacy strategy files.
- Compile repair, test execution, WASM loading, and gameplay verification.
