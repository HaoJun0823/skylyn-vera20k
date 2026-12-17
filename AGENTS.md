# SkyLyn VERA20K agent guide

Start with [docs/README.md](docs/README.md), [REBUILD_STATUS.md](REBUILD_STATUS.md), and [TEST_AGENT.md](TEST_AGENT.md). The architecture specification is in the parent [SkyLyn research repository](https://github.com/HaoJun0823/skylyn). Historical iteration documents and the phase two handoff describe earlier evidence. Check the current source and test logs before relying on a historical claim.

## Development

- Check Git status and existing changes before editing. Preserve user work and keep generated output in the ignored target or dist directories.
- Keep core independent of the engine and SDK. Use L0 for interpretation, L1 for strategy, L2 for tasks and resource ownership, L3 for entity decisions, and L4 for command admission. Bot and Copilot share the current Runtime and Gateway. Keep native reads and writes in the adapters. Respect seat, delegation, visibility and budget.
- Treat absence from an incomplete page as unknown. Carry entity incarnation through task claims. Record submission, receipt hints, observed effects and task completion separately. Serialize irreversible actions whose effects remain uncertain.
- Consult the pinned reference in legacy/vera20k for v4 behavior and feedback. Preserve upstream notices and verify the archive manifest after extending it. Build and run the engine from a separate full checkout.
- Run focused tests during development and the relevant build and smoke gates before handing off a change. Use the separate test handoff for long runs, statistics and video. Record S0 source evidence, S1 runtime integration, S2 native effects and S3 controlled parity evidence in MIGRATION_MATRIX.md. Mark unrun cases Not Run.
- Record build revisions, settings, seeds, inputs and failures. Keep installed game assets, credentials, private machine configuration and raw generated output out of commits. Use a separate upstream checkout for engine changes.
