# SkyLyn v1.0 — Continuation 40

## Objective

Continue the autoplay-v4 AssistBrain migration. This continuation extends the pure `site_risk.rs` policy kernel with the geometry and candidate-filtering behavior used by capture and engineer-route decisions. It does not add a new naval/gameplay feature.

## Source lineage

`legacy/vera20k/src/sim/strategy/assist/site_risk.rs`, with exact geometry cross-check against `legacy/vera20k/src/sim/strategy/assist/tactics.rs::path_enters_control_box`.

## Migrated in this continuation

Added to `src/ra2/l0/site_risk.rs`:

- `footprint_margin`: legacy `max(width,height).clamp(1,8)`.
- `path_enters_control_box`: line-segment clipping against a Chebyshev square, preserving boundary contact and detecting paths whose endpoints are both outside.
- `engineer_route_risk`: deterministic route-risk score over currently visible, adapter-supplied rule-derived weapon/control envelopes; inactive fixed buildings are ignored; fixed and mobile risk weights remain 2 and 3; their extra buffers remain 3 and 7 cells.
- `fixed_capture_blockers`: target eligibility, target exclusion, fixed-building classification, operational/blackout policy for ordinary hostile military assets, prospective public/non-hostile/yard/factory exceptions, and footprint margin + 2.
- `mobile_capture_fire_blockers`: excludes the prize itself and buildings, requires positive direct-fire reach, and applies the captured building footprint margin.

`FireEnvelope.reach` is explicitly an adapter-provided maximum effective ground weapon/control reach against the prospective victim. The new code does not invent weapon compatibility, query hidden types, or calculate native engine reach.

## Still not migrated

- RuleSet weapon/projectile/warhead and armour compatibility calculation (`reach_against`, `potential_ground_reach`).
- Native observed occupied-garrison weapon slots and `GetWeapon` equivalent.
- Census support eligibility (`available`, health >= 600 permille, Infantry/Vehicle slot, non-aircraft).
- Real `Observation`/`Census` adapter and complete `YardSurvey::read`.
- Capture prize identity and public asset classification from actual rules.
- Full prospective engineer leg adapter and integration with native specialist task routing.
- `review_makers`: durable MCV appointment validation, task cancellation, blocked-site memory, safe outward escape, and cooldown behavior.

The module is still a policy kernel, not a complete replacement of legacy `site_risk.rs`.

## Tests

Added four candidate unit tests for line clipping, engineer route risk scoring, capture blocker footprint/blackout policy, and footprint margin clamping.

## Validation

The source archive from Continuation 39 was ZIP-tested before editing. The legacy extraction verifier is rerun before packaging. Rust compilation and test execution are not claimed; this runtime does not provide an executable Cargo toolchain. No Legacy files, research root, frozen architecture, or license terms were changed.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 112.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier explicitly does not compile or execute Rust tests. `cargo test --offline` and `cargo fmt --check` could not run because invoking `cargo` was denied by the environment. No claim of compilation or test success is made.
