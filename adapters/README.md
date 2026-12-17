# Host adapters

- `vera20k-bot` builds `skylyn_bot.wasm` for a computer seat. It reads `SeatHouse` and `ControlDomains` and sends player-equivalent orders through the shared Runtime and Gateway.
- `vera20k-copilot` builds `skylyn_ra2_copilot.wasm` for the client. Automation requires the room setting and delegated control.
- `shared` holds the observation and native command integration. `vera20k-native` contains the historical native movement smoke adapter.

Both WASM adapters lock SDK `83628381d659f7b490ebba450504f7770864b642`. In each adapter directory run `cargo build --release --locked`. Find artifacts under `target/wasm32-unknown-unknown/release/` in that directory. Follow [TEST_AGENT.md](../TEST_AGENT.md) for native loading, Copilot simulation and replay verification.
