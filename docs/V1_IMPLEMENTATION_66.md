# SkyLyn v1.0 — Continuation 66

## Batch objective

Migrate the building deployment, wall planning, defensive-site selection, and safe-position rules from Legacy `sim/strategy/assist/build.rs`, `walls.rs`, and `fortifications.rs` into the active pure RA2 policy layer. Preserve the existing v1.0 layering and leave the Legacy source snapshot unchanged.

## Changes

### Wall planning and queue policy

Added `src/ra2/l0/walls.rs` and exported it from `l0/mod.rs`.

Migrated the reusable rules for:

- `ProtectWithWall` eligibility, foundation perimeter/ring geometry, and the enemy-facing gate cell.
- Primary-base wall outline construction, anchored to the first protected building and excluding remote captures.
- Deferring site reservations until the first own wall segment exists.
- Native wall-autofill gap calculation and deterministic next-segment selection.
- Skipping occupied/illegal cells, unloading lanes, and any segment that would create unreviewed autofill.
- Outward evacuation-post selection for units standing on the planned ring.
- Basic wall queue admission and the infiltration-specific safe-wall budget/queue gates.

The host still supplies wall ownership, building footprints, terrain, occupants, refinery lanes, native placement admission and current queue/credit facts.

### Completed-building deployment policy

Extended `src/ra2/l0/placement.rs` with:

- Core and service-plot distance predicates, including the safe secondary-yard rule.
- Purpose-specific site admission for protected core structures, service structures, anchored asset defenses, and fortifications.
- Safe deployment selection that then uses the existing native legality, exit-preservation, ore, spacing, sector and openness ranking.
- Blocker disposition for placing, waiting, moving only AI-controlled owned units, or advancing to another site. Wall products never fall back to an arbitrary plot.

This is the pure decision layer for Legacy `build.rs::place_finished`. Native placement execution and production receipts remain owned by the host.

### Defensive buildings and useful fortifications

Extended `src/ra2/l0/defense.rs` with:

- The specialized anti-air/anti-ground selector used when a specific weapon class is required.
- Legacy remote/public asset priority and bounded site selection: at most six assets and three defense types per asset, with safe revealed plots and a shared-wallet reserve.

Added `src/ra2/l0/fortification.rs` for the `fortifications.rs::construction_need` selector:

- Requires a visible threat, an enabled force domain, a yard, spare mobile defenders, and no recovery/blackout gate.
- Requires a real compatible occupant and a useful, safe site supplied by the host.
- Reuses nearby installed defenses and ranks coverage, cost, personnel distance, and type ID in Legacy order.

These policies do not create occupants or issue orders. Native capture, entry, deployment, and weapon behavior remain authoritative.

## Candidate tests

Added 18 candidate unit tests across wall geometry/queueing, deployment-site admission and blocker handling, asset-defense selection, and fortification construction. Tests were not executed.

## Validation status

- Active Rust source files: 57.
- Candidate `#[test]` functions: 229.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, Cargo boundary, and active import/command static checks: passed.
- All 472 Legacy entries in the supplied Continuation 65 archive match the recorded manifest SHA-256 and lengths.
- Continuation 66 source ZIP integrity and all 472 archived Legacy hashes: passed.
- Rust compile, test execution, formatting, WASM loading, and gameplay: not verified.

## Remaining integration boundary

The new policies are available from `src/ra2/l0`, but the native AutoPlay orchestrator is preserved under `legacy/` and is not rewritten in this batch. The WASM adapter must project current RuleSet/Observation facts, call these policies, then reconcile native intents and receipts. No live-game behavior is claimed.

## Next batch

Continuation 67 will migrate the technology-tree and research-wait family: declared and automatic tech gates, role-specific tech exclusions, research producer/power checks, wait refresh, and proactive research selection. The larger migration continues beyond `build.rs`; integration and optimization remain after feature coverage.
