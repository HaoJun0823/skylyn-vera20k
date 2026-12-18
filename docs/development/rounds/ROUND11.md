# Round 11 - authority and cooperation (partial)
Shared Runtime retained. Copilot selected actors excluded from shared runtime
authority and final native admission; explicit single-unit probe unchanged.
Cancel clears abilities too; probe hotkey requires working cancel hotkey.
Existing player command event cancels whole shared session; no automatic rearm.
Suspended gateway and identity ledger preserved on same-viewer rearm.
Different viewer cannot discard unresolved fences by rearming.
Task IDs reserved above restored pending IDs. No blind fence release.
Invalid epoch/session/time rejected before strategy updates. Production-domain
authority reconciliation releases revoked leases; omitted forces projection
does not imply revocation. Epoch change revokes regardless of projection.
Three Rust tests written, not run. Python gate 5/5.
Limitations: selection exclusion may stop construction; no per-actor manual
handoff/resume UI, no full shared strategic parity, no native correlation token,
no automatic recovery of orphan fences, no complete architecture conformance
proof. Identity continuity cannot detect unobserved same-type handle reuse.
R12 must compile and test all cumulative changes, verify native SDK and player
events, queue fences, selected units, epoch changes, and fair benchmark seats.
