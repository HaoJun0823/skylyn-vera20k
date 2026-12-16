# Alpha 01 validation record

## Executed

`python3 tools/verify_extraction.py --original-zip vera20k-autoplay-v4-cd3087b954.zip`

```text
PASS: 472 legacy files match recorded SHA-256 and lengths
PASS: archived bytes match original ZIP for every selected path
PASS: Cargo manifests and active-source import/command boundary
NOTE: Rust compile, tests, WASM loading and gameplay are not covered by this check.
```

Exit code: 0. The extracted legacy subset contains 472 files,
13,165,652 bytes. The original ZIP was read only.
The manifest records the actual paths and individual hashes, not a simulated
functional-coverage metric.

Active Rust source files: 13 (core/domain plus guest).
Candidate Rust tests: 15. These counts are static inventory only.

## Not executed

- Rust compilation, rustfmt and the 15 Rust tests: no cargo/rustc available.
- Building or loading the guest, checking its actual imports and target
  features, running upstream client-loader tests, all game probes, replays and
  actual RA2 fixtures: unavailable in this environment.
- The old Python tests reported by Astra belong to its separate evaluation;
  they were not rerun here and do not validate this new project.
- No performance claims. No strategy parity or MOD/game portability claims.
- No verified Bot module or MCV capture/extraction implementation.

## First local check

Run `cargo test --offline` in the project root and resolve compile/test issues.
Then build the guest separately as documented in `adapters/README.md`.
Before using the module, validate the WASM imports and engine loader;
verify the one-unit authorization/movement probe in a controlled offline map.
If any native SDK call is unsupported, record it and keep the feature disabled
until a real equivalent is found. See Astra's review for the remaining P0 probes.
