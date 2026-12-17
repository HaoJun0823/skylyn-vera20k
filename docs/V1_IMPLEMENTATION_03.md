# SkyLyn v1.0 · implementation continuation 03

## Scope

Base: `SkyLyn_V1_Continuation02_Source.zip` (actual archive from the previous continuation).
Keep the research repository and frozen v1.0 architecture unchanged.
All modifications are inside the VERA20K implementation. Historical source,
match records and the original GPL-3.0-only LICENSE remain intact.

## Active implementation changes

| Responsibility | Active code | What has changed |
|---|---|---|
| L0 | `ra2/l0/finance.rs` | Legacy IncomeMeter, Budget, cash reserve, investment horizon and projected power arithmetic; frame-stamped native wallet/commitment evidence. |
| L0 | `ra2/l0/roles.rs` | Partial adaptation of original `unit_role.rs::is_army`, interpreted economic roles, direct fire comparison using current known alternatives. No fixed unit names or assumed Verses. |
| L0 | `ra2/l0/ore.rs`, `ra2/l0/mining.rs` | Original ore patch aggregation, richness/distance ranking and mining field score. |
| L1 | `ra2/economy.rs`, `Controller::economic_step` | Explicit policy review selects a concrete product, price ceiling, residual-wallet constraint, priority and legal factory set. Orders restore power/refining/mining, open production or reinforce/expand as current interpreted facts permit. |
| L2 | `ra2/production.rs` | Shared financial commitment ledger across independent native production lines; outstanding attempts retain quoted cost until correlated settlement or positive native accounting evidence. |
| L3 | `ra2/mining.rs`, `ra2/actor.rs` | Harvest ongoing task, fixed refinery and haul limit, individual choice of valid mineral field and delivery, actual cargo/approach/delivery progress. |
| L4 | `ra2/l4.rs`, `ra2/controller.rs` | Translate and revalidate CollectOre/DeliverOre through the existing gateway; no unsupported native SDK calls added. |

## Migration fidelity and design decisions

- Ported from `assist/plan.rs`: measured income window, current wallet
  minus outstanding commitments, same-frame shared budget, power-reserve
  formulas. Counter resets/gaps/stale observations are explicit.
- Ported from `assist/economy.rs`: positive measured-income reserve,
  affordable saving estimate and discretionary floor. The 700-credit
  fallback comes from legacy MIN_RESERVE_CREDITS. The standalone income
  meter and investment helper functions are available to a host/knowledge
  provider; the new L1 review consumes supplied observed income rather than
  inventing it. Full investment-bank behavior is not yet migrated.
- Ported from `assist/ore.rs` and `assist/orders/mining.rs`: observed
  8-cell ore patches, representative real ore cell, richness/haul score,
  congestion penalty and retention of a valid native field. Patch queries
  are reusable; current individual mining uses the actual `ore_rank` and
  per-actor legal field candidates. Fog-memory scanning and old raid
  district persistence are still pending.
- `legacy/vera20k/src/rules/unit_role.rs`: the original army membership
  rule (armed, non-tool, native carrier seat threshold/open-topped exception,
  not spawned or yard maker) was adapted to tri-state facts. Direct output
  is the best known alternative, not the sum. A known modeled direct
  output may be used even when a separate special mechanism is unknown.
  The original complete normalized seven-role table and complete rule
  adapter have NOT been migrated.
- Economic policy is a first partial L1 implementation, not the full old
  build/composition planner. Its infantry/ground-combat targets are supplied
  by the caller. It considers one order per review and does not autonomously
  pile new strategic orders on an unresolved manual or autonomous order,
  including paused orders. This conservative serial policy is a local
  implementation choice, not a v1.0 requirement. It can wait on an
  unavailable higher-priority demand; alternate economic policy and
  full dynamic army composition remain work. The application must
  explicitly call `economic_step`; the current guest does not enable it.
- L1 chooses a concrete product and delegates a known factory set.
  Its quote ceiling and residual-wallet constraint are checked again by L2
  at dispatch; no use of forecast income as spendable money. The residual
  wallet constraint is a per-order admission condition, not a global
  investment lease that excludes every other explicitly authorized order.
- Every outstanding attempt retains its original full cost until the
  actual delivery/no-effect receipt arrives, or a CURRENT host snapshot
  positively accounts for its entire remaining financial liability in
  the native wallet/commitment data. Conservative double-counting is
  possible when native correlation is absent; this is intentional, and
  may delay other purchases. Unknown finance blocks new production; prior
  fixture tests now supply explicit synthetic financial observations.
- Refinery access, native harvest/return support, route safety and ore
  existence require current positive facts. A depleted/stale ore cell
  is not a guessed destination. Native unloading/other service cannot
  be interrupted by unrelated force tasks while service evidence is known
  or stale. The real host must independently enforce current service
  and authorization gates. A cargo decrease is not proof of payment;
  an actual correlated delivery counter is separate. Ongoing mining
  does not falsely complete after one trip; it pauses on lack of progress
  or time budget and requires explicit authorized recovery.
- Construction recommendations require positive support for complete
  placed-structure delivery. A ready sidebar object cannot count as a
  placed structure. The actual multi-stage construction/placement,
  obstruction clearing, repair and MCV conversion coordinators have
  NOT been implemented here. Neither `PlacedStructure` nor `delivery_supported`
  is a claim about the actual VERA20K guest.

## Host boundary and remaining work

The pinned upstream SDK revision is
`83628381d659f7b490ebba450504f7770864b642`. Its source was not included in
this archive, and the attempted public revision lookup was inaccessible.
Do not invent a native function or receipt. The original real Copilot
writer still only maps native Move; new actions are exercised only by
candidate Rust fixtures. No new guest or Bot binary is delivered.

Need verified native production/placement/receipt/finance/harvesting and
identity interfaces, complete economy/build/composition strategy, complex
transport/capture/MCV task lifecycle, advanced support and naval/special
mechanisms, and Bot host. The original 66-file AssistBrain inventory is
partial, not a progress percentage. Full feature parity and v1.0
conformance remain untested.

## Candidate regression coverage (not executed)

- Cross-line same-wallet contention, cancellation retaining uncertain
  financial liability, explicit native-accounted cost, stale wallet/quote,
  price ceiling and residual cash requirement.
- Income-counter reset and stale rate, ore patch real representatives,
  actual role effects/unknowns, best alternative weapon output, L1 choice
  of actual known miner, no duplicate strategy review and unsupported
  placement.
- Individual harvest/return/unload flow, native service protection,
  stale ore/observation and revoked authority, destination changes
  without physical progress.
- Prior Continuation 02 tests retained (some production fixtures updated to
  explicitly supply native finance and the new order spending constraints).

Compile using a Rust 2024 toolchain and run `cargo test --offline` after
migration is ready for local validation. The environment here has no
cargo/rustc/rustfmt and has not executed any candidate Rust test.

## Executed static verification

- All 472 original legacy manifest entries match recorded byte lengths and SHA-256.
- All 2938 legacy/data files are byte-identical to Continuation 02; no previously archived files were deleted.
- Original LICENSE unchanged; repository Cargo/import/command boundary verifier passed.
- Declared active Rust module paths and migration inventory references exist.
- 12 existing files modified; 8 files added.
- 29 active Rust source files and 52 candidate Rust tests (12 new tests).
- Rust compiler, Rust test execution, native WASM build and gameplay: UNTESTED.
