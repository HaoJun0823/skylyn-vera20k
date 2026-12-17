# Continuation 35

Tightens naval detector-search eligibility. A `SearchSurvey` is no longer sufficient by itself to make an arbitrary authorized native-movement actor a naval searcher. `search_candidates()` now also requires a same-tick `World.maritime` observation, membership in its `own` set, and positive current `HullSample.water` evidence for that actor. Unknown/stale maritime state, non-owned hulls, and unknown water state fail closed.

The existing positive detector, route reachability, safety, authority, position, native-movement, remembered-search-cell, and same-tick survey requirements remain. The result still schedules only a `Reach` task; reaching a search post is not represented as detection or completion of a swept search region.

Tests were added for stale maritime observation, unknown afloat evidence, and non-owned hull rejection. Rust compilation/test execution and native host/WASM integration remain unverified unless explicitly reported by the build environment. No research-root, architecture, or license changes.

Static inventory at packaging: 46 active Rust source files and 91 `#[test]` functions across the test tree. These are source counts, not evidence that tests passed. The available environment denied execution of both `rustc` and `cargo` with permission errors, so compilation and test execution were not performed.
