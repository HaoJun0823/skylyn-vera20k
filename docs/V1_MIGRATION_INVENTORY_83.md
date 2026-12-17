# AutoPlay v4 migration inventory — Continuation 83

| Legacy source | Migrated in this increment | Active path | Still incomplete |
|---|---|---|---|
| `assist/tactics.rs` | Current controller warning and corridor geometry, bounded native outward egress, stationary direct-fire standoff outside actual radius | `src/ra2/special.rs`, `src/ra2/actor.rs`, `src/ra2/l4.rs`, `src/ra2/controller.rs` | All specialist effect and weapon projections, host |
| `assist/micro.rs` | Exact one-cell native crush under explicit Attack, economic role ranking, healthy local strength cohort, fixed target, positive home withdrawal even with vanished target | `src/ra2/special.rs`, `src/ra2/raid.rs`, `src/ra2/controller.rs`, `src/ra2/world.rs` | Gunless crusher admission, automated raider/scout orchestration, deploy/parasite etc., live host |
| `assist/safety.rs` | Reuse hard fixed/controller and mobile segment threat geometry in explicit raid and psychic response; require clear outward exit/destination | `src/ra2/l0/site_risk.rs`, `src/ra2/special.rs`, `src/ra2/raid.rs` | Native legal observation and route projection for all roles |
| `assist/pilots.rs` | Explicit special native admission and service exclusion, no implicit duty switch | `src/ra2/special.rs`, `src/ra2/controller.rs`, `src/ra2/l0/pilot_policy.rs` | Full role-specific actor drivers and live facts |

The 66-record machine-readable inventory remains 57 reviewed/partially
connected and nine preserved/unreviewed this round. These are richer partial
implementations of already-reviewed source families, not four newly reviewed
families or a gameplay completion percentage. All 472 archived legacy paths
remain byte-identical to the supplied original AutoPlay source.
