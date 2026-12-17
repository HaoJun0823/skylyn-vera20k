# Continuation 36

Adds a task-scoped maritime search completion gate. `plan_maritime_search()` records the selected search cell against the created L2 task. During `Controller::update()`, ordinary `Reach` evidence is interpreted through `search_task_evidence()`: arriving at the post is downgraded to `Pending` unless a same-tick `MaritimeFrame.swept` observation explicitly includes the selected search cell. A current swept observation is the only new completion evidence. Missing or stale maritime observations do not complete the search.

Search-task metadata is removed when its task becomes inactive and cleared on `cancel_all()`. This keeps the special completion rule scoped to explicitly planned maritime searches; ordinary Reach tasks retain their original semantics. The feature does not infer detection of a hostile entity, does not issue attacks, and does not claim a wider search radius than the host's exact swept-cell evidence.

Tests cover arrival without search evidence, missing/stale observations, exact-cell swept confirmation, and mismatched cells. Rust compilation/test execution and native host/WASM integration remain unverified unless explicitly reported by the build environment. No research-root, architecture, or license changes.

Static inventory at packaging: 46 active Rust source files and 93 `#[test]` functions across the test tree. These counts do not indicate successful execution. The available environment denied execution of both `rustc` and `cargo` with permission errors, so compilation and test execution were not performed.
