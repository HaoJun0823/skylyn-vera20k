# SkyLyn Round 02 — partial runtime foundation
Base: skylyn-vera20k-full-20261218-050842.zip
Apply from repository root: git apply --check skylyn-round02.patch && git apply skylyn-round02.patch
Alternatively overlay the changed files from this ZIP. Do not apply both.
Python: cd tools; python -m unittest -v test_round02_gate
Rust: cargo test --test snapshot_v2; cargo test --test gateway_attempt_v2
Build adapters using repository's existing build instructions.
Diagnostic gate: python tools/round02_gate.py BATCH.zip --seeds 20000 20753 20824 20893 20342 20591
Gate requires exact seed set, one logged WASM hash, no invalid outcomes; does not establish fair pairing.
Barrel/Deadman seat configuration remains unresolved; do not silently substitute maps.
Budget changes guard direct buildability/placeability finds using existing read_page reserve, and guard miner census.
No host budget changes. Low budget can defer useful actions; Gateway currently represents sink false as rejection.
Python tests passed (5); original 120 batch correctly rejected. Rust compilation and game runs not performed.
