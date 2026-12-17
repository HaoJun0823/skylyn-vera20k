# Continuation 87 — Native integration inventory

Prior inventory retained: 66/66 reviewed/mapped (63 partial
algorithm/semantics, 3 original test mappings). Not a percentage of playable
feature completion. No new original algorithm claimed complete.

| Original seam | C87 integration | What remains |
|---|---|---|
| `src/sim/control/brain.rs` | Native Brain implemented outside core; exact Outbox Move, callbacks separately correlated | Other Goals, Intent families, managed routines |
| `src/sim/control/observation.rs` | Public own rows, scope, actual cell, plain ground zone and limited current legal target checks | Full order proofs, live census, combat, production/powers/service facts |
| `src/sim/control/board.rs` and `src/sim/autoplay/host.rs` | Existing host and board handle all admissions; no patch to native logic; Forces-only smoke | Real run of admission, handoff, host effect callbacks |
| `autoplay/src/bin/match.rs` | Explicit offline `--brain skylyn-smoke` branch in an isolated copy; original retail/v2 default retained | Live desktop/SDK feature integration and headless parity |
| `assist/mod.rs` | Scope-only lifecycle + one Reach task from the existing C86 Controller | Full autonomous assistance director routing and verified original scenarios |

472 archived Legacy files unchanged. The new external adapter is separate
from `src/` and depends on core SkyLyn and engine, preserving dependency
direction. It does not replace the whole AutoPlay policy.
