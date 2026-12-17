# SkyLyn v1.0 — Continuation 84

## Basis and architectural boundary

Increment on the delivered Continuation 83 cumulative source archive. The
research architecture, Legacy source archive, core ownership API, Gateway,
native Action vocabulary and VERA20K guest adapter remain unchanged. This
slice connects a current census, expansion funding and receipt-correlated
regional reinforcement to L1 explicit decisions. None of these modules
issues native commands directly or creates an autonomous strategic director.

## Current census (legacy assist/census.rs)

`census::CensusFrame` is a caller-provided, current, session-scoped complete
own roster, current legal visible enemy roster and complete native shared
line survey. Each lifetime identity has one exact type, health, disposition
(Field / native FactoryHandoff / Limbo), orderability, hand ownership,
service and native activity facts. Type facts reuse the existing L0
RuleUnit/army interpretation, not type names. Unknown required facts or
contradictory current actor position, factory exit state or visible target
identity reject the census; missing information is not zero. Current
CombatFrame's visible hostile identities must appear in the supplied visible
survey. A positive complete empty survey can represent no current sightings;
no hidden enemy or remembered identity is inserted.

- Distinct five pools (building, infantry, vehicle, aircraft, ship); naval
  vehicle does not count twice. Defense belongs to building. Complete
  owned type counts include products in delivery, limbo and manual control.
- Field orderable combat counts, limbo/handoff counts, idle, cost tiers
  <=500/<=1000/>1000, health permille and armed combat points from actual
  Strength * health/1000. Gunless and non-army roles do not contribute ordinary
  combat points, even when expensive or durable. Dynamic Gunner role weights
  require the actor's actual current weapon interpretation. The 250/1000
  normalized role threshold matches legacy 0.25; mobile AA additionally needs
  actual output >=8, ground capability, >=500 health permille and available
  actor. Visible enemy armour counter roles and strike sites are counted
  from positive current evidence, not remembered or unseen units.
- `Controller::census` excludes actual L2 non-guard leases, service,
  recovery, production, transport, team and specialist reservations when
  deriving *available* combat power, and requires current Forces grant,
  native position and mobility. Own physical stock and role ability are
  distinct from availability; hand-owned physical stock is not recruitable.
  Ground strength excludes naval, aircraft and flying/jumpjet/balloon
  mobility. Main force additionally excludes ships and irreplaceable units.
  Countable idle means positively empty native destination/target and
  no service, manual or actual specialist lease, not guessed inactivity.
- Exact yard, refinery, repair-site coordinates; stable anchor is the
  smallest lifetime ID among original/nonforeign yards, then foreign
  yards, then ordinary buildings (deterministic alternative to legacy
  stable native enumeration order). Nearest repair uses squared distance
  then ID; it is a query, not a repair task. Race posture uses strike
  sites per known opposing house and own yard count; visible strikes
  are a lower bound, not omniscient enemy capability.
- The native queue head, finished object type and queue count are separate
  observed fields. A busy line is never replicated per factory. Unknown
  occupancy cannot prove idle; a positively occupied head still proves
  busy. No inferred hidden tail type, no second financial commitment.
- Explicit `Controller::census_economic_step` replaces pre-aggregated
  live economic role counts with the census-derived field stock, while
  retaining the independent planned counts, power meter, ore survey,
  actual price and L2 financial commitments. The ore bay count must agree.
  It shares the ordinary one-review-per-tick/serial-open-order gate;
  invalid census never silently falls back to zero/pre-aggregated values.
  Existing `economic_step` remains usable for callers not opting in.

## Expansion funding (legacy assist/expand.rs and existing expansion_policy)

`Controller::expansion_funding_step` receives current census and
`expansion_funding::FundingFrame`, a finite decision ID/deadline and
prospective maker exits. It invokes the existing `ExpansionBank` and
`invest_second_base` formulas only after deriving current native
eligibility from the census, current price/finance and producer data.

Requires an actual standing yard of the maker's native DeploysInto type,
no owned maker including limbo/handoff, no observed maker at any native
line head/ready product, and no ambiguous nonempty vehicle queue tail.
Must already have power generation, infantry and vehicle factories,
refinery and miner, nonnegative projected power balance, sufficient
available ground points within 20 cells of the base anchor, and current
negative emergency/attack/rebuilding/mobilization/blackout/local-AA and
native-pending production evidence. These are conservative current gates,
rather than the legacy unknown-map test fallback. Director approval,
income >=1800/min or wallet for expansion is needed as in the existing
worth formula.

Ore survey accepts last-seen stages only with positive safety, excludes
ore within 22 cells of a yard or 16 of any refinery, and uses the existing
local-stock seam selection (>=8 units in a 6-cell radius). Prospective
posts must be >=10 from every yard, <=48 from home and <=12 from the
chosen seam. Actual prospective producer is an owned field building,
not a manual/service actor or a conflicting L2 commitment, with native
production grant, known vehicle line, positive selectable/reachable/
deployable/sustainable/safe-leg facts. The prospective CellKey is a
witness for purchase only; it is NOT deployment permission or a promise
that the same plot stays available when the actual maker arrives. The ore
seam scan now uses equivalent bounded row-range queries instead of an
all-pairs ore scan.

