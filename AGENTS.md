# AGENTS.md --- SkyLyn 工程治理 / Engineering Governance

状态：拟议规范，须经维护者批准后生效。中文与英文为项目共同维护语言。 Status: proposed policy; effective upon maintainer approval. Chinese and English are maintained languages.

## 1. 任务边界 / Scope

-   先检查 git status、现行规范、相关源码和测试；保护用户未提交修改。不得擅自 reset、clean、覆盖或删除历史证据。
-   Inspect Git status, current specifications, source and tests first. Preserve user changes; never destructively reset, clean or discard evidence.
-   整理任务默认不改变运行行为、公共 API、SDK 锁定、许可或算法；行为改动单独审批。
-   Governance work must not silently change behavior, APIs, SDK pins, licensing or algorithms.
-   子目录 AGENTS.md 只补充局部规则，不重复根规范；冲突交维护者裁决。
-   Scoped AGENTS.md files add local rules; escalate conflicts.

## 2. 架构 / Architecture

-   保持 src/core 引擎无关；src/ra2 承载领域实现；原生读写留在 adapters。
-   Keep core engine-independent, domain logic in src/ra2, native I/O in adapters.
-   L0 interpretation / 解释；L1 strategy / 策略；L2 tasks and resource ownership / 任务与资源归属；L3 entity autonomy / 实体自主规划；L4 command admission / 命令准入。
-   Bot 与 Copilot 共用 Runtime、Gateway；遵守 seat、delegation、visibility、budget。分页不完整时缺失为 unknown；任务 claim 保留 incarnation；提交、receipt hint、observed effect、completion 分开；不确定的不可逆动作串行化。
-   Bot and Copilot share Runtime and Gateway. Respect authority and budgets; incomplete pages imply unknown, preserve incarnation, distinguish submission, receipt hints, effects and completion, serialize uncertain irreversible actions.
-   legacy/ 是固定来源参考，不参与运行构建；保留版权、许可证、来源清单。引擎改动在独立 checkout。
-   Preserve pinned legacy provenance and notices; use a separate engine checkout.

## 3. 文档与双语 / Documentation and bilingual policy

-   根目录 README.md 为英文，README.zh.md 为中文；互链并保持功能、命令、限制、许可语义一致。README.zh.md 为建议统一拼写，不使用 readmd.zh.md。
-   English README.md and Chinese README.zh.md must cross-link and agree semantically.
-   面向用户、架构契约、贡献与治理的现行文档采用 name.md / name.zh.md 配对。机器生成清单、原始证据和历史上游材料不强制翻译。
-   Pair maintained user, architecture and governance documents; exempt generated manifests, raw evidence and historical upstream material.
-   每份现行规范注明状态、责任角色、适用范围、最后验证的 revision；历史材料标 historical/superseded 并链接替代文档。日期不等于有效性。
-   Record status, ownership, scope and verified revision; mark superseded documents and link successors.
-   每项规则只有一个权威来源，其他位置链接引用；修改语义时同一 PR 更新双语版本。禁止在根目录新增随手总结。
-   One canonical source per rule; update both languages in one PR. No ad hoc root reports.
-   目录迁移前维护旧路径到新路径映射，检查所有相对链接、脚本和外部引用。
-   Maintain path mappings and validate references before migration.

## 4. 数据 / Data

-   保留 data/matches 原始 JSON/JSONL/CSV 及来源、索引；不得转换为 SQLite、静默改写、去重或删除。归档原始路径是证据，不是运行依赖。
-   Preserve raw match data, manifests and provenance; no SQLite conversion or silent edits/deduplication/deletion.
-   新数据按 raw、fixtures、derived 分类；运行输出进入忽略的 runs/ 或独立输出目录。已有路径在迁移批准前保持兼容。
-   Classify new data as raw, fixtures or derived; write runs outside tracked source.
-   数据清单记录 schema version、来源 revision、生成命令、输入哈希、单位、种子、许可及缺失值语义；不明项明确 unknown。
-   Record schema, revisions, commands, hashes, units, seeds, licensing and missing-value semantics.
-   分析脚本归 tools/analysis；可复用小型 fixture 有独立来源说明；不提交凭据、私有路径配置、游戏素材或大体积运行产物。
-   Put reusable analysis in tools/analysis; document fixtures; exclude secrets, local configuration, game assets and bulky output.

