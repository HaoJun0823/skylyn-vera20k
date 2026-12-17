# SkyLyn v1.0 — Continuation 78

## Batch objective

Migrate four connected orchestration and observation families in one batch:
the persistent strategic objective, campaign commitment and preparation,
the opt-in intelligence shadow/coarse field, and bounded host profiling.
Preserve the distinction between deterministic policy state and native
RuleSet/Observation/command authority.

## New active modules

- `src/ra2/l0/strategy_policy.rs`
- `src/ra2/l0/campaign_policy.rs`
- `src/ra2/l0/intelligence_policy.rs`
- `src/ra2/l0/perf_policy.rs`

The four modules add 1,684 lines of policy, state, and bounded diagnostic code
and are exported through `src/ra2/l0/mod.rs`.

### Persistent strategic objective

The strategic director restores:

- RecoverYard, RecoverIncome, HoldBase, RebuildArmy, Muster, ExpandOre, and
  PressAttack commitments with a 300-frame ordinary-change hold.
- Explicit field-operation handling for yardless campaign or positively
  classified non-campaign starts, without turning them into a fabricated base
  loss.
- Economy recovery stability, post-raid quiet time, and current core-risk
  preemption.
- A 3,600-frame force history, 120-frame samples, 65-percent loss trigger,
  450-frame minimum recovery, 2,700-frame timeout, and a force-scaled
  three-quarter recovery target.
- Recovery, under-fire, and power emergency spending distinctions.
- Objective-specific building admission over the existing `BuildPlanItem`
  vocabulary.
- Known distant ore stock outside every yard/refinery apron and the rich-field
  exception that can fund expansion while a large army exists.

The host remains responsible for constructing census, economy, visible-raider,
core-risk, and known-ore inputs.

### Campaign discipline and preparation

The campaign module restores:

- Contest, Contain, Stockpile, Commit, and Refit phases.
- Mass/Quality production route selection from actual advanced availability
  and economic surplus.
- Commitment size scaling for observed operational defensive batteries and
  positive standoff capability, with a bounded 3,600-frame stockpile escape.
- Coherent-force measurement around the member closest to a remembered front,
  rather than treating an all-map roster count as one attack fist.
- Per-opponent last-seen, miner, and operational-defense memory with a bounded
  5,400-frame lifetime; fog silence remains absence of evidence.
- Immediate economy/raid emergency return to Contest, independent of the
  90-frame strategic sample cadence.
- A bounded 900-frame artillery preparation with 1,200-frame retry, current
  safe pressure, local two-to-one superiority, damage continuity, force
  retention, frozen rally, and three-to-five-gun cohort completion.

Native contact legality, `can_hurt`, safe-shot envelopes, target health,
fighter availability, front projection, and producer availability are explicit
host facts.

### Intelligence shadow and coarse field

The intelligence module restores the diagnostic-only adapter boundary:

- Rule-identity and clock-rewind reset, 150-frame sampling, 300-frame field
  cadence, rotating own-actor cursor, and bounded proposal/standing-attack pair
  selection.
- Ineligible, Unresolved, NoOutput, Slow, and Effective direct-fire assessment
  without converting unknown effects into weak direct fire.
- Four build-quote and 32 pair limits.
- A maximum-4,096-tile adaptive coarse layout and rectangle-difference field.
- Friendly, own-asset, ground, air, surface, control, unresolved, and
  hostile-asset source channels.
- 2,048-source and 64-weapon-slot ceilings, occupied-reach fallback, complex
  weapon-mode uncertainty, and unresolved handling for missing projectile or
  special-effect facts.
- Visible/explored/unknown confidence at sampled tile centres.
- Sanitization of host-witnessed adjacent region edges under the 32,768-probe
  ceiling; missing edges remain unknown.

The module consumes current legal intelligence contacts only. Its field counts
potential sources, not DPS, survival, safety, or route permission.

### Bounded performance accounting

The performance module restores:

- Seven named host phases with explicit monotonic timestamps.
- Disabled profiling that never invokes the host clock callback.
- Ten latency buckets plus overflow and a p95 upper-bound calculation.
- Saturating aggregation for ten memo families, shot projection, perimeter,
  spatial range, and route memo work counters.
- Mean/peak/phase latency plus orders and intents in a 600-sample snapshot,
  followed by a complete meter reset.

These counters are reporting data only and cannot change a policy cadence or
native command.

## Candidate tests

No test code was added or executed. The 243 candidate `#[test]` functions
remain a source count, not a passing-test count.

## Validation status

- Active Rust source files: 80.
- Candidate `#[test]` functions: 243.
- Preserved Legacy files: 472.
- Assist inventory entries: 66; 25 remain explicitly unreviewed.
- Legacy SHA-256/length, migration JSON, dependency/import, and command-boundary
  checks: passed.
- Continuation 78 ZIP integrity and all archived Legacy hashes: checked after
  packaging.
- Rust compilation, test execution, formatting, WASM loading, native
  Controller integration, and gameplay: not verified.

## Remaining integration boundary

All four additions are L0 policy/state or diagnostics. RuleSet/Observation
conversion, native identity and health facts, field graph witnesses, knowledge
compilation, clock/counter collection, Controller scheduling, command
submission, and receipts remain adapter or Controller work. Inventory status
therefore remains partial algorithm connection rather than complete runtime
migration.

## Next batch

Continue with the larger remaining tactical orchestration families, prioritizing
advance/composition/safety/orders and their shared positive-evidence boundaries
before the final Assist inventory audit.