Select first legal actually buildable maker in caller's native class-list
order, then idle line, seam distance and stable producer/site ID.
For a real lack of buildable makers, the caller's native prerequisite
order, exact absence from inventory, current buildability, idle building
line, supported delivery and power/cost gates select one genuine missing
support structure; ambiguous occupancy or a currently buildable maker
with missing timing facts do not authorize support construction.

A purchase is a normal fixed-producer one-unit ProductionDecision with
the actual quote, finite deadline, and required remaining 800-credit
yard reserve (or more if the existing expansion-price floor requires).
No native purchase is acknowledged until the existing production
receipt protocol. Saving uses the original finite bank window/cooldown
and current measured income. Its held amount is a same-tick advisory
reserve, never a second spendable wallet, hidden order or cancellation
of paid work. Explicit new discretionary economic, service/capacity
investment and regional reinforcement review respects the greater of
its own reserve and the fresh expansion hold (not their sum). Urgent
power/mining recovery is exempt. A new tick without a fresh review has
no active advisory hold; any reserve in an accepted concrete decision
retains that decision's normal L2 semantics. Explicit generic production
acceptance remains available and does not inherit an implicit hold.
A repeated frame cannot create a second appointment or review. No
automatic deployment, future primary toggle or prerequisite chain is
inferred. Dispatch of an already accepted L1 production decision still
uses the original native finance/authority/line gates rather than
requiring the optional prospective site frame every tick.

## Regional reinforcement (legacy assist/regional_production.rs)

Existing generic regional distance query remains. New
`Controller::plan_regional_reinforcement` acts on an actual existing
ordinary front with finite active independently leased members and a
positive, freshly evaluated need (required points or minimum count not
met). All still-eligible live members need current positive pair/strength
facts; unknown member evidence is not proof of a purchase gap. Target
must remain visible and exact, unprotected and ordinarily admitted;
current offensive permission and no core emergency are required.
Caller names concrete product, original producer, current target and
candidate population. A current legal census, actual ground combat type
and direct compatibility, native delivery support, actual quote/wallet,
current idle infantry/vehicle line and no competing native queue/primary
request are required.

Candidate factories must be inside the explicit population, same actual
native line, positively selectable and same primary group for noncurrent
producers, >=500 permille health, current field/ready/orderable and not
hand-owned/service/occupied by other L2 work. Current producer must be in
the eligible set. Current unknown route cannot justify changing output.
Only known reachable, safe-exit prospective routes compete. A connected
current producer wins unless another saves strictly more than eight cells,
or the current route is positively unreachable/unsafe. Alternative
selection sets a conservative 450-tick cooldown even if the new L2
decision is subsequently cancelled before submission; actual native
primary flag is never written. The route clue is an explicit fixed
producer PurchaseDecision, not a native primary toggle or attempt to
move/cancel a paid product. This slice is ordinary ground reinforcement;
engineer and naval/air special selections are still separate or advice-only.

A regional route is bound to that exact L2 production decision, target,
front, chosen producer, product and authority epoch. At most 128 pending
route hints; expire at the earlier of the original purchase deadline or
450 ticks. The existing ProductionBook must positively settle the exact
factory/ticket/product delivery into one exact lifetime ActorId. No
nearby same-type newly observed entity, queue disappearance or time
estimate can bind this route. Because ProductionBook credits the actual
delivery receipt rather than early product IDs, the bounded hint may
expire during long production; expiry/cancelled front drops only the
hint, never the paid/order ledger.

`Controller::plan_regional_delivery` is a *fresh explicit L1 call* after
native handoff_ready, current complete census of that exact delivered
product and lifetime ID, positive native idle/no-attack observation,
availability and current direct pair/route/trade eligibility. Same
front must still be active, targeting the exact same visible objective
and still positively need reinforcement. The actor receives a normal
exclusive Cautious Attack task added to the original front; all member
proposals still pass the existing complete cohort strength gate. A
route hint creates no lease before handoff, cannot override a player
mission, and cannot recruit another same-type unit. Normal default
Guard behavior is not suppressed by an unconsumed hint; a newly busy
actor is not automatically rerouted.

## Validation and limits

- 94 active Rust source files; 353 candidate tests, including 24 added
  in `tests/census_funding_84_contract.rs`. Tests cover stock vs readiness,
  native handoff/limbo, manual/service/L2 ownership, dynamic Gunner/AA,
  anchors, visible-only enemy evidence, live economic decisions, stale
  and inconsistent evidence, maker purchase/hold/recovery, site and
  producer proof, actual home defence, duplicate maker/queue tail,
  support prerequisites, material regional savings and cooldown,
  real current need, exact receipt/native handoff, incorrect receipt,
  expiry and front cancellation without paid order cancellation.
- `python tools/verify_extraction.py --original-zip <original ZIP>`
  passes original bytes and recorded SHA-256/length for all 472 archived
  paths and active-source import/command/Cargo manifest boundary checks.
- Rust/Cargo/rustfmt remain unavailable: compilation, formatting, test
  execution, WASM loading, and actual VERA20K gameplay are not verified.
  The unchanged guest probe still implements native Move only. Census,
  funding and regional frames require real legal Observation / RuleSet,
  correct native build/exit/receipt support. No unsupported native
  commands and no duplicate wallet/production ledger are added.
- Source inventory moves three previously unreviewed records to partial
  algorithm connection, not complete functionality. Full native census
  projection, remembered threat census/audit, all roles and native
  primary/queue protocol, automatic delivery orchestration/expansion
  dispatch, and remaining unreviewed families are incomplete.
