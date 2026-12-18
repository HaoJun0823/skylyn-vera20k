# R04 Combat Intelligence — cumulative R02–R04
Apply over original baseline or R03. User testing deferred to R12.
Static Primary/Secondary eligibility and direct-fire scoring via existing L0.
Native Damage/Burst/ROF/Range/MinimumRange; raw projectile and warhead rules,
explicit retail Verses, native armor index cross-check.
Current visible ground contacts only. Max 12 contacts, 24 candidates.
Optional scan starts at 300000 fuel, checks 230000 floor between groups;
these are thresholds, not proven worst-case bounds.
Per-lane all-or-fallback scoring preserves lane priority, authority,
affordability, reserve, pending scope and existing task/receipt routes.
Six Rust regression tests added, not executed. Python R02 gate 5/5 passed.
No Rust compiler or WASM/game execution available here.
Limitations: raw rules not equivalent to processed RuleSet; custom armor,
Ares/Phobos overrides, dynamic weapons, live altitude, special effects,
actual weapon selection, air/naval production and own-force deficit modeling
remain incomplete. Unknown candidate disables scoring for its lane, so
real-world activation may be sparse. Counter ranking autonomous only.
R12: cargo test --test runtime_counter; cargo test --test runtime_production_lanes;
cargo test; build both adapters; run smoke and game seeds; verify activation,
budget telemetry, R03 economy and R02 regressions.
