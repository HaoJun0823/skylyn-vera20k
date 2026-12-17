# SkyLyn v1.0 — Continuation 48

## Objective

Harden the MCV review/deployment boundary against a critical race: a maker appointment can become unsafe after a native Deploy request has been submitted but before its effect receipt is observed.

## Changes

### 1. Preserve unresolved native Deploy attempts

`Deployment` now carries `cancel_after_settlement`.

When `review_expansion_maker` invalidates a maker while its Deployment is `Awaiting(DeployAttempt)`:
- The Deployment record is retained.
- The deployment task is not cancelled yet; its source lease remains until the native effect is known.
- The attempt is marked `cancel_after_settlement`.
- Other open Forces `Goal::Reach` tasks for that maker are still cancelled.

This prevents an already-submitted native side effect from being forgotten and the source maker from being released prematurely.

### 2. Receipt-driven terminal behavior

When a matching receipt arrives:
- `Converted(yard)` is still validated and accepted even after the review invalidation. The successor yard is protected by the existing yard commitment path.
- `NoEffect` is validated against current maker/retired facts, then transitions to `Paused` rather than back to `Travelling` when `cancel_after_settlement` is set.
- The controller cancels and retires the paused invalidated deployment after settlement.
- No new Deploy request is emitted for the invalidated appointment.

### 3. Tests

Added two candidate tests:
- Invalidated Awaiting deployment retains receipt processing and pauses after confirmed NoEffect.
- Invalidated Awaiting deployment still accepts a positively confirmed conversion.

## Boundaries

No native Stop/Move adapter, native destination reader, Outbox attachment API, or game host was present in this source extraction. This continuation does not claim those are integrated. It specifically protects the in-flight Deploy effect and resource lifetime.

## Validation

Continuation 47 archive ZIP-tested before editing. The 472-file Legacy extraction verifier is rerun. Cargo compile/test/format are attempted; unavailable execution is recorded. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 131.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
