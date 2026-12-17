# SkyLyn v1.0 — Continuation 58 Migration Inventory

## Purpose

This inventory is a source-tree audit, not a completion percentage. It compares the Legacy autoplay-v4 strategy modules under `legacy/vera20k/src/sim/strategy/assist/` with the active SkyLyn RA2 implementation. Similar filenames or concepts are not proof of semantic equivalence.

## Current snapshot

- Legacy Assist module declarations: 56 (excluding inline test modules).
- Legacy Assist Rust source files: 66 (including nested `advance/`, `orders/`, and test files).
- Active RA2 Rust source files: 50.
- Active L0 modules: 22 implementation modules plus `mod.rs`.
- Preserved Legacy files: 472.
- Candidate Rust `#[test]` functions: see packaging inventory below.

The count of source files is not a measure of migrated functionality. The active code also has RA2 modules outside L0, and several Legacy responsibilities have been reorganized across Controller, Actor, Production, Transport and other modules.

## Module-by-module triage

Status definitions:
- **Kernel present / partial**: an active module with a related responsibility exists, but native wiring or full Legacy behavior is not demonstrated.
- **Related implementation**: responsibility appears to have moved into a differently named active module; equivalence requires call-graph and behavior review.
- **No dedicated counterpart identified**: no clearly corresponding active module was found by this tree-level audit. This does not prove that every behavior is absent.

| Legacy module | Current evidence / likely active location | Triage |
|---|---|---|
| `advance` | `controller`, `actor`, `combat`, `team`, `l0/tactical` | Related implementation; full campaign/push behavior not audited |
| `fallback` | `controller`, `actor` | No dedicated counterpart identified |
| `asset_ops` | `recovery`, `ability`, `controller` | Related implementation; partial |
| `asset_recovery` | `recovery`, `l0/maker_review` | Related implementation; partial |
| `fortifications` | `l0/frontier`, `production` | No dedicated counterpart identified |
| `investment` | `investment`, `l0/investment` | Kernel present / partial |
| `perf` | no clear RA2 counterpart | No dedicated counterpart identified |
| `advanced` | `controller`, `l0/tactical` | No dedicated counterpart identified |
| `army` | `composition`, `team`, `actor` | Related implementation; partial |
| `avoidance` | `navigation`, `l0/navigation`, `l0/graph` | Related implementation; partial |
| `build` | `production`, `l0/economy`, `l0/frontier` | Related implementation; full chooser parity not audited |
| `campaign` | `controller`, `regional` | No dedicated counterpart identified |
| `convergence` | no clear counterpart | No dedicated counterpart identified |
| `census` | `world`, `controller`, `l0/roles` | Related implementation; live census parity not audited |
| `composition` | `composition`, `l0/roles`, `l0/role_table` | Kernel present / partial |
| `combinations` | `composition` | No dedicated counterpart identified |
| `dodge` | `combat`, `l0/combat` | Related implementation; partial |
| `doctrine` | `l0/tactical`, `controller` | No dedicated counterpart identified |
| `economy` | `economy`, `production`, `l0/economy`, `l0/finance` | Kernel present / partial |
| `escort` | `transport`, `team`, `l0/escort` | Kernel present / partial |
| `expand` | `expansion`, `placement_job`, `l0/frontier`, `l0/site_risk` | Related implementation; partial |
| `frontier` | `regional`, `expansion`, `l0/frontier` | Kernel present / partial |
| `intelligence` | `world`, `l0/naval`, `l0/site_risk` | No dedicated counterpart identified |
| `kite` | `combat`, `l0/combat` | No dedicated counterpart identified |
| `joint_ops` | `controller`, `transport`, `team` | No dedicated counterpart identified |
| `micro` | `actor`, `combat`, `l4` | Related implementation; full micro policy not audited |
| `naval` | `l0/naval`, `controller`, `transport` | Kernel present / partial |
| `mission` | `controller`, `team`, `actor` | Related implementation; partial |
| `mobilization` | `production`, `team`, `controller` | No dedicated counterpart identified |
| `navigation` | `l0/navigation`, `l0/graph`, `transport` | Kernel present / partial |
| `orders` | `actor`, `controller`, `l4` | Related implementation; command parity not audited |
| `ore` | `mining`, `l0/ore`, `l0/mining` | Kernel present / partial |
| `pilots` | `actor`, `combat` | No dedicated counterpart identified |
| `plan` | `controller`, `l0/frontier`, `l0/maker_review` | Related implementation; partial |
| `recycle` | `recovery`, `ability`, `production` | No dedicated counterpart identified |
| `recon` | `world`, `l0/naval`, `l0/frontier` | Related implementation; partial |
| `readiness` | `controller`, `production`, `l0/roles` | No dedicated counterpart identified |
| `factory_handoff` | `production`, `ability` | Related implementation; partial |
| `regional_production` | `regional`, `production` | Related implementation; partial |
| `super_ops` | `ability`, `controller`, `l0/super_area`, `l0/chrono` | Related implementation; partial |
| `site_risk` | `l0/site_risk`, `l0/maker_review`, `placement_job` | Kernel present / partial; native observation adapter still missing |
| `capture_access` | `capture`, `l0/placement`, `controller` | Related implementation; partial |
| `siege_counter` | `l0/siege_counter`, `l0/site_risk` | Kernel present / partial; live RuleSet projection still missing |
| `squads` | `team`, `composition`, `actor` | Related implementation; partial |
| `safety` | `l0/site_risk`, `l0/navigation`, `controller` | Related implementation; full safety policy not audited |
| `strategy` | `controller`, `regional`, `l0/frontier` | Related implementation; full strategy tick not audited |
| `strategic_board` | `regional`, `l0/super_area` | No dedicated counterpart identified |
| `tactics` | `l0/tactical`, `l0/combat`, `l0/siege_counter` | Related implementation; partial |
| `tasks` | `controller`, `actor`, `team` | Related implementation; task semantics not audited |
| `task_receipt` | `ability`, `controller` | Related implementation; receipt parity not audited |
| `capability_receipt` | `ability`, `controller` | Related implementation; receipt parity not audited |
| `terrain` | `l0/graph`, `l0/navigation`, `world` | No dedicated counterpart identified |
| `threats` | `combat`, `l0/site_risk`, `world` | Related implementation; partial |
| `tracked` | `controller`, `actor`, `team` | Related implementation; tracking lifecycle not audited |
| `unstuck` | `navigation`, `actor`, `controller` | No dedicated counterpart identified |
| `walls` | `placement`, `l0/placement`, `production` | No dedicated counterpart identified |

