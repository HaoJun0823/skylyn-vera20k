# Host adapters

The first host is `vera20k-copilot` at the SDK revision
`83628381d659f7b490ebba450504f7770864b642`. It has an explicit one-unit
movement probe only. The original game AI is not included in the executable.

- Public SDK: https://github.com/YuriPlanet/wasm-sdk/tree/83628381d659f7b490ebba450504f7770864b642
- Source reviewed for signatures: `rust/vera20k-sdk/src/{client,lib,props}.rs`,
  `examples/rust/autoplay-copilot/src/lib.rs`, and the example target config.
- Engine comparison: https://github.com/YuriPlanet/vera20k/tree/35750c844befec0d82f1c53de1a91a4eca331eab
- Use separate build/validation for Bot. This package must not import `vera:sim`
  write operations. No Bot entry is claimed yet.

Run `cargo test` at the project root first. Then from this directory:

```bash
cd vera20k-copilot
rustup target add wasm32-unknown-unknown
cargo build --release
```

First build needs access to the SDK and creates a lockfile; commit it after
verification and use `--locked` for subsequent builds. The alpha guest uses
Rust std with SDK default panic-handler disabled; **actual host import list,
memory, and Wasm feature acceptance have not been tested**. Inspect the output
and run the upstream client loader before installing.

Expected artifact path: `target/wasm32-unknown-unknown/release/skylyn_ra2_copilot.wasm`
(relative to `vera20k-copilot`, unless Cargo target-dir is overridden).
Do not treat this expected path as a generated artifact.

See the root README and Astra report §3/§10 for smoke tests. Only use in
an offline/explicitly authorized environment.
