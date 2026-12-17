# AutoPlay v4 migration inventory — Continuation 78

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/strategy.rs` | Persistent objective, economy/base/force recovery, expansion opportunity, building admission, and distant known ore | `src/ra2/l0/strategy_policy.rs` | Strategy policy/state migrated; census, economy, threat, and ore projection remain host-owned |
| `assist/campaign.rs` | Commitment phases, route choice, opponent sightings, coherent fist, emergency reset, and bounded artillery preparation | `src/ra2/l0/campaign_policy.rs` | Campaign policy/state migrated; native contact, safety, target, and production facts remain host-owned |
| `assist/intelligence.rs` | Diagnostic cadence, pair assessment, adaptive coarse field, source/reach bounds, tile confidence, and graph-witness sanitation | `src/ra2/l0/intelligence_policy.rs` | Shadow/field policy migrated; knowledge compilation, Observation conversion, and route probes remain host-owned |
| `assist/perf.rs` | Optional phase clock, latency histogram, p95 bound, saturating counters, and 600-sample publication/reset | `src/ra2/l0/perf_policy.rs` | Pure accounting migrated; host clocks, native counters, and reporting remain adapter-owned |

## Preserved boundaries

- A strategic objective admits policy work; it does not submit a native build,
  move, or attack command.
- Remembered opponent sightings and coarse-field counts never prove that a fog
  cell is empty, safe, connected, or targetable.
- Artillery preparation requires current host-projected safe pressure and
  positive legal contact; remembered damage alone is insufficient.
- Performance and intelligence diagnostics are observational only and never
  consume command budget or alter decision cadence.

## Explicitly not complete

- Native Controller scheduling and RuleSet/Observation adapters.
- Knowledge hint loading/compilation and actual spatial graph probing.
- Native target, safety-envelope, producer, command, and receipt wiring.
- Remaining Legacy strategy families and final top-level orchestration audit.
- Compilation, test execution, formatting, WASM loading, and gameplay
  verification.
