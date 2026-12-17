# AutoPlay v4 migration inventory — Continuation 80

| Legacy source | Migrated in this batch | Active path | Explicitly incomplete |
|---|---|---|---|
| `assist/advance/ordinary.rs` | Current ordinary admission, strength/assembly, regional separation, per-actor progress watchdog and atomic L2 launch/review | `src/ra2/l0/ordinary_policy.rs`, `src/ra2/controller.rs`, `src/ra2/world.rs` | gathering/formation, automatic plan/reanchor, reinforcements, group resume, native projections |
| `assist/advance/targets.rs` | Near/regional refinery rank, bounded perimeter/power rank, rotating reachable target window | `src/ra2/l0/ordinary_policy.rs` | comprehensive special target selection, neutral blocker and native reach probes |
| `assist/asset_ops.rs` | Rule-projected capture value, status/clearance/muster hints, recon memory, explicit L2 Capture entry and live review | `src/ra2/l0/asset_policy.rs`, `src/ra2/capture.rs`, `src/ra2/controller.rs` | native neutral capture, persistent joint clearance/muster/technology exploitation, actual host survey and retries |
| `assist/asset_recovery.rs` | Living anchor selection, remote captured/emergency salvage, verified exit and return route, native receipt-based conversion | `src/ra2/l0/asset_recovery_policy.rs`, `src/ra2/recovery.rs`, `src/ra2/controller.rs` | high-level scheduling, native origin/route data, reanchor/redeploy, host verification |

The machine-readable inventory contains 66 records; 15 are still explicitly
unreviewed. Four records move from preserved/unreviewed to partial algorithm
connection. Partial coverage is not a completed AutoPlay host feature.
All 472 archived Legacy files remain byte-identical.