## Continuation 58 implementation

### Mind Control reach semantics

Added `siege_counter::mind_control_reach`:
- scans the weapon slots supplied by the native adapter;
- requires a non-`NeverUse` weapon with a Mind Control Warhead;
- uses ceil-rounded maximum range;
- deliberately does not require positive damage or an AG projectile;
- preserves `Some(0)` when a valid Mind Control weapon has zero range, because Legacy `dangerous_battery` tests `Option::is_some()`, not `reach > 0`.

Added `FireEnvelope::resolve_control_weapons`:
- stores control reach independently from ground damage reach;
- clears control reach for a target positively identified as immune;
- leaves immunity derivation to the native rules/target adapter.

### Tests

Added three candidate tests:
- Mind Control reach does not depend on damage or projectile AG.
- `Some(0)` is preserved and `NeverUse` is excluded.
- Site Risk control envelope respects target immunity.

## Remaining proof obligations

This inventory does not establish complete migration. The largest unresolved items are:

1. Native RuleSet and Observation adapters, including weapon/warhead/armor/projectile/missile and occupant facts.
2. Full MCV deployment, cancellation, retreat, retry and maker-review lifecycle against live observations.
3. Production/build chooser parity and cross-task resource arbitration.
4. Army advance, tactical micro, capture, recon, transport, naval and superweapon end-to-end parity.
5. Deterministic replay/regression comparison against autoplay-v4.
6. Rust compile, full unit/integration tests, WASM build/load and actual game execution.

Do not mark a Legacy module complete based only on a similarly named active file. Completion requires traceable call paths, preserved decision semantics, adapter evidence, and executed tests.

