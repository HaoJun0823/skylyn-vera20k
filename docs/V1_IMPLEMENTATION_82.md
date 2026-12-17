# SkyLyn v1.0 — Continuation 82

## Basis and scope

Increment on the delivered Continuation 81 source ZIP. The original research
architecture and complete archived AutoPlay extraction remain unchanged.
This slice implements a current, local battle selector instead of adding
another strategic brain. L2 owns every original task and resource; L3 selects
a lawful effective local intent; L4 verifies scope and translates to the
existing Gateway. No new native writer or engine dependency.

## Current micro projection and target policy

`World::micro` is an optional per-lifetime-actor map of `micro::MicroFrame`.
Each frame carries the current tick and exact current native origin. The
profile includes native ordinary-fire eligibility, pilot preference, doctrine
duty, personnel-specialist status, actual Attack mission, effective native Move
destination, interrupt permission, opt-in AP015 policy, current live weapon
identity, unambiguous live weapon witness and explicit march-fire admission.
The contact map is bounded to 256 exact actor/target identities and intersects
current CombatFrame contacts (hostile, compatible, native-ready in-range).
Positive native admission, ability to contribute, acceptable trade and negative
invulnerability, controlled-friend and protected-prize evidence are required.
Fixed out-of-range attacks also require positive projected approach safety.
Unknown required facts do not become consent or permission to attack.

The legacy ranking first favors actual directed self-defence, then visible
liberators/controllers, income raiders, and durable allied fire focus (2+
currently ready friendly guns, non-infantry, positive HP above half max HP).
Core emergencies are deliberately promoted alongside liberation. It reuses
pilot preference (Any, Armour, Air) and special personnel preference, and the
existing doctrine multiplier penalty. Urgent ranks retain precedence; modeled
slow-fire and shots-to-finish, structure distinction, widened squared
distance and lifetime ID give deterministic tie-breaks. The old non-projected
nearest-ready defensive behavior remains compatible for tasks that never
opted into micro; once a relevant task is allocated or observed with the new
projection, stale, absent, oversized or wrong-origin frames block new fire.
The Controller remembers this across the first update and explicit task
resumes. A missing projection does not mean an enemy is destroyed.

Lawful already-ready native contact is preserved even when another contact
ranks better. A strictly higher emergency may interrupt it only when the
profile positively admits interruption. AP015 voluntary upgrade also needs
a current unambiguous matching native weapon, a non-building new ready target,
no protected battery/ongoing friendly attack exception on the old contact,
and both positive modeled direct-fire estimates. Old contact must take >1800
ticks and >1 volley; new finish <=600 ticks, >=2x sustained output and >=3x
shorter finish. This is an estimate, not damage execution or safety authority.
Uncertain special effects cannot qualify as weak direct shots.

## L1/L2/L3/L4 integration

- A fixed L2 Attack never changes its explicit target. Projected ineligible
  pairs are rejected before replacing a default guard. Ordinary fronts
  re-evaluate admitted strength with the same current pair facts and remember
  missing opted-in observations; another actor's damage is not progress.
- Guard retains its original anchor and six-cell boundary. Escort only shoots
  when near its protectee and within the existing local region, with its
  original destination and protectee preserved. Screen fires only from its
  current covered safe post and may not attack the prize. These are native
  in-range shots, never a pursuit, charge or separate task.
- Actual L2 capture reservations, recovery and unresolved CaptureBook
  ownership attempts are excluded *before* local ranking; the existing final
  attack gate remains. A protected prize cannot monopolize the ranking and
  suppress an otherwise lawful defence. This prevents new intentional orders,
  not retroactive cancellation of an already-issued native action. Hold is
  only sent when the host positively supports it.
- L4 verifies matching goal, target, risk, scope and projected pair before
  forming any Attack. A positive native Attack mission already on the exact
  target yields no duplicate command; it is not a taken-for-granted SDK
  acknowledgement. Existing evasions still use the original verified native
  post path only with a lawful ongoing attack and positive interrupt permission
  when projected. A lost native mission can retry the same idempotent Attack
  after the existing 45-tick interval, never from an unknown/stale observation.
  Weapon-cycle progress for a projected Attack additionally requires actual
  current matching Attack mission; stale or lost native mission does not
  create actor firing progress.
- Idle Guard still uses a normal replaceable L2 lease. No special-service
  reservation is bypassed, no non-idempotent action is retried, and the
  original controller max-attempts and Gateway per-actor throttle apply.

## Explicit combat march

`Controller::plan_combat_march(Intent { goal: Reach, ... }, World)` is opt-in
L1 permission for currently admitted armed native walkers without a synthetic
route graph. It uses the existing exclusive Reach task, preserves its original
target and authority budget, and records permission separately from the lease.
Ordinary Reach/team/service tasks do not gain the permission. The Actor may
temporarily fire only at a certified native-ready in-range contact, with
Advance risk and the no-pursuit/no-evasion local flag. It never substitutes a
strategic objective or credits unrelated firing as Reach progress.

One local engagement window lasts at most 120 ticks from candidate selection,
then the original route is selected with a 60-tick march cooldown. A currently
protected native attack cycle blocks a new interrupt until current evidence
permits it; the window/deadline is not renewed for that reason. An actually
lost native Move to the unchanged Reach destination can retry idempotently
after at least 45 ticks only with positive current effective destination
absence/difference. A route safety projection, active local escape or current
native walking stall takes precedence over combat march in L3. In particular
the walk-safety opted-in revision cannot be silently displaced by combat
micro. A March opportunity is charged on L3 candidate selection, not proof of
native submission; L2 no-progress and deadline remain finite.

## Remaining work and deliberate limits

- The legacy one-cell engage margin is intentionally not used: the current
  local contract permits only native-ready contacts. Temporary firing never
  authorizes chasing, specialist mechanics or automatic harassment objectives.
  Core-threat promotion, 120/60-tick window/cooldown, per-actor 256-contact
  cap and existing global command budget are conservative bounds for this
  implementation slice. Full original round-robin micro work queue not ported.
- Native construction of MicroFrame, actual rules/weapon slots, current
  armour effects, directed attack intent, friendly ready-fire census, native
  mission/destination, aggregate trade safety and special/psychic effects
  still need actual Observation/RuleSet adaptation. No new host command
  adapter, actual game run or automatic L1 strategic scheduler was implemented.
  Existing Move-only Copilot probe was not modified.

## Verification

- 90 active Rust source files; 311 candidate tests (18 new).
- New tests cover self-defence and special threat order, pilot preference and
  durable focus, target safety/unknowns, attack continuity and decisive
  upgrade, capture-claim filtering, missing/stale/wrong-origin/oversized
  projection, explicit fixed-target retry, Escort/Screen/Guard scope,
  combat-march opt-in and restoration, native-move retry proof, route-safety
  precedence, pre-first-update projection persistence, protected-cycle
  expiration and weapon-cycle progress under inactive native mission.
- Original ZIP byte comparison, all 472 Legacy SHA-256/lengths plus Cargo
  manifests and active-source import/command boundaries passed
  `python tools/verify_extraction.py --original-zip ...`.
- Previous cumulative archive file comparison: no removals; edits limited to
  intended active sources, tests, README and migration records.
- This environment has no Rust compiler/Cargo/rustfmt. Rust compilation,
  formatting, candidate test execution, WASM load, native integration and
  gameplay are NOT verified. Candidate tests are source only.
