# R12 integration candidate — NOT a verified release
Base e7643c48dd9b3525cacda79d010bfbba56d69f99 plus R02–R11 overlays and R12.
No .git history or target artifacts. SDK remains pinned; not vendored.
R12 source changes: transactional optional tactical authority; reject invalid
frames before same-tick fast path; require valid lease for delivery credit.
These are source-level changes, not compiled fixes. No comprehensive proof.
Python 25 tests passed after correcting parser escaping; old 120 logs replayed:
78 defeat, 29 launch/runtime failures, 12 wall timeout, 1 bot evidence failure.
Cargo preflight returned 2 (missing cargo); zero Rust/WASM/game tests executed.

## Local verification
Install Rust supporting edition 2024 and wasm32-unknown-unknown target.
From repository root:
    rustup target add wasm32-unknown-unknown
    python tools/round12_verify.py
    cd tools
    python -m unittest test_round02_gate test_round12_bench test_native_smoke
    cd ..
Resolve any compile failures before running games. Do not change SDK pin silently.

## Paired diagnostic
Use one sim-bench binary and retail assets. Provide a reference WASM built for
the same ABI (e.g. original pre-migration WASM). Native v4 is NOT interchangeable
with a WASM reference. The runner cannot establish native v4 equivalence.
    python tools/round12_bench.py --engine PATH --assets PATH --candidate PATH --reference PATH --out results120
Add --execute to actually run; default prints candidate commands only.
Repeat with --suite heldout30 --out results30. 120+30 pairs = 300 games.
30 new seeds sampled from existing map/country configurations; not unseen maps.
Two-computer setup needs a third local seat; unsupported maps remain failures.
No silent map/seat replacement. Same engine/seed/flags do not prove identical
initial state; independently capture starting objects, cash, teams, spawn and
asset/rule hashes. Runner hashes binaries and logs, not retail assets.
No aggregate parity gate implemented; compare paired results manually.
Do not treat unresolved or failed cases as defeats or drop them.
R12 release blocked until Rust/WASM builds, native tests, fair seating, budget,
authority and outcome evidence pass. Specialist execution, slave relocation,
remote expansion, defense production, repair/capture/transport, orphan fence
recovery, >512 own entities and fine-grained Copilot handoff remain incomplete.
