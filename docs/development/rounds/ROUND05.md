# R05 Tactical Intelligence (cumulative R02–R05)
Based on R04; apply cumulative overlay to original baseline.
- Current visible target health and economic role, bounded optional host queries.
- Local threat/economy ranking, allocation cap based on health percentage,
  existing assigned and in-range target counts, central actor anchor,
  concentrated wave membership, local numerical support gate.
- Cleanup of visible mobile enemies when no structures remain in complete scan.
- Existing native Attack/Advance routes only; no arbitrary retarget or kiting.
- Retreat pressure proxy: observed HP drop plus multiple nearby mobile contacts.
  Autonomous units without safe sampled posts may retry instead of entering
  indefinite rest solely due to missing posts.
- Five Rust policy tests added; not executed. R02 Python gate 5/5 passed.
- Limitations: health percentages are not absolute HP; allocation cap is not
  volley/overkill prediction; support counts are not actual combat power;
  no per-pair native Engage query, path reachability, dynamic weapon selection,
  active retargeting, or new L3 actor integration. Existing wave commitment
  remains; partial visibility blocks new offensive waves, possibly reducing
  attack frequency on crowded maps. Thresholds 6/12/24 and budget gates are
  provisional. R04 raw-rule and R02 budget limitations remain.
- R12: cargo test --test runtime_tactics; cargo test; both adapters, smoke,
  game telemetry and fair seed comparison. Verify retreat retry, focus allocation,
  offensive activation and budget. No cargo/rustc in current environment.
