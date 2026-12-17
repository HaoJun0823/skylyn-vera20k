# SkyLyn v1.0 — Continuation 71

## Batch objective

Migrate the ordered building plan in Legacy `sim/strategy/assist/plan.rs`: its 23 steps, gates, target counts, held-step behavior, and type-choice policy. Keep RuleSet, census, candidate enumeration, and native queue facts as adapter inputs.

## Changes

Added `src/ra2/l0/plan_policy.rs` and exported it from `src/ra2/l0/mod.rs`.

### Ordered plan and admission

- Copied the exact 23-step ordering, including distinct first/extra steps for Refineries, Repair, Aircraft, Weapons, and Barracks.
- Added explicit context for item admission, owned counts, economy state, combat replacement, strategic availability, funds, income, and dynamic investment targets.
- A held step is considered before wallet gates, matching Legacy's save-for-the-selected-step behavior. It still must be admitted, remain below target, pass the economy/size checks, and have a resolved candidate.
- Without a valid hold, the first admitted, open, under-target step with a resolved candidate wins.

### Gates and dynamic targets

- Migrated Always, served-harvester, free-cash, surplus, replacement-capacity, technology-force, and strategic-strike gates.
- Retained the opening thresholds: technology starts at 1,000 credits, the rich-start force threshold is 6,000, naval construction requires 6,000, and yard support requires 4,000.
- Surplus is 12,000 free credits or measured income of at least 2,400 per minute.
- Defense target is zero when the ore economy is down without alternate income; otherwise it is the base target plus one for each six local enemies, rounded up.
- Extra-capacity targets come from investment facts with a minimum of one. Support-superweapon capacity remains an unbounded plan target because its candidate selector only returns a distinct missing provider.
- When the economy is operational, extra Refinery/Barracks/Weapons/Repair/Aircraft capacity can bypass the ordinary surplus gate, as in Legacy.

### Candidate choice

- Core buildings reuse `build_candidates::available_core`, preserving preferred-list order followed by prerequisite-group order and native availability facts.
- A legal preferred Tech provider can precede the core fallback.
- Shipyards require at least two refineries and harvesters; Aircraft fallback uses native type-array order; role-based Purifier/IndustrialPlant/Cloning/SpySatellite/Repair/RobotControl fallback uses lowest cost then type ID.
- The adapter still projects the specialized preferred candidate for Defense, Support, and strategic facilities, and the rule-derived ordering for specialized facilities. It also supplies host-native CanBuild, producer, ownership, and availability facts. Native candidate enumeration and controller wiring are not part of this module.

## Candidate tests

Added eight source-level candidate tests for step order, held-step behavior, gate bypass, dynamic targets, technology/strategic thresholds, core fallback, naval/Aircraft selection, and cheapest legal role fallback. They were not executed.

## Validation status

- Active Rust source files: 61.
- Candidate `#[test]` functions: 237. This is a source count, not a passing-test count.
- Preserved Legacy files: 472.
- `tools/verify_extraction.py`: passed for all 472 recorded Legacy hashes/lengths and active-source dependency/import/command boundaries.
- Continuation 71 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compile, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

The policy module is not yet called by native AutoPlay. The adapter must calculate local enemy counts and investment targets from the live census, resolve specialized candidate preferences, submit the selected type to the native queue, and maintain the held step from accepted receipts. Full migration and runtime behavior remain incomplete.

## Next batch

Continue with the remaining `assist/build.rs` helpers and connect the migrated plan to native orchestration as the feature inventory permits. Defer optimization until coverage is complete.
