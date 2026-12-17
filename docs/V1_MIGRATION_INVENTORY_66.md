# AutoPlay v4 migration inventory — Continuation 66

This inventory records active pure-policy coverage added in this batch. It does not mark the native Legacy orchestration as ported.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/walls.rs::protected`, `perimeter`, `ring_at`, `gate_cell` | Rule-derived wall eligibility and ring geometry | `src/ra2/l0/walls.rs` | Migrated |
| `assist/walls.rs::base_targets`, `planned_ring` | Primary-base outline with remote-capture exclusion | `src/ra2/l0/walls.rs` | Migrated |
| `assist/walls.rs::autofill_gain`, `next_segment` | Safe segment endpoint and native-fill restrictions | `src/ra2/l0/walls.rs` | Migrated |
| `assist/walls.rs::clear_the_ring`, `outward_cell` | Deterministic safe outward post selection | `src/ra2/l0/walls.rs` | Policy migrated; native order issuing remains Legacy/host |
| `assist/walls.rs::queue_segment`, `build.rs::queue_safe_walls` | Defense-line, infiltration, reserve, and production gates | `src/ra2/l0/walls.rs` | Migrated |
| `build.rs::core_plot`, `service_plot`, `place_finished` | Purpose-specific safe plot admission and blocker disposition | `src/ra2/l0/placement.rs` | Policy migrated; native placement remains Legacy/host |
| `build.rs::asset_defense_site`, `specialized_defense` | Asset priority, bounded candidate scan, and specific AA/ground choice | `src/ra2/l0/defense.rs` | Migrated |
| `fortifications.rs::construction_need` | Threat, mobile reserve, compatible occupant, useful site, and candidate ranking | `src/ra2/l0/fortification.rs` | Selection policy migrated; occupancy/orders remain native |

## Explicitly not complete

- `place_finished` lifecycle integration with live ready-product ordering, per-product site jobs, settlement receipts, and production outbox.
- Native adapter projection for walls, fortification plots, defense weapon coverage and hostile visibility.
- Remaining `assist/build.rs` families and other Legacy strategy modules.
- Cross-module behavior comparison, compile repair, WASM execution and game verification.
