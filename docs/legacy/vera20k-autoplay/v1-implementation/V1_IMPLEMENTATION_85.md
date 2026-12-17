# SkyLyn v1.0 — Continuation 85

## Scope and boundary

Cumulative increment on Continuation 84. Review legacy
`assist/super_ops.rs` and `assist/orders/common.rs`; connect the native
rule/observation interfaces to explicit L1 decisions, existing independent
L2 leases, L3 Actor, L4 mechanism checks, AbilityBook and the single
Gateway. No new native action, command sink, composite actor, core
ownership mechanism, SDK dependency or autonomous superweapon authorization.
The original legacy archive, research architecture, core, data and
Move-only VERA20K guest are unchanged.

## Native typed superweapon areas

`World.super_area: Option<super_ops::AreaFrame>` is an exact current
complete legal receiver/center survey indexed by source lifetime identity
and ability. The host supplies RuleSet-specific masks, cell keys, legality,
strategic roles and damage estimates; these are not guessed from type names.
Every supplied hostile row must agree with the current visible CombatFrame
identity and location, and every supplied current own actor with its native
position. Reject unknown required evidence, duplicate identities, duplicate
cell keys, unsupported rules, stale frames and oversized work. Use exact
signed effect offsets and separate conservative blast offsets; account for
multi-cell building foundations once per receiver.

- Psychic Dominator: current damage-before-capture; count fatal receivers
  as damage benefit instead of surviving controlled combatants. Weight
  surviving combat/noncombat captures separately, native building damage
  and critical own/ally/neutral collateral. Existing actual L2 prize and
  recovery claims veto harmful target selection.
- Iron Curtain: native protection eligibility, vehicles only, native
  current incoming damage/threat/engagement, explicit prepared cohort;
  veto affected organic, infantry, allied/neutral and manually controlled
  receivers, actual protected claims, power-outage effect. No assumed
  invulnerability or synthetic effect.
- Genetic Mutator: known nonexplosive mode, actual affected and eligible
  hostile infantry, veto friendly/neutral affected infantry and prizes,
  minimum positive weighted value 600.

`Controller::area_ability_advice` is a read-only ranked query;
`plan_area_ability` records a specific typed kind and center through the
same launch task/receipt path as earlier generic abilities. Revalidate
every pending-to-submit choice in the actual update. A supplied typed
offer cannot fall through to the legacy generic area score, even if stale.
The old generic API remains for untyped abilities and fixtures.

## Prepared Iron Curtain operation

`World.shield_ops` provides per-(source, ability, exact strike target)
current duration, exact member origins, current native protection,
estimated output/travel/withdrawal, native attack eligibility, verified
home and current return leg; protection receipts identify the original
launch attempt (source, ability, cell, task, revision, tick), exact actor
lifetime and positive newly granted duration.

`Controller::plan_shield_strike` accepts a fixed L1 target and at least
two explicitly named actors, each with an authorized home, finite deadline
and no-progress budget. Validate actual current visible hostile HP and
coordinates, native contacts, strict micro if opted in, ordinary service
availability, complete typed Curtain coverage and the discounted shared
combat/exit forecast. All parties acquire leases in ONE L2 transaction;
only idle guards may be replaced. The cast source uses the Abilities
domain; the members use independent Forces Attack leases. No attack may
be issued while Waiting, including when the launch was merely accepted,
rejected-but-unresolved, or applied without member effects.

`review_shields` records the exact pending launch; requires the existing
correlated applied launch receipt AND each exact member's positive
newly-granted effect and current remaining protection. Conflicting
per-member receipts don't confirm. The effect review is limited to 90
ticks from launch. Actual grant, compatibility, fresh visible target and
budget are checked again each review before allowing Striking. All named
members must fit; the ordinary micro/role/safety gates remain in force.
Only fixed-target attack is admitted; no alternate local target/post.
No-progress credit comes from an actor's own observed fire/approach,
not another unit's damage.

