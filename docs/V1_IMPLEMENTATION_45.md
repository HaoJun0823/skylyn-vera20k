# SkyLyn v1.0 — Continuation 45

## Objective

Continue the autoplay-v4 AssistBrain migration by extracting the durable MCV appointment review lifecycle from legacy `site_risk.rs::review_makers` into a testable pure decision kernel.

## Source lineage

- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::review_makers`
- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::YardSurvey::{route,site,exposure}`

## Changes

Added `src/ra2/l0/maker_review.rs` and exported it from `src/ra2/l0/mod.rs`.

The new kernel accepts host-resolved facts and returns a `MakerReviewDecision`. It covers:

- Detecting a stale/unsafe durable journey.
- Invalidating the expansion probe, journey, obstruction marker and yard commitment.
- Retaining the failed journey cell for 600 ticks.
- Cancelling tracked work and removing that actor's stale orders/attachments when no safe movement should be preserved.
- Refreshing the risk diagnostic cooldown for 60 ticks.
- Preserving a newly proposed safe move.
- Preserving an already safe native destination.
- Selecting an outward escape candidate only when exposed and the cooldown is due.
- Ranking escape candidates by exposure, distance to rear, larger ring first, then stable cell order.
- Issuing a stop decision for an actively dangerous native destination even while the diagnostic cooldown is active.

The kernel deliberately does not decide whether production is enabled, enumerate actual MCVs, inspect native destinations, validate terrain/playfield/movement zones, or apply Outbox/task-tracker mutations. The host adapter must supply those observed facts and apply the returned decision. No native engine integration is claimed.

## Audit repair

The Continuation 44 `site_risk.rs` tail contained a literal escaped newline and a test placed outside its test module. This continuation repairs the malformed test-module boundary before adding new work. The earlier static verifier had not detected Rust syntax errors; this is recorded as a validation gap, not retroactively described as a successful compile.

## Tests

Added six candidate tests covering:
- 600-tick blocked-site memory and unsafe native destination stop.
- Safe newly proposed movement preservation.
- Safe native destination preservation.
- Deterministic outward escape ranking and exclusion of unsafe candidates.
- 60-tick retry cooldown behavior.
- Immediate dangerous-native-destination stop despite cooldown.

## Remaining work

- Connect the decision kernel to actual AssistBrain maker state, task tracker, Outbox, native destination and production-enabled gate.
- Implement native MCV enumeration and `deploys_into` resolution.
- Wire `YardSurvey::read` to actual visible Observation/RuleSet facts and full Census availability.
- Verify blocked-site pruning and journey lifecycle against all legacy call sites.
- Complete Frontier inventory/production queue integration.

## Validation

Continuation 44 archive was ZIP-tested before editing. The 472-file Legacy verifier is rerun. Rust compilation/tests/format are attempted; environment restrictions are recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 129.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied; `rustc` and `rustfmt` are not installed. No compile, test, WASM or gameplay success is claimed.
