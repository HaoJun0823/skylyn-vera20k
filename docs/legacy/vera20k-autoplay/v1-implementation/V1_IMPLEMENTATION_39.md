# SkyLyn v1.0 — Continuation 39

## Objective

Resume autoplay-v4 migration as the primary goal. This continuation completes a first pure-policy slice of `assist/site_risk.rs` and connects that slice to the previously migrated frontier recommendation. It does not claim the old engine-facing adapter has been ported.

## Source lineage

- `legacy/vera20k/src/sim/strategy/assist/frontier.rs`
- `legacy/vera20k/src/sim/strategy/assist/site_risk.rs`

## Changes

### `src/ra2/l0/site_risk.rs`

Migrated the pure risk geometry and policy rules:

- Chebyshev cell distance.
- Hard weapon coverage as an unconditional veto.
- Nearby mobile pressure as graded soft pressure.
- Support eligibility supplied by the adapter; only eligible support within 10 cells counts.
- Soft pressure requires one more eligible defender than pressure sources.
- A known maker origin requires positive `route_safe == true`; unknown and false route facts fail closed.
- Settlement checks add the legacy margin to known dangerous battery reach.
- Neutral public prize exception relaxes only soft mobile pressure; hard direct fire remains a veto.

The adapter must provide rule-derived weapon reach against the prospective asset, footprint-adjusted threat ranges, currently visible contacts, and positively observed local support. The new module does not inspect hidden entities or fabricate those facts.

### Frontier composition

Added `frontier::recommend_with_risk`, which selects the remote yard and asks the Site Risk kernel to affirm the site before emitting the existing Refinery/Power/Weapons/Defense recommendation. This avoids accepting a bare caller-supplied boolean in the composed path. The older pure `recommend(..., settled_site: bool)` remains for compatibility with the first migration slice and should not be used by a native adapter.

### Explicitly not migrated

The following legacy behavior remains outstanding:

- RuleSet weapon/projectile/warhead interpretation and prospective armour-specific reach.
- Native occupied-gunner observation and operational-building checks.
- Building footprint margins derived from actual ObjectType foundations.
- `Census` support projection (health threshold, service/availability, slot, aircraft exclusion).
- Capture prize eligibility, fixed/mobile capture blockers, and capture-site policy integration.
- Engineer route-risk ranking and prospective ground-leg construction from actual visible enemies.
- `review_makers` durable expansion appointment revalidation and cancellation behavior.
- Actual `Observation`/`Census` adapter, remote local building counts, and production queue connection.

Thus Continuation 39 is a pure-policy migration slice, not a complete Frontier or Site Risk migration.

## Tests

Added six Site Risk unit tests and one Frontier composition test covering hard-fire veto, soft pressure/support threshold, positive route evidence, settlement margin, neutral-public exception, support eligibility/radius, and risk-gated Frontier recommendation.

## Validation

The previous Continuation 38 archive was opened and ZIP-tested before editing. The 472-file Legacy extraction/static-boundary verifier is rerun before packaging. Rust compilation and test execution are not claimed; the environment does not expose an executable `cargo` or `rustfmt`. The new tests are candidate tests only.

No legacy source files, frozen architecture, research root, or license terms were modified.

## Inventory at packaging

- Active Rust source files: 48.
- Candidate `#[test]` functions across active Rust source and `tests/`: 108.
- Preserved Legacy files: 472.

The extraction verifier returned exit code 0 and reported all 472 Legacy file hashes/lengths plus Cargo manifest/import/command-boundary static checks as passing. Its own note correctly states that this does not cover Rust compilation, tests, WASM loading, or gameplay. No `cargo` or `rustfmt` executable is available in this runtime, so those checks were not run.
