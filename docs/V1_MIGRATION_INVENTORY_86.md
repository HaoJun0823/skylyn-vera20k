# AutoPlay v4 migration inventory — Continuation 86

| Legacy source | Migrated/reviewed in this increment | Active path | Still incomplete |
|---|---|---|---|
| `assist/mod.rs` | Current Assist scope lifecycle, per-epoch hand release including duplicate renders, current census-driven Director review, soft expansion savings interruption, actual Gateway disposition audit, scope-only SDK probe | `src/ra2/lifecycle.rs`, `src/ra2/controller.rs`, `src/core/gateway.rs`, `adapters/vera20k-copilot/src/lib.rs` | Full autonomous strategic pipeline, producer/specialist/mission callback integration, native host projections |
| `assist/super_ops.rs`, `assist/orders.rs` | Separate unpaid Chronosphere PreClick and ChronoWarp PostClick, exact cohort/landing recheck, correlated effect/arrival, independent L2 reservations and fixed objective handoff | `src/ra2/chrono_ops.rs`, `src/ra2/l0/chrono.rs`, `src/ra2/controller.rs`, `src/ra2/ability.rs` | Native projection/receipt production and live adapter, native paid sequence tickets, assembly and alternative landing, partial native scatter/arrival |
| `assist/build/tests.rs` | Review and test traceability (38 original tests) | `docs/V1_LEGACY_TEST_MAP_86.md` | Original native scenarios not executed |
| `assist/composition/tests.rs` | Review and test traceability (24 original tests) | `docs/V1_LEGACY_TEST_MAP_86.md` | Original native scenarios not executed |
| `assist/orders/tests.rs` | Review and test traceability (49 original tests) | `docs/V1_LEGACY_TEST_MAP_86.md` | Original native scenarios not executed |

One previously unreviewed source becomes `partial_algorithm_connected`,
three original test modules become `reviewed_test_mapping`. 66/66 records
have review or mapping status: 57 connected partial algorithms, 5 partial
semantics, 1 partial algorithm, 3 test mappings. This is inventory closure,
NOT functionality completion or tested parity. All 472 archived Legacy
files remain byte-identical. Review found multiple outstanding native
behavior gaps: see the detailed 111-test mapping.
