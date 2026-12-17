# SkyLyn v1.0 — Continuation 47

## Objective

Continue the autoplay-v4 MCV lifecycle migration by connecting a maker review decision to actual L2 task ownership and creating a fresh autonomous travel task for a validated escape destination.

## Changes

### 1. Review now cancels tracked maker travel

When `MakerReviewDecision.cancel_tracked_task` is true, Controller:
- Removes the maker's active Deployment record.
- Cancels its deployment task.
- Finds and cancels open Forces-domain `Goal::Reach` tasks owned by that maker.

This closes a gap in Continuation 46 where only tasks present in the Deployment map were cancelled. The policy decision does not cancel unrelated domains or unrelated actors.

### 2. Safe escape task application

Added `Controller::apply_maker_escape`.

- It accepts the review decision and an adapter-provided coordinate-to-native-CellKey map.
- It only accepts a `MakerGoal::Move` replacement.
- It requires an explicit native cell mapping; missing mappings fail closed with `PlanError::NoCandidate`.
- It creates a new `Goal::Reach` task for the maker with a bounded 180-tick no-progress limit.
- It does not synthesize a Stop command or fabricate native coordinates. Stop/order replacement remains the host adapter's responsibility.

### 3. Task ownership and autonomy

The escape is submitted as an ordinary L1 travel intent. L2 owns the actor lease and L3 retains local route autonomy. No direct native command bypasses Gateway.

## Remaining limitations

- No actual host adapter exists in this extraction to populate `native_cells` or apply native Stop/Move commands.
- Native destination observation and Outbox attachment cleanup remain unavailable.
- Review facts are still supplied by the caller; the controller does not yet build them from native Observation/RuleSet/Census.
- Retry, blocked-site memory and deployment review are controller-integrated, but the complete original AssistBrain MCV state machine is not yet restored.
- No live game or WASM execution is claimed.

## Validation

Continuation 46 archive was ZIP-tested before editing. The 472-file Legacy verifier is rerun. Rust compile/test/format are attempted; unavailable toolchain is documented. No Legacy source, research root, frozen architecture, or license terms are modified.

## Inventory at packaging

- Active Rust source files: 49.
- Candidate `#[test]` functions across active Rust source and `tests/`: 129.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values and Cargo manifest/import/command-boundary static checks passed. The verifier does not parse/compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` could not run because execution of `cargo` was denied. No compile, test, WASM or gameplay success is claimed.
