# AutoPlay v4 migration inventory — Continuation 70

This inventory records native-aware candidate policies added in this batch. Host projection and native orchestration remain distinct from the migrated pure decisions.

| Legacy source | Migrated policy | Active destination | Status |
|---|---|---|---|
| `assist/build.rs::core_role` | Group-specific Power/Proc/Barracks/Factory/Radar/Tech roles | `src/ra2/l0/build_candidates.rs` | Migrated |
| `assist/build.rs::available_core`, `owned_core` | Configured-list then prerequisite-group order; deduplicated owned counts | `src/ra2/l0/build_candidates.rs` | Policy migrated; ordered RuleSet projection remains host-owned |
| `assist/build.rs::available_structure` | Native buildability, producer, queue, blackout, retry, and grid-settle gates | `src/ra2/l0/build_candidates.rs` | Migrated as a fact selector |
| `assist/build.rs::first_buildable`, `prefer_native_candidate` | First native-list candidate and preferred/fallback ordering | `src/ra2/l0/build_candidates.rs` | Migrated |
| `assist/build.rs::house_owns`, `producer_tech_mask`, `foreign_yard`, `foreign_tech_for_yard`, `foreign_unit` | Country masks, captured producer tech, foreign yard/prerequisite/unit proof | `src/ra2/l0/build_candidates.rs` | Policy migrated; masks and observed producers supplied by host |
| `assist/build.rs::foreign_tech_building` | Native-yard recovery gate, per-yard tech order, ownership/production/funding filters | `src/ra2/l0/build_candidates.rs` | Candidate selector migrated; candidate enumeration remains host-owned |
| `assist/build.rs::country_special_tokens` | Existing country-special selector reused | `src/ra2/l0/facility_policy.rs` | Already present; unchanged this batch |

## Explicitly not complete

- Native controller calls and RuleSet/Observation projection.
- Full `plan::answer_where_available` step table, gates, desired counts, and ranking.
- Other remaining `assist/build.rs` helper families and other Legacy strategy files.
- Compile repair, test execution, WASM loading, and gameplay verification.
