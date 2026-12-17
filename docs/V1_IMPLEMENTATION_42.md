# SkyLyn v1.0 — Continuation 42

## Objective

Continue the autoplay-v4 AssistBrain `site_risk.rs` migration. This continuation ports the route-safety geometry/policy layer independently of native RuleSet and Observation types, which are not part of the active RA2 module in this migration branch.

## Legacy source lineage

- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs::ProspectiveLegs`
- `legacy/vera20k/src/sim/strategy/assist/safety.rs::safe_leg`
- `legacy/vera20k/src/sim/strategy/assist/safety.rs::crosses_mobile_range`
- `legacy/vera20k/src/sim/strategy/assist/tactics.rs::path_enters_control_box`

## Changes

Added to `src/ra2/l0/site_risk.rs`:

- `Envelope`: resolved fixed exclusion envelope.
- `crosses_mobile_range`: exact integer finite-segment/circle intersection using i128 arithmetic, avoiding square-corner overblocking for ordinary mobile weapons.
- `safe_leg`: fixed-envelope path rejection, with the legacy escape exception only when the actor starts within the envelope, moves outward on a dominant axis, and ends strictly farther from the threat.
- `prospective_leg_safe`: composes adapter-provided ground-fire and mind-control reach. Inactive fixed buildings are ignored. Control and fixed direct fire use square envelopes; mobile direct fire uses the circular corridor. Victim mind-control immunity suppresses only the control envelope.

The active module still accepts already resolved reach facts. It does not parse RuleSet, identify missile spawn families, calculate armour/warhead interaction, or read occupied garrison weapons.

## Tests

Added three candidate unit tests covering circle-vs-square mobile geometry, outward-only fixed-fire escape, and fixed/mobile/control prospective route behavior.

## Still outstanding

- RuleSet weapon/projectile/warhead/armour compatibility and missile-spawner effective warhead resolution.
- Occupied-garrison `GetWeapon`/actual range observation.
- Native `Observation`/`Census` adapter and full `YardSurvey::read`.
- Capture prize identity and blocker policy wired to real native entities.
- `review_makers` durable MCV appointment, task cancellation, blocked-site memory, outward escape and cooldown.
- Frontier real building counts and production queue closure.

No full Site Risk migration or gameplay restoration is claimed.

## Validation

Continuation 41 archive was ZIP-tested before editing. The 472-file Legacy verifier is rerun before packaging. Cargo compile/test/format are attempted; if the environment denies execution, that limitation is recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 116.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not compile or run Rust tests. `cargo test --offline` and `cargo fmt --check` could not run because the environment denied execution of `cargo`. No compilation, test, WASM or gameplay success is claimed.
