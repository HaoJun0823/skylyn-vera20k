# SkyLyn v1.0 — Continuation 79

## Basis and objective

This is an incremental source delivery based on the supplied Continuation 78
snapshot, not a rewrite of the original AutoPlay runtime. The frozen SkyLyn
v1.0 architecture in the separately supplied research repository was used as
the authority boundary. This batch begins the tactical families named in
Continuation 78's next-batch plan. The research repository and the upstream
VERA20K repository were not modified.

## Active changes

| Area | Source | Implementation |
|---|---|---|
| Rule-grounded assault | `src/ra2/l0/assault_policy.rs` | Current exact-cohort forecast with normal, decisive battery and decisive controller modes; geometric cohort prefixes; 48 leader probes / 512 members / 2048 threat sources; per-source worst-pair output and volley, 65% friendly output, splash/overlap allowances, response-window and monetary-loss limits. |
| Advance / fire support | `src/ra2/l0/advance_policy.rs` | Median anchor; finite armour assembly and scarce-opening rules; retry references, net original-member feedback, rotation, sidestep/deadline limits, observed blackout transition, bounded front stall, nearby screen geometry and rear-post candidates. |
| Safety | `src/ra2/l0/safety_policy.rs` | Whole native route prefix review reusing existing square/circle geometry, present-fire veto, full footprint/sensor survey, conservative fixed-contact retirement, escape/lateral exposure, ranked recovery thresholds and counter finish window. |
| Composition | `src/ra2/composition.rs` | Specialist stock/airship/signature ratios, experience-feedback score, L1 cross-region idle-mass confirmation and bounded 1800-frame new-ground funding yield plus compulsory rest. |
| Orders | `src/ra2/l0/orders_policy.rs` | Mobile defence reserve, local garrison demand/trade, deployment hysteresis, core repair ranking, live specialist and protected-prize claim checks. |
| Controller | `src/ra2/controller.rs` | Explicit read-only `assault_advice` consumer checks L0 forecast against current L2 reservations, existing tasks, service, team ownership and delivery hand-off. |

The forecast consumes the current `World` and `CombatFrame`, lifetime
identities, confirmed hostility/HP, per-member current weapon compatibility
and range, actual native mobility and force authorization. Host-projected
direct fire uses the existing L0 weapon-match model through
`DirectFire::from_match`. A fully named target source and every visible
hostile contact in that combat frame must have a pair projection for the
exact cohort. Out-of-lane or zero-effect sources are explicitly classified;
omitted/unknown/unmodeled sources are not free damage or permission.

The Controller query is opt-in and non-mutating. It does not reserve a new
Task, issue Attack, replace a Team, or allow a stale forecast to bypass L4.
An actual persistent siege operation needs L1 intent, L2 ownership and
repeated current review before it can grant the original special Advance
risk window. This batch does **not** make that exception operational. The
existing native Move-only Copilot adapter is intentionally unchanged.

## Differences from legacy / explicit decisions

- `ActorId` (session, native ID, incarnation) replaces raw IDs in new
  identity-keyed advice. Duplicate membership is rejected; every member must
  be within eight cells of the selected actual leader for this forecast.
- Fixed work limits fail closed rather than silently truncating a forecast.
  A 512-member cohort and 2048-source limit are extraction safety limits;
  they are not original in-game strategic caps. A route review similarly
  rejects more than 4096 points or 2048 threat envelopes.
- Unknown ownership and absent health are reported separately from positive
  loss of ownership; removal is not a confirmed death or cash expenditure.
- Front-progress memory uses best-ever observed HP rather than resetting the
  baseline on enemy repairs. Clock rewind and stale samples do not create
  progress evidence. Cross-region funding is reset by session/clock rewind
  and interrupted by target or evidence changes.
- All projected route reach, service eligibility, target classification,
  current visibility completeness, actual controller secondary safety and
  per-pair threat classifications remain adapter-owned. Clear means clear
  of known projected threats, not guaranteed safe or natively traversable.

## Checks and tests

- 84 active Rust source files, 262 candidate Rust test functions (19 added
  in `tests/assault_79_contract.rs`).
- 66 Assist inventory records, 19 still explicitly unreviewed. Each of the
  six touched legacy families is only partially migrated.
- All 472 original legacy files verified by SHA-256/length and independently
  compared against the supplied AutoPlay v4 source ZIP.
- Existing Python extraction/import/command boundary checker passed.
- All migration JSON references and the new ZIP contents were checked.
- `cargo test --offline` and `cargo fmt --check` were attempted; Cargo
  is not installed in this execution environment. No Rust test result,
  compile result, WASM guest build, native loading or gameplay is claimed.

Candidate tests cover exact forecast arithmetic, local cohort, minimum
counts, duplicate lifetime, visibility/route/pair uncertainty, authority and
L2 ownership, incoming fire, controller ROF, retry/reference rules, ownership
feedback, observed outage, front stall, native-route review, footprint
sensor evidence, lateral exposure, local stock/claims and funding deadlines.

## Next batch

Continue remaining advance ordinary/target selection, asset operations and
recovery, specialist routing and orders; then L1/L2 persistent operation
wiring and current native projections. Re-review the legacy inventory
before full migration claims. Run the dependency-free crate tests and
formatting with Rust 2024, then build/load the Copilot guest, project
legal RuleSet/Observation facts and add a controlled host scenario for
actual production/combat/capture/transport command submission and receipts.
