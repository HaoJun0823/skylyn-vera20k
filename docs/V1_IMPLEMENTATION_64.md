# SkyLyn v1.0 — Continuation 64

## Objective

Migrate a larger portion of Legacy `assist/build.rs::income_investment` and `capital_candidate` into the pure L0 policy layer. This round focuses on candidate ordering, economic screening, payback, affordability horizon, and reservation continuity.

## Changes

Extended `src/ra2/l0/build_policy.rs` with:

- `IncomeChoiceKind`
- `IncomeCandidate`
- `IncomeInvestmentContext`
- `income_investment_choice`

### Decision order

1. Apply the operational economy and emergency gates.
2. Compute the combat screen (`available_fighters >= 4` or `healthy_ground_hulls >= 2`).
3. Preserve the low-income vehicle floor when there are at least two harvesters, four available ground fighters, and income is absent or below 1200.
4. Consider the first eligible next harvester, preserving the opening exception for exactly one current harvester only when the wallet covers the vehicle floor.
5. If there are at least two harvesters, or no admissible next harvester exists, consider capital investments.
6. Rank eligible Purifier/Industrial Plant/Cloning Vats candidates by benefit per total cost; require at least half-cost projected benefit and no more than a two-income-rate funding horizon.
7. If no capital investment wins, select an additional Refinery when the combat screen exists and the observed refinery target is not met.
8. Otherwise return the next Harvester candidate.

### Candidate admission and reservation

Each candidate is supplied with native-resolved facts: `CanBuild`, ownership/standing count, in-production state, tech permission, producer availability, cost, benefit, and optional power prerequisite. The selector rejects candidates lacking these gates.

An active income-bank reservation remains valid when it names either the investment itself or the specific generator that must be purchased first. A busy Building/Vehicle queue does not erase the investment intention: the caller can continue using its income bank to reserve funds while that queue is occupied.

### Explicit limits

The native adapter still computes:
- remaining ore stock, ore value and purifier bonus;
- industrial-plant discount and eligible roster savings;
- cloning savings under supported native clone rules;
- candidate enumeration order and current `CanBuild`/producer facts;
- extra generator identity/cost and the active income-bank reservation;
- real `Budget::after_commitment` and `Budget::reserving` semantics.

This round does not connect the selector to the live `income_investment` orchestrator, `build_next`, `queue_unit`, or native production receipts. No live game behavior is claimed.

## Tests

Added seven candidate tests for priority order, emergency/recovery rejection, payback and funding horizon, candidate admission, vehicle-floor/screen behavior, active power-reservation continuity, and retaining an investment while a production line is busy.

## Validation

- Continuation 63 archive ZIP-tested before editing.
- 472-file Legacy SHA-256/length verifier and static Cargo manifest/import/command-boundary checks rerun.
- Cargo compile/test/format and WASM loading remain unverified because the environment denies launching Cargo.
- No Legacy source, research root, frozen architecture, or license terms modified.

## Packaging inventory

- Active Rust source files: 53.
- Candidate `#[test]` functions across active Rust source and `tests/`: 197.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
