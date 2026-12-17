# SkyLyn v1.0 — Continuation 81

## Basis and scope

Increment on the delivered Continuation 80 source ZIP. The original research
architecture and complete archived AutoPlay extraction are unchanged. New
algorithm slices are explicit opt-in L1/L0/L2/L3/L4 paths; existing Coordinator,
ActorBank, Executor and Gateway remain the only lease and native command path.

## Joint capture

- `Controller::plan_joint_capture(World, JointRequest)` takes one exact target,
  one engineer, one to eight screen actors, an optional breaker, deadline and
  no-progress budget. It admits a current visible hostile capturable site with
  exact engineer eligibility. The new `joint::access` reconciles current native
  engineer perimeter/ready evidence, site wall state and entrance-open witness.
  Conflicting/missing facts are unresolved; an already open site does not get
  a breaker. A blocked site requires one.
- All roles are distinct same-session actors. Existing non-guard tasks, service,
  production, teams, pending native transitions and existing protected-prize
  claims are not displaced. One `Coordinator::assign_replacing` transaction
  reserves all roles, or nothing. Capture/Breach claims reuse existing resource
  keys, so other controller attack proposals cannot intentionally target the
  protected prize during the operation.
- The JointCapture record groups task IDs; it owns no extra lease and issues no
  commands. Screen requires a safe current covered post, including actual
  position for readiness. A screen travel additionally requires native
  movement and reachability; an already covered stationary post is preferred.
  Breach requires the actual screen cohort settled and current positive blocked
  access. Breach posts require native movement for travel and consistent
  position/range for current wall fire. Accepted force-fire is not clearance.
- Capture is admitted only once the current engineer has positive open
  entrance, the whole screen remains ready, the breaker task (if present)
  has been satisfied by observation, and asset_policy confirms current safe
  route. Actual ownership evidence, not SDK acceptance, completes the root.
  The existing CaptureBook receipt quarantine survives cancellation.
- Review observes all support work before proposals. If a required role
  loses its current lease/authority, expires or pauses, the group cancels
  remaining unfinished tasks. Missing observations alone block until the finite
  timeout; no fabricated destruction, clearance or ownership. One-time screen
  and clearance milestones may credit root progress only once.
  The stage is a current review label (Screening, Clearance, Approach,
  AwaitingEvidence), not a native state transition. No automatic role
  replacement, lease resurrection or individual joint resume; L1 must request
  a new group. A duplicate render can clean up revoked roles but issues nothing.
- This path intentionally does not replace the independent existing yard
  recovery lifecycle; base packing/return remains its own prior capability.
  The joint capture path does not implement all legacy joint operation stages.

## Native walk safety and bounded escape

`World::walk_safety` is an optional map of per-actor current `walk::WalkFrame`.
It carries actual task ID/revision, origin/destination native cell, direct-leg
safety, native stalled status, an optional current rule-projected visible
threat band and up to 128 candidate native posts with independently certified
reachability/whole-leg safety. No coordinates are converted to native handles.
It is only used for explicit native Reach tasks without a synthetic route graph;
the older verified ground-projection path is unchanged if this new projection
has never been supplied to the bound Actor. An opted-in Actor blocks on stale,
missing, mismatched or oversized projection instead of blindly reverting.
L4 validates the exact projected leg again before Gateway submission.

The L3 Motion memory is reset with task/revision. It detects 180 ticks without
a new best distance or six actual A/B reversals (or positive native stall).
A known unsafe direct leg can use a certified detour immediately. The original
avoidance two-leg corner geometry prioritizes posts outside a visible threat
band, with map bounds and one-cell margin. It is a preference, not proof of
safety. Other short native posts are ranked deterministically by lateral flank
and remaining distance. The escape window is 90 ticks, cooldown 300 ticks,
maximum two distinct candidate escape attempts for the revision. An unsafe
or expired post is never reused without a fresh positive leg. A successful
detour is not a new strategic goal or a claim of L2 objective completion.
The conservative budget is charged on L3 candidate selection, even when
Gateway cannot submit (e.g. zero remaining budget); this is not a counter of
confirmed native escape executions. Without a new valid leg, the actor asks
for route support and remains subject to its original L2 time budget.

The new host facts are adapter contracts and fixtures. No native threat
discovery/rule projection, native Capture/Breach/Hold adapter, global recovery
quota, multi-mission escape or autonomous joint scheduling has been implemented
in the real Move-only Copilot probe. No active source imports Legacy; no second
native dispatch route.

## Verification

- 89 active Rust source files; 293 candidate tests (11 new).
- New contracts cover atomic/duplicate admission, screen/clearance/effect order,
  contradictory/fog evidence, uncovered screens, same-tick authority loss,
  pending capture quarantine, certified detours, stale/wrong revision/origin
  projections, bounded retry budget, corner geometry and real bounce recovery.
- `python tools/verify_extraction.py --original-zip ...` checks all 472 archived
  file hashes/lengths and original byte content, Cargo manifests and active
  import/command boundaries. Passed.
- Prior-source file comparison: no removed files; changes limited to intended
  active sources, tests, README and migration records.
- Rust compiler/Cargo/rustfmt are not available in this environment. Rust build,
  formatting, test execution, WASM load, native host integration and gameplay
  are NOT verified. Candidate tests are source only.
