# SkyLyn v1.0 — Continuation 63

## Objective

Broaden the `assist/build.rs` migration with a reusable build-queue admission kernel and two economic investment policy predicates. This continues the migration toward the `build_next` and `income_investment` decisions without pretending the complete native orchestrator has been ported.

## Changes

Added `src/ra2/l0/build_policy.rs`, exported by `l0/mod.rs`.

### Independent production queues

- `BuildQueue`: Building or Defense.
- `QueueSnapshot`: product, queued count, ready product, and already-proposed work.
- `BuildQueues::admission`: reports whether the requested queue can accept work, whether that queue is busy, or whether both queues are busy.

This preserves the Legacy distinction between the main construction strip and the separate defense strip. A busy Defense queue does not block a free Building queue, and vice versa. A ready-but-not-deployed structure and an already-proposed command both prevent duplicate queue submissions.

### Economic investment gate

`income_investment_allowed` migrates the initial Legacy eligibility conjunction:
- at least one construction yard, refinery, and harvester;
- not under immediate attack;
- not recovering income;
- no power shortage or blackout;
- no local air emergency.

This is only the initial gate. Candidate selection, budget after commitments, screen strength, ore evidence, vehicle-floor reservation, line availability, and actual queue receipts remain outside this helper.

### Harvester reserve exemption

`earns_its_keep` migrates the rule-flag exemptions for:
- OrePurifier, FactoryPlant, Cloning;
- power, refinery, weapons, radar and tech core structures.

The host must resolve the corresponding RuleSet flags/type-list membership; the helper does not hard-code RA2 type names.

## Tests

Added five candidate tests covering independent queues, ready/proposed/queued occupancy, the income investment eligibility conjunction, and each reserve exemption class.

## Integration boundary

This is a pure policy module only. It is not yet called from the native `build_next` or `income_investment` orchestrator. The host must project queue state and strategic facts, call the helpers at the corresponding decision points, and preserve existing Outbox/production receipt semantics. No queue command is generated here.

## Validation

- Continuation 62 archive ZIP-tested before editing.
- Legacy SHA-256/length verifier and static Cargo manifest/import/command-boundary checks rerun.
- Cargo compile/test/format and WASM loading remain unverified because this environment denies launching Cargo.
- No Legacy source, research root, frozen architecture, or license terms modified.

## Packaging inventory

- Active Rust source files: 53.
- Candidate `#[test]` functions across active Rust source and `tests/`: 190.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