## 5. 源码 / Source standards

-   Rust 2024，使用 rustfmt、Clippy；新增代码遵循 Rust 命名约定。公共 API 与非显然不变量使用文档注释；注释解释原因，不重复代码。标识符英文，公共说明按双语政策维护。
-   Rust 2024, rustfmt and Clippy; idiomatic naming, document public contracts and non-obvious invariants. English identifiers.
-   禁止无理由 unwrap/expect、unsafe、全局可变状态、吞错及新增循环依赖；例外须说明。测试中的断言式 unwrap 可合理使用。
-   Justify unsafe, panic paths, mutable globals and ignored errors; avoid dependency cycles.
-   不为追求行数拆分模块；按职责和依赖边界重构。新依赖、MSRV、工具链锁定策略需评审。
-   Refactor by responsibility, not arbitrary line counts; review dependencies and toolchain policy.

## 6. 测试 / Testing

-   每个测试明确验证契约、输入、预期结果、依赖、运行命令及失败含义。保留有效的版本号回归证据，重命名须建立映射。
-   Every test must have a contract, inputs, expected result, dependencies, invocation and failure meaning.
-   单元测试靠近源码；集成契约留 tests/；WASM smoke、native smoke、长跑 benchmark、一次性探针分别登记。一次性脚本不得冒充回归测试。
-   Separate unit, integration, WASM/native smoke, benchmarks and exploratory probes.
-   默认回归确定性、离线、可重复；外部引擎或素材依赖显式 opt-in；失败不得用跳过或放宽断言掩盖。
-   Default regression is deterministic, offline and repeatable; external dependencies opt in explicitly.
-   保留 S0 source / S1 runtime / S2 native effects / S3 controlled parity 分级；未执行标 Not Run，不把编译通过当原生效果证明。
-   Preserve S0--S3 evidence distinctions; report Not Run truthfully.

## 7. 验证 / Validation

现有入口 / Existing entry points:

``` sh
cargo fmt --all -- --check
cargo check --locked --tests
cargo test --locked --no-fail-fast
python -B tools/verify_extraction.py
python -B -m unittest discover -s tools -p test_native_smoke.py
```

-   拟议新增 cargo clippy --locked --all-targets -- -D warnings；先记录基线，逐步消除旧债，不声称现已通过。
-   Proposed Clippy gate: baseline first, then ratchet; no unverified pass claims.
-   Bot/Copilot 分别从适配器目录按锁定依赖构建；WASM smoke 和 native gate 按 docs/status/TEST_AGENT.md 执行，迁移后更新入口。
-   Build adapters separately with locked dependencies; follow existing test handoff until migrated.
-   CI 按快速回归、适配器构建、外部原生验证分层；未配置 CI 时不得声称已配置。
-   Layer CI; never claim unconfigured CI exists.

## 8. Agent 工作流 / Agent workflow

1.  Inventory / 盘点：只读检查、记录基线和风险。
2.  Plan / 计划：列出路径映射、依赖、影响和验收；高风险动作等审批。
3.  Execute / 执行：小批次移动，纯移动与行为改动分开；保持可回滚。
4.  Verify / 验证：链接、清单、哈希、构建、相关测试；记录退出码。
5.  Handoff / 交接：变更文件、原因、命令、结果、Not Run、遗留风险及下一步。 不得伪造证据或把历史结果冒充当前结果。Never fabricate or relabel historical evidence as current.
