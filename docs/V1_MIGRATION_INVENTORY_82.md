# AutoPlay v4 migration inventory — Continuation 82

| Legacy source | Migrated in this batch | Active path | Explicitly incomplete |
|---|---|---|---|
| `assist/micro.rs` | Native-ready current-contact ranking, self-defence/liberation/economic/focus precedence, pilot/personnel target preference, preservation of already-held attack, exact local Guard/Escort/Screen scope, explicit bounded combat march | `src/ra2/micro.rs`, `src/ra2/actor.rs`, `src/ra2/screen.rs`, `src/ra2/l4.rs`, `src/ra2/controller.rs`, `src/ra2/world.rs` | Full role-specific collection/controller evasion, autonomous raiders/scouts, crush/deploy/parasite etc. mechanics, one-cell chase, fleet round-robin quota, host |
| `assist/tactics.rs` (and shared `sim/behavior/engagement.rs`) | Current ready-contact continuity, modeled direct-shot ranking, AP015 decisive improvement thresholds, same native Attack mission suppression, rule-fact interrupt gate for existing dodge/reload kite | `src/ra2/micro.rs`, `src/ra2/l4.rs`, `src/ra2/l0/tactical.rs`, `src/ra2/l0/intelligence_policy.rs` | Complete native weapon selection and direct trade projection, controller/psychic standoff and emergency extraction, full special-effect firing/finish-window policies |
| `assist/pilots.rs` (previously partial) | Reuse existing capability preference and doctrine role penalty in current local ranking | `src/ra2/l0/pilot_policy.rs`, `src/ra2/micro.rs` | Native RuleSet/Observation projection and all specialist behavior drivers |

The machine-readable inventory contains 66 records; nine remain explicitly
unreviewed. Two records move from preserved/unreviewed to partial algorithm
connection (57/66 reviewed or partially connected). This is source inventory
coverage, not a completed or executed host feature percentage. All 472 archived
Legacy files remain byte-identical.
