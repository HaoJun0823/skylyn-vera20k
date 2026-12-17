# Continuation 38

## Direction correction

The primary objective is migration and reconstruction of autoplay-v4 behavior. This continuation therefore pauses further naval feature expansion and returns to the original AssistBrain module inventory. The source of this slice is `legacy/vera20k/src/sim/strategy/assist/frontier.rs`.

## Migrated behavior

Added `src/ra2/l0/frontier.rs` with the source module's pure strategic selection rules:

- Select a remote construction yard only when it is at least 22 Chebyshev cells from the first/home yard and a player-known ore cell is within 12 cells.
- Rank eligible yards by the number of refineries within 13 cells, then by stable cell order. Home refineries do not satisfy remote-base local service.
- Preserve the original outpost construction priority: first local resource destination (Refinery), then Power at 3,000 free credits, Weapons at 4,500, and Defense at 4,000.
- Require an affirmative `settled_site` input before recommending any construction; unsafe/unknown site status fails closed.
- Keep the result as a recommendation only; it does not submit production or create a task.

The original `frontier.rs` `remote_yard` and `needed` functions also include engine-facing `Census`, `Observation`, `ObjectType`, and `site_risk::YardSurvey` reads. Those adapters, the actual local building count, and production queue integration are explicitly not migrated in this continuation. `docs/MIGRATION.md` records this as a partial migration.

## Tests and checks

Five unit tests were added for known ore and distinct-yard requirements, per-base refinery counting, deterministic local-refinery ranking, legacy priority/cash thresholds, and fail-closed unsafe site handling. The legacy source tree was not modified.

Static inventory at packaging: 47 active Rust source files and 101 candidate `#[test]` functions across the active Rust tree (95 integration-test functions under `tests/` and 6 in-source unit-test functions). Counts are source inventory only. Rust compilation/test execution and native host/WASM integration remain unverified in this environment. No research-root, architecture, or license changes.

The existing `python3 tools/verify_extraction.py` check passed: all 472 legacy files matched their recorded SHA-256 hashes and lengths, and the Cargo manifest/import/command-boundary static checks passed. `cargo test --offline` and `cargo fmt --check` could not run because this environment denied execution of `cargo` (permission error). The legacy verification does not compile or test the new Rust code.
