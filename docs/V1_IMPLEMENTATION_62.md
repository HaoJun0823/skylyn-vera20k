# SkyLyn v1.0 — Continuation 62

## Objective

Continue the Legacy `assist/build.rs` migration by completing the defensive-building policy order beyond the urgent AA branch, and moving two economic reserve functions into the economic kernel.

## 1. Complete defense selection policy

File: `src/ra2/l0/defense.rs`.

Added:
- `DefensePolicyCandidate`
- `DefensePolicyContext`
- `defense_building_choice(base_candidates, class_candidates, context)`

The decision order mirrors Legacy `defense_building`:

1. **Urgent/preventive anti-air**: enemy air pressure, or the two-refinery/two-defense/no-AA preventive baseline; enforce `anti_air_towers * ANTI_AIR_SHARE <= ring`; prefer dual-purpose AA/AG, then cost.
2. **Country-exclusive fortification**: requires at least one refinery and harvester, ring >= 2, a known country, and a country-special base defense. Limit one per three ring defenses (minimum one); rank by range then cost.
3. **General defensive ring**: candidates must have positive range and either AG or (only under enemy air pressure) AA. Rank dual-purpose first, then AG, then range, then lower cost.

The API accepts separate `base_candidates` and `class_candidates`. This is important: ordinary defense choices come from the side-wide `[AI] BaseDefenses` list (or its weapon-bearing fallback), while country-exclusive fortifications are discovered from the house's class-eligible building types and may not appear in that shared list.

The host still resolves the two native candidate sets, country-special classification, ownership/buildability, armament, cost, census and enemy-air evidence. The kernel does not invent a build command.

## 2. Economic reserve migration

File: `src/ra2/l0/economy.rs`.

Added:
- `foundation_reserve(truck, armour, urgent)`: urgent reserve is truck + armour; normal reserve is 2 * truck + 3 * armour; arithmetic saturates.
- `harvester_reserve(served, candidates)`: zero if current harvester demand is served; otherwise reserve the first resource-gatherer candidate with an available producer, clamped to non-negative cost.

These are pure policy helpers. Native census, producer and current price remain host inputs.

## 3. Tests

Added six candidate tests:
- full defense order prioritizes AA, then country-exclusive fortification, then general ring defense;
- country-exclusive candidates may be separate from the side-wide defense list;
- AA-only structures are not chosen for a ground ring without air pressure;
- foundation urgent/normal reserve arithmetic and overflow saturation;
- harvester reserve first-eligible selection;
- zero reserve when served or when the selected cost is negative.

## 4. Validation and limits

- Continuation 61 archive ZIP-tested before editing.
- 472-file Legacy SHA-256/length and static Cargo/import/command-boundary verifier rerun.
- Cargo compile/test/format and WASM loading remain unverified because the environment denies launching Cargo.
- No Legacy source, research root, frozen architecture, or license terms modified.

This is a policy-kernel migration, not yet native end-to-end integration with `build_next`, production queue receipts, or live Census/RuleSet adapters.

## Packaging inventory

- Active Rust source files: 52.
- Candidate `#[test]` functions across active Rust source and `tests/`: 185.
- Preserved Legacy files: 472.

`python3 tools/verify_extraction.py` exited 0: all 472 Legacy files match recorded SHA-256/length values, and static Cargo manifest/import/command-boundary checks pass. This does not compile Rust or execute tests. `cargo test --offline` and `cargo fmt --check` were denied by the environment. No compile, test, WASM or gameplay success is claimed.
