# SkyLyn v1.0 — Continuation 68

## Batch objective

Continue the `assist/build.rs` migration with two connected areas: strategic milestone/superweapon selection and the first-refinery recovery reserve. Preserve the Legacy source snapshot and keep native observations and actions in the host.

## Changes

### Strategic building decisions

Extended `src/ra2/l0/strategic_buildings.rs` with:

- The immediate-surplus Spy Satellite gate: unique, native available, producer facts resolved, no active research bank, no power/site block, and at least 700 credits beyond its price after quality reserve.
- Strategic funding after quality and harvester reserves, with only a one-positive-income-period shortfall allowed.
- The funded milestone gate: no field operation, attack, recovery, mobilization, blackout, power shortage, busy/proposed building line, or local air emergency; requires a yard, refinery, two harvesters, six available ground fighters, and two healthy ground hulls.
- Purifier-first milestone choice, followed by the best funded base-damaging strategic facility; a needed generator becomes the first requested type while the objective remains attached.
- Proactive strike/support facility ranking that retains a held target, then prioritizes damaging facilities, missing powers, cost, and stable type ID.

The host supplies native legality, producer, cooldown/site retry, director permission, candidate costs, power gap/generator, purifier valuation, and reserve facts. It applies bank/reserve changes only after observing the actual production outbox.

### Economy recovery reserve

Extended `src/ra2/l0/economy.rs` with:

- A conservative proof that a first refinery price cannot be funded from credits, measured income, active ore/miner/cash sources, Ares income, pending products, or relevant queue tails.
- The first-refinery hold decision, including long exhausted site searches, queued requests, paid/ready bays, in-progress bays, an unfundable minimum bay, and a partial reserve when an unrelated ready building blocks the yard.

The adapter still interprets live entities, rule categories, pending intents, queue tails, site jobs, and native production status.

## Candidate tests

No tests were added or executed in this batch. The existing candidate test-function count remains a source count, not a passing-test count.

## Validation status

- Active Rust source files: 58.
- Candidate `#[test]` functions: 229.
- Preserved Legacy files: 472.
- Legacy SHA-256/length, Cargo boundary, and active import/command static checks: passed.
- Continuation 68 ZIP integrity and all 472 archived Legacy hashes: passed after packaging.
- Rust compile, test execution, formatting, WASM loading, and gameplay: not verified.

## Remaining integration boundary

These policies are not called by the native AutoPlay controller in this batch. Native rules projection, order submission, production receipts, and bank/yard-reserve mutation remain with the host. No live-game behavior is claimed.

## Next batch

Continue with uncovered `assist/build.rs` structure-production ordering and second-base/expansion decisions, then broaden to remaining Legacy strategy files. Defer integration and optimization until feature coverage is complete.
