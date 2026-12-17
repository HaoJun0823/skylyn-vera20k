# SkyLyn v1.0 — Continuation 77

## Batch objective

Migrate four connected strategic-reading families in one large batch: capability-driven combat doctrine, the shared terrain/front reading, the low-frequency strategic board, and reconnaissance site/sector/mission state. Preserve the rule that remembered information creates coordinate observation work, never authorization to click or attack a hidden entity.

## New active modules

- `src/ra2/l0/doctrine_policy.rs`
- `src/ra2/l0/terrain_policy.rs`
- `src/ra2/l0/strategic_board_policy.rs`
- `src/ra2/l0/recon_policy.rs`

The four modules add 1,601 lines of deterministic policy and state code and are exported through `src/ra2/l0/mod.rs`.

### Combat doctrine

The doctrine module restores session-derived theater profiles without country, map-name, or retail type-ID branches. It includes:

- Duel, multi-opponent, mass-opponent, campaign, and no-hostile profiles.
- Optional factory-capacity reserves, new-front quotas, and bounded superweapon unit loans that preserve a ground reserve.
- Capability/weapon-driven Line, Scout, Parasite, BombPlanter, Disposable, Radiation, Marksman, TankHunter, and Controller duties.
- Live Gunner classification from its one active passenger weapon rather than all chassis records.
- Line-army-dependent specialist production ceilings.
- Valuable-target and friendly-blast-area requirements for expendable units.
- Native suicide/death/Ivan splash radius and radiation-deploy safety projections.
- Semantic specialist target permission after native engage/can-hurt admission.
- A modest armour-interaction preference penalty for ordinary line weapons.

Rule parsing, active Gunner weapon resolution, target armour interaction, and current visible friendly positions remain host projections.

### Shared terrain and front

`Space` provides one visible-information reading of held, safe, contested, and enemy ground. Enemy-building ground is evaluated before visible mobile contest, which is evaluated before the house's own building apron.

`Front` preserves the nearest visible enemy-building endpoint, front length, and midpoint test used to prevent expansion into the enemy half. Expansion cells are generated in deterministic bounded rings, clipped to the map extent, filtered by buildable ground and existing held territory, then ranked nearest home first.

### Strategic board

The strategic board migrates:

- Hold/Take/Contest/Contain/Bypass/Raid/Scout regional labels from coarse field channels, tile knowledge, and known ore.
- A 30-frame core alarm restricted to a sole yard, refinery, or ground factory and a current compatible attack relationship.
- Continuous 300-frame board samples and a 900-frame no-front stall requirement with a real idle surplus.
- Bounded shore-target fallback after positive absence of a ground witness, never as proof that a sea route is safe.
- Capital/region/ore/home-distance ranking, rotating target windows, and full consumer-time revalidation.

The field builder, native reach witnesses, ground-route proof, and naval feasibility adapter remain outside the pure board.

### Reconnaissance director

Recon now includes the main Legacy policy and state boundaries:

- Strategic-interest classification for yards, factories, power, logistics, technology, ordinary buildings, and mobile combat reports.
- Static-site memory that survives darkness and is removed only by ownership or current visible contradiction.
- Mobile-report expiry only after a complete coverage horizon unless an observation owner still needs it.
- Four-cell sector representatives, 120-frame visibility sampling, and 1,800-frame revisit aging.
- Hard 18-cell mission separation so one corner cannot consume every observer.
- Route/threat/blocked-cell admission for ground and native-zone movement.
- Revisit, map-asset, and frontier objective ranking with deterministic ties and rotating bounded tails.
- Actor-local mission progress, 900-frame stalls, failed-cell cooldowns, retired-walk cleanup, and specialist-owner revocation.
- Scout-first dispatch, bounded borrowing of conventional combatants, 12-candidate/4-assignment work limits, and 120-frame assignment cadence.

Recon assignments contain only destination coordinates. Native visibility, reachability, safe-leg checks, active contact, Tracker cleanup, Stop/Move admission, and command receipts remain host-owned.

## Candidate tests

No test code was added or executed. The 243 candidate `#[test]` functions remain a source count, not a passing-test count.

## Validation status

- Active Rust source files: 76.
- Candidate `#[test]` functions: 243.
- Preserved Legacy files: 472.
- Assist inventory entries: 66; 29 remain explicitly unreviewed.
- Legacy SHA-256/length, migration JSON, dependency/import, and command-boundary checks: passed.
- Continuation 77 ZIP integrity and all archived Legacy hashes: checked after packaging.
- Rust compilation, test execution, formatting, WASM loading, native Controller integration, and gameplay: not verified.

## Remaining integration boundary

All four additions are L0 policy/state kernels. RuleSet/Observation conversion, spatial-field construction, native pathing and safety queries, Tracker/Outbox ownership, command submission, and receipt reconciliation remain adapter or Controller work. Their inventory status is therefore partial algorithm connection, not complete runtime migration.

## Next batch

Continue with the remaining strategic orchestration families, prioritizing `strategy.rs`, `campaign.rs`, and the intelligence/performance observation adapter before moving into the larger advance, composition, safety, and orders groups.
