# SkyLyn v1.0 · implementation continuation 01

## Baseline and scope

- Uploaded `skylyn.zip`, implementation submodule at `23ac6d4f2f7d2cd66acc38497010d9b40ea63906`.
- Research root: frozen Architecture v1.0, CONTRACTS, INVARIANTS and CONFORMANCE. Unchanged.
- Implementation working tree in this upload was Alpha 01, not the previously delivered Batch 04. This change is relative to the actual uploaded working tree; it neither contains nor claims to supersede the unavailable Batch 04 implementation.
- Keep `skylyn-vera20k` independently buildable; no dependency on research root or another implementation. Existing GPL-3.0-only license unchanged.
- No Rust toolchain in this environment. No compilation, native game run, WASM build or conformance PASS is claimed.

## Active implementation changes

| Responsibility | Code | Scope |
|---|---|---|
| L0 | `ra2/l0/{graph,navigation,ore,investment,economy}.rs` | Shared per-actor route query, bounded A*, observed ore demand, line workload and investment recommendations. L0 does not commit resources. |
| L1 | `ra2/production.rs::ProductionDecision` | Concrete product, quantity, priority, fixed factory or explicitly delegated candidate set, resumption permission and time limits. No autonomous strategy invented in L2. |
| L2 | `ra2/production.rs`, `ra2/team.rs`, `ra2/controller.rs` | Persistent production order, separate attempts and receipts, partial delivery, pause, explicit resume, line reservation/quarantine, individual team membership and atomic movement assignments. |
| L3 | `ra2/actor.rs` | Persistent local travel intent and bounded recovery post; original movement goal remains in L2. |
| L4 | `ra2/l4.rs`, `core/gateway.rs` | Translation from local travel intent and direct production operation into the common action gateway. Native adapter still accepts only its original verified Move. |

## Important behavior and limitations

- A production order persists independently of the factory lease. A positive receipt is matched to decision/attempt, factory, product, time and a distinct delivered entity. A boolean submission result never counts as production. An uncertain pending attempt prevents another order from using its native line, including after cancellation. Explicit host evidence is needed to clear uncertainty. This can leave a line blocked indefinitely if the host never provides a correlated outcome. Do not invent one.
- A fixed factory is a lifetime identity, not merely a raw handle. The delegated set is explicit; current selection is deterministic. A random-choice requirement is not implemented. Priority is respected for new assignments; no running native attempt is preempted. Production credit is based on verified receipts, not proximity, visibility or wallet changes.
- Delivered identities remain historical even if no longer alive. Team assembly requires present authorization, known position and positive native delivery-release evidence. Team has no combined capability. Every member receives an individual movement task through the common resource ledger. This is not a general squad-combat implementation.
- A current actor-specific verified ground projection and positive native stall evidence are required before using the migrated recovery algorithm. The 45-frame additional no-progress threshold is an implementation choice, not a frozen spec parameter or an asserted legacy threshold. Stale/absent projections cannot authorize the recovery post. The original native move is retained as the goal.
- Production uses the same coordinator and command gateway as movement, but only the existing movement path is connected to the real guest. The current `Writer` rejects all unsupported actions. No automatic production enablement, guessed SDK method, fake receipt, or raw engine mutation was introduced.
- The existing generic movement task still uses terminal `Unconfirmed` on a timeout. Full v1.0 persistent pause/resume for other task types and the standard idle guard task are not implemented in this continuation. The original explicit one-unit probe is preserved.
- Unknown/factory-unavailable selection reasons are not yet separated into every KNOW-04 category. Full ability evaluation, autonomous L1 economy/build decisions, all old tactical/transport/specialist/MCV strategies and the Bot adapter remain incomplete. No gameplay parity claim.

## Verification plan / results

Static checks executed:
- `tools/verify_extraction.py` after restoring 48 CRLF-transcoded legacy files to exactly the recorded original bytes.
- Every archived research-root non-Git file and unmodified implementation asset checked against this upload.
- ZIP round-trip verification, manifest check, and source/test inventory.

Candidate tests (not executed):
- `tests/production_contract.rs`: V-01 partial production + team, repeat decision IDs, shared line exclusivity, canceled ambiguous attempt, fixed/delegated identity, permission change, duplicate/wrong receipt, positive factory handoff, timeout and priority.
- `tests/legacy_queries.rs`: ore demand, observed workload and investment, bounded route and corner restrictions.
- `tests/actor_autonomy.rs`: original tests plus positive native stall / recovery and stale projection.

Use a Rust 2024 toolchain, `cargo test --offline`, then `cargo fmt --check` (new code may need formatting). The previous 15 test PASS entries in the uploaded README concern Alpha 01 only. Do not interpret these candidate tests as executed. Build and validate the SDK adapter separately once a legitimate native production/receipt/identity interface is available.

## Next migration work

Complete the remaining v1.0 L2 persistent task lifecycle and default guard. Then connect verified native production and handoff facts; implement full rule/ability observation and actual L1 strategy; port original combat, mining, transportation, specialist and multi-stage asset recovery behavior. Use the frozen CONFORMANCE V-01–V-04 as the end-to-end checks, not file counts. Retain historical legacy, experiment data and evidence in this implementation repository.
