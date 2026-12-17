# SkyLyn v1.0 — Continuation 46

## Objective

Connect the migrated MCV review policy to the existing RA2 Controller's durable expansion/deployment task ownership, without pretending the adapter already exposes the complete native AssistBrain/Outbox contract.

## Changes

### Controller integration

`src/ra2/controller.rs` now owns:
- `blocked_expansion_sites`: coordinate-keyed expiry memory.
- `maker_risk_retry`: per-maker retry deadlines.
- `review_expansion_maker`: validates snapshot tick and Forces authority, merges controller-owned blocked-site/cooldown facts into `MakerReviewInput`, runs the L0 decision kernel, stores returned memory, and cancels/pauses an active deployment when the decision requires tracked-task cancellation.
- `expansion_site_blocked`: queries a still-live blocked-site entry.
- `expansion_candidates`: filters the pure expansion candidate list against blocked-site memory.
- `plan_expansion_travel`: now uses the filtered candidate API, so a recently invalidated site cannot immediately be selected again through this controller entry point.

### Boundaries kept explicit

- `MakerReviewDecision::replacement` is returned to the host adapter; this Controller does not synthesize a native `Move`/`Stop` command from coordinates because native cell conversion, route validation, and order arbitration are adapter responsibilities.
- The current World model has no native destination observation field or AssistBrain journey/probe/obstruction/yard-commit state. Those remain explicit inputs/outputs rather than guessed.
- Outbox attachment removal and diagnostic logging are not available in this controller's current API.
- The deployment task is cancelled and phase-paused when the policy requests cancellation; a preserved safe proposed move does not cancel it.
- Blocked-site memory is pruned by expiry on review and consulted during expansion candidate selection.

## Validation

- Continuation 45 archive ZIP-tested before editing.
- Legacy extraction verifier rerun.
- Cargo test/format attempted but unavailable in this environment; no Rust compile or runtime success is claimed.
- No Legacy files, research root, frozen architecture or license terms modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 129.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
