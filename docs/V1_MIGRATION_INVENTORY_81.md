# AutoPlay v4 migration inventory — Continuation 81

| Legacy source | Migrated in this batch | Active path | Explicitly incomplete |
|---|---|---|---|
| `assist/capture_access.rs` | Exact engineer perimeter/ready evidence reconciled with observed wall/access and asset status; safe native firing post/annulus retained; contradictions unresolved | `src/ra2/joint.rs`, `src/ra2/capture.rs`, `src/ra2/breach.rs`, `src/ra2/controller.rs` | Full native footprint-overlay scan, native zone/weapon/warhead projection, complete wall selection |
| `assist/joint_ops.rs` | Explicit single-target engineer/screen/breaker atomic reservation; observed stage gating, bounded deadlines, abort on role loss and protected prize via existing capture claim | `src/ra2/joint.rs`, `src/ra2/controller.rs`, `src/ra2/screen.rs`, `src/ra2/breach.rs` | Autonomous target discovery/mustering, damage-based breach handoffs and actor replacement, formations, multi-site/yard return integration, native host |
| `assist/avoidance.rs` | Two-leg threat-band corner geometry, bounded certified native route posts, current actor/task/revision/origin checks and L4 recheck | `src/ra2/walk.rs`, `src/ra2/actor.rs`, `src/ra2/l4.rs`, `src/ra2/world.rs` | Full live threat/range projection, cross-gun exposure, automatic blocker clearing and broader non-Reach mission coverage |
| `assist/unstuck.rs` | Native stall or actual A/B oscillation, best distance watch, 180 tick stall, six reversals, alternating flank, 300 tick cooldown, revision-bound two-attempt cap | `src/ra2/walk.rs`, `src/ra2/actor.rs`, `src/ra2/world.rs` | Native observed mission/destination flips, service-aware full fleet recovery scheduling, global escape cap, real pathfinder verification |

The machine-readable inventory contains 66 records; 11 remain explicitly
unreviewed. Four records move from preserved/unreviewed to partial algorithm
connection (55/66 reviewed or partially connected). This is source inventory
coverage, not a completed or executed host feature percentage. All 472 archived
Legacy files remain byte-identical.
