# AutoPlay v4 migration inventory — Continuation 77

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/doctrine.rs` | Theater profiles, unit duties, specialist production ceilings, blast/radiation safety, semantic target admission, and ordinary-weapon preference | `src/ra2/l0/doctrine_policy.rs` | Policy migrated; native rule/actor/target projection remains host-owned |
| `assist/terrain.rs` | Held/safe/contested/enemy reading, shared front, midpoint rule, and deterministic expansion rings | `src/ra2/l0/terrain_policy.rs` | Pure spatial policy migrated; visible contacts and map extent remain host inputs |
| `assist/strategic_board.rs` | Region policy, sole-core pressure watch, continuous stall evidence, shore fallback ranking, and revalidation | `src/ra2/l0/strategic_board_policy.rs` | Board policy/state migrated; field construction and native route witnesses remain |
| `assist/recon.rs` | Site memory, sector coverage, objective ranking, mission leases, progress/failure state, bounded borrowing and dispatch | `src/ra2/l0/recon_policy.rs` | Recon policy/state migrated; native observations, Tracker/Outbox, and commands remain |

## Preserved boundaries

- A remembered entity yields a coordinate observation objective only; it cannot become a hidden attack target.
- Unknown terrain, route, weapon, ownership, or safety facts are not promoted into positive permission.
- Strategic region and shore labels do not bypass tactical safety or native admission.
- Recon failure records a bounded cell cooldown and optional stale-walk cleanup; it does not manufacture destruction or loss of a target.

## Explicitly not complete

- Native Controller scheduling and RuleSet/Observation adapters.
- Spatial-field construction, pathing, safety-envelope, Tracker/Outbox, command, and receipt wiring.
- Remaining Legacy strategy families and top-level orchestration.
- Compilation, test execution, formatting, WASM loading, and gameplay verification.
