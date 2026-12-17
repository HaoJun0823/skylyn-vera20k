# SkyLyn v1.0 — Continuation 44

## Objective

Continue the autoplay-v4 AssistBrain migration. Implement the full pure-policy construction stage of legacy `YardSurvey::read`, and connect it to Frontier through an adapter-facing survey object. This is not a native Observation/RuleSet adapter and does not claim the full AssistBrain lifecycle is restored.

## Source lineage

- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::YardSurvey::read`
- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::YardSurvey::{route,site,settled_site,exposure}`
- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::{threats,pressure,supports}`
- `legacy/vera20k/src/sim/strategy/assist/frontier.rs`

## Changes

### 1. `YardSurvey::read` pure-policy construction

Added `YardEnemyFacts` and `YardSurvey` in `src/ra2/l0/site_risk.rs`.

The builder accepts only adapter-resolved facts for the currently visible enemy slice and one prospective yard:

- Prospective yard footprint is clamped using the legacy 1..=8 margin.
- Current maker route envelopes include active visible fixed/mobile threats and mind-control reach.
- Current threat pressure uses target-specific ground-fire reach plus yard footprint.
- Visible mobile enemy engineers contribute soft pressure, not fabricated lethal reach.
- Offline fixed buildings are excluded from current route and site threats.
- Dangerous batteries remain in `settlement_guns` even when offline, because they may regain power after deployment.
- Census support facts are projected through the 600-permille, availability, ground-slot and non-aircraft gates already introduced.
- Unknown/stale data must be filtered by the adapter before constructing the visible slice; the policy kernel itself never infers hidden contacts.

### 2. Survey behavior

Implemented:
- `route`: fixed-envelope segment validation with the outward escape exception.
- `site`: direct-fire veto, route requirement, and graded mobile pressure with local support.
- `settled_site`: additional future battery safety margin.
- `exposure`: count of current maker danger envelopes at a cell.

### 3. Frontier integration

Added `frontier::recommend_with_survey`, which consumes the full YardSurvey instead of a bare `settled_site` boolean. The older APIs remain for compatibility but the new adapter-facing path is preferred.

## Still outstanding

- Native `RuleSet`/`Observation` extraction into `YardEnemyFacts` and `SupportFacts`.
- Actual occupied-garrison weapon observation and native Gunner `GetWeapon`.
- Full `Census::available` predicate, including service, controllability, combat traits, points, maker/harvester and unavailable set.
- Complete actor-specific safety envelope differences (spy disguise and actor-specific control reach).
- Full `review_makers` state machine: appointment validation, blocked-site memory, tracked-task cancellation, safe outward escape selection, cooldown and native destination handling.
- Production/Frontier observation and build queue integration.

No native order execution, hidden-object lookup, WASM gameplay or full legacy `site_risk.rs` completion is claimed.

## Tests

Added two YardSurvey tests and one Frontier composition test. They cover current-vs-future battery projection, footprint-adjusted mobile threat, support projection, route gating, and refusal to accept an unknown maker route.

## Validation

Continuation 43 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun before packaging. Cargo compile/test/format are attempted; if unavailable, this is recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 123.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because the environment denied execution of `cargo`. No compile, test, WASM or gameplay success is claimed.
