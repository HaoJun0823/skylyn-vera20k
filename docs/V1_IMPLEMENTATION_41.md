# SkyLyn v1.0 — Continuation 41

## Objective

Continue the autoplay-v4 AssistBrain migration. This continuation corrects the Site Risk adapter contract and ports the exact Census support-eligibility projection used by legacy `site_risk.rs::supports`.

## Source lineage

- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs`
- `legacy/vera20k/src/sim/strategy/assist/census.rs::Census::available` and `Unit` fields

## Changes

### 1. Exact support eligibility projection

Added `SupportSlot`, `SupportFacts`, and `SupportFacts::eligible/project` in `src/ra2/l0/site_risk.rs`.

A defender counts only when:
- the upstream Census `available` predicate is positively true;
- health is known and at least 600 permille;
- the slot is Infantry or Vehicle;
- aircraft is positively false.

Unknown availability, health, slot, or aircraft status fails closed. The upstream `available` fact must already include the legacy census gates: combat trait, controllability, not in service, positive fight points, not a yard maker or harvester, and not in the unavailable set. The projection does not pretend to reconstruct that full Census from incomplete `World::UnitFacts`.

### 2. Separate direct fire from mind control

Corrected `FireEnvelope` to carry independent `ground_fire_reach` and `control_reach`. The prior combined reach could not faithfully model legacy `engineer_route_risk` for victims immune to psionics. The migrated route score now uses:

`max(ground_fire_reach, control_reach)` for susceptible victims, and
`ground_fire_reach` only for immune victims.

Fixed/mobile capture blockers use direct ground-fire reach only. Inactive fixed buildings remain excluded from engineer route scoring, matching the legacy source.

## Tests

Added one candidate test for the 600-permille boundary, slot restrictions, aircraft exclusion, and unknown facts. Extended route-risk tests to distinguish control-only threats from direct fire and to verify immunity handling.

## Explicitly outstanding

- RuleSet weapon/projectile/warhead and target-armour compatibility derivation.
- Native observed occupied-garrison weapons and actual occupied range.
- The complete upstream Census adapter (including `available` computation).
- `YardSurvey::read` construction from actual visible observations and rules.
- `review_makers` persistent MCV safety review, task cancellation, blocked-site memory, safe outward escape and retry cooldown.
- Full integration into the native engineer task decision path.

This remains a partial Site Risk migration. No active native adapter is claimed.

## Validation

Continuation 40 archive was ZIP-tested before editing. The 472-file Legacy verifier is rerun before packaging. Cargo compile/test/format checks are attempted but may remain unavailable in this environment. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 113.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. This verifier does not compile or execute Rust tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied by the environment. No claim of compile or test success is made.