Lost protection/time budget, target disappearance/allegiance change,
lost membership or protected target triggers irrevocable Withdrawing.
Only a still-active exact member lease may be replaced by a finite Reach
to its preselected native home, with current verified return leg and
destination safety. A verified position alone cannot prove completion
while a native attack is still active; the return Actor may request
native Move even at its home, to interrupt that attack. Actual matching
home and current positive absence of native attack complete return.
Unknown routes retain blocked leases until the task bound expires.
Never resume a partial operation as a standalone attack. Applied but
incomplete receipts can withdraw confirmed members only; no unconfirmed
member is granted offensive permission. Explicit cancel/authority
revocation does not issue an unauthorized withdrawal. No automatic
extension of task deadlines or unbounded ability retry. The ability book
continues to own an unresolved submitted launch even after cancellation.

## Native command common admission

`World.native_orders[actor]` is an optional projection of current
native orderability, manual ownership, field spawn/factory handoff,
warp, service mission, special roles, aircraft ammunition and native
target/destination. A supplied frame requires matching actor lifetime,
current origin, epoch authority, map bounds and bounded proof maps.
A task observed with this projection retains the requirement for its
remaining revisions; loss/staleness does not downgrade it to the
legacy path. Existing unprojected compatibility fixtures still work.

All ordinary Forces choices are checked after L4, and the direct
deployment path before submission. Shared gate distinguishes Allow,
Wait (current matching mission), Blocked. Native cell keys are provided
by the host with in-bounds proof and explicit connectivity for walk;
the exact Reach destination must agree with its native coordinates.
Breach/unload/deployment use their own cell permission, not infantry
walkability. Object service permissions are positive and actor scoped;
current committed service cannot be interrupted by unrelated orders.
Attacks require actual combat contact, native damage compatibility,
doctrine, visibility and air safety, no protected/invulnerable prey,
no disposable/yard/bomb roles; aircraft require positive ammo readiness.
Native target must agree with current CombatFrame; matching target
avoids duplicate Attack. Native Move can rearm the same idempotent
proposal after 45 ticks only on positive current target loss, not missing
facts or elapsed time alone. This supplements existing receipt books
and task scopes; does not reissue non-idempotent commands or override
existing walk/micro/service/production/placement restrictions.

## Deliberate remaining gaps

- Full native RuleSet/Observation projection and live host integration
  for all these frames; existing Move-only probe unchanged.
- Chronosphere native two-phase target/transfer/reposition and actual
  warp receipts remain unwired; prior L0 geometry stays as-is.
- Legacy cast opportunity cadence, complete offensive/defensive route
  search, automatic preparation/assembly, autonomous target selection,
  nuclear/lightning strike policy, exact exceptional native control
  and all special-unit rules are not migrated by this increment.
- Complete legacy recent-aim retention, all specialized order exceptions,
  native mission interrupt semantics and full overall assist lifecycle
  remain incomplete. Conservative current native proof and strict
  existing micro trade/route gates can reject a historically valid
  protected attack; no invulnerability-based safety override is assumed.

## Validation

20 additional candidate contract tests in `tests/super_85_contract.rs`
and `tests/native_orders_85_contract.rs`. Cover damage-before-capture,
foundation collateral, actual protected targets and hidden contacts,
mutation and Curtain rule gates, typed current revalidation, atomic
member reservation, correlated positive receipt before attack,
withdrawal on lost budget/visibility, stale protection/route estimates,
native command admission, service ownership, aircraft reload, duplicate
and positive-loss retry, manual/factory/warp and protected-target gates.
Tests are written but not executed: cargo, rustc, rustfmt unavailable.
No claim of Rust compilation, test pass, WASM load or live gameplay.

Static verification: original archive SHA-256 and lengths for all 472
legacy files, compare every archived selected path against supplied
original ZIP, Cargo manifests and active-source import/command boundary,
cumulative archive entry comparison and delimiter scan. These checks
do not establish Rust type correctness or runtime behavior.
