# SkyLyn v1.0 — Continuation 49

## Objective

Finish the cleanup side of Continuation 48's in-flight MCV deployment protection. A review-invalidated Deployment must remain present until the native request is settled, but it must not remain in the Controller map after either terminal outcome.

## Changes

### 1. Terminal retirement predicate

Added `Deployment::retire_after_review()`.

It returns true only when:
- `cancel_after_settlement` is set; and
- the phase is `Paused` (a confirmed NoEffect) or `Completed(yard)` (a confirmed conversion).

It remains false while the native effect is still `Awaiting`, and for ordinary deployments not invalidated by review.

### 2. Controller cleanup

`Controller::drive_deployments` now:
- Accepts and validates the receipt as before.
- For `Completed(yard)`, protects the successor yard commitment and cancels the source task.
- For either terminal reviewed state, cancels the source task and schedules the maker's Deployment record for removal after iteration.
- Does not remove an Awaiting record or release its source lease prematurely.

This prevents stale Completed Deployment records from accumulating while preserving the receipt/commitment sequence.

### 3. Tests

Added one candidate test proving the retirement predicate is false before and during Awaiting, and becomes true only after a confirmed conversion. Existing NoEffect and Converted receipt tests remain.

## Scope and limitations

This is lifecycle cleanup, not native host integration. The extraction still lacks a concrete game adapter that supplies native destination facts and applies Stop/Move order replacement or Outbox attachment cleanup. No claim of full AssistBrain integration or live gameplay is made.

## Validation

Continuation 48 archive was ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; toolchain execution restrictions are recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 132.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
