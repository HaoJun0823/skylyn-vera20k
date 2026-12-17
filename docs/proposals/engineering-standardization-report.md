# SkyLyn 工程规范化与标准化深度研究报告

## 执行摘要

本次研究严格把 `DEEP_RESEARCH_REQUIREMENTS.md` 作为研究与九项交付物的权威规范，把上传的 `AGENTS.md` 视为**待审查草案**，把 `skylyn-vera20k-full-20261217-225906.zip` 视为**只读仓库证据**。研究过程中未修改原始 ZIP、两份上传 Markdown 或仓库内容；所有生成物均写在独立研究目录。原始 ZIP 的 SHA-256 为 `ebd0a02c52d1a751eeaa1de5e9d1a8b79d8cc0aaf455090376fd98fd3fb06853`，审计到的 Git HEAD 为 `82600e9f564b305e85cda4a72bb79d59cc0b98f0`。

最重要的结论不是文档重排，而是发现了两个需要先处理的 **P0 证据完整性问题**。第一，`legacy/source-manifest.json` 登记的 588 个上游文件中，当前只有 164 个的字节数和 SHA-256 与 manifest 完全一致，另有 **424 个不一致**。对全部 424 个不一致文件进行独立分析后发现，把当前 LF 换行重构为 CRLF 后，424/424 都能精确恢复 manifest 记录的字节数和 SHA-256。这说明当前文件与来源 manifest 之间存在确定的换行字节差异，但没有足够证据判断是谁、在何时、通过什么过程做了规范化。因此不应“自动修复”，更不能改写 manifest 来让校验通过。当前实际执行 `python -B tools/verify_extraction.py` 的结果是 **FAIL，exit 1**；任何旧的 PASS 记录只能继续作为 historical evidence，不能作为当前结果。仓库同时已有 `.gitattributes:L1` 的 `legacy/vera20k/** -text`，更说明这里应按来源完整性事件审查，而非普通格式问题。

第二，`data/matches/MANIFEST.json` 登记了 **2462 个 payload 文件**。当前 2329 个与 manifest 的 byte size 一致，133 个不一致；这 133 个也全部可以由当前 LF→CRLF 重构解释其 manifest byte size。但是，该 manifest **没有逐文件 SHA-256**，所以仅凭现有证据无法证明这些当前文件与历史原始源文件哈希一致。推荐保持所有 raw JSON/JSONL/CSV 原样不动，增加独立 sidecar integrity ledger 记录“当前快照 SHA-256”，等可信原始源可访问后再做 source/current/manifest 三方比对。`data/matches/README.md:L3-L35` 和 `data/matches/MANIFEST.json:L2-L9;L5158-L5159` 本身也支持“保留原始证据、来源路径和历史索引”的语义。

治理方面，仓库当前真正的 `AGENTS.md` 只有 `AGENTS.md:L1-L12` 的简短 agent guide；本次上传的双语长版是**拟议规范，不是仓库当前事实**。建议采用“**一个最小根权威 + 两个必要 scoped rules**”模型：根 `AGENTS.md` 管跨仓边界、保护措施、架构不变量、验证和 handoff；只在 `legacy/` 与 `data/matches/` 增设局部只读保护。OpenAI 的 AGENTS.md 官方说明同样建议把仓库级规则放在根文件，把更局部的规则放在更靠近其作用域的嵌套文件，因此该结构与实际 agent discovery 模型相匹配。citeturn106727view3

测试结果必须严格按证据等级解释。本环境实际运行了 `python -B -m unittest discover -s tools -p test_native_smoke.py`，**12 项测试全部 OK**；但 `tools/test_native_smoke.py:L1-L12` 明确它验证的是 installer/log gate，不证明真实 native gameplay。研究环境没有 `cargo`、`rustc` 或 `rustup`，因此 rustfmt、Cargo check/test、Clippy 以及 Bot/Copilot adapter build 均是 **BLOCKED**，不是 FAIL，更不是 PASS。S2 native long run 与 S3 controlled parity 因缺少批准的引擎 checkout、合法 RA2 素材、Rust/SDK 环境等而 **NOT_RUN**。现有 `TEST_AGENT.md:L3-L60` 的 S0–S3、paired seeds 和 Not Run 语义应保持只读，不作重新定义。

当前 tracked snapshot 没有发现 SkyLyn 项目自身的 CI workflow；固定 upstream `legacy` 中存在的 `.github` 文件不能被当成当前项目 CI。因此本交付的 GitHub Actions YAML 明确标成**语法示例而非平台决策**。GitHub 官方文档定义了其 workflow YAML 的结构，但这只支持示例语法，不能证明仓库已选择 GitHub Actions。citeturn106727view13

整体建议是按 **P0 → P1 → P2 → P3 → P4** 顺序推进：先封存事实和证据完整性，再确定文档权威与双语治理，再增加数据/test registry，之后才做 lint/CI 自动化，最后只执行 ADR 已批准的结构性重构。架构、SDK pins、GPL-3.0-only 选择、raw JSON、Runtime/Gateway、seat/delegation/visibility/budget、incarnation、command effects 和 S0–S3 全部作为**只读边界**，本研究不建议改变。

## 证据基线与现状审计

ZIP 初始统计已得到复核。ZIP central directory 共 **3484 条目**；`git ls-files` 共 **3456 tracked 文件**，两者相差的 28 条来自 `.git` 元数据。tracked 顶层分布为 data 2465、legacy 590、docs 217、src 106、tests 38、adapters 15、tools 11，其余 root/scripts 等 14。研究开始时 `git status --short --branch` 显示 `master...origin/master` 且工作区 clean；`git diff --check` 也为 PASS。

```mermaid
pie showData
    title Git tracked 文件分布（3456）
    "data" : 2465
    "legacy" : 590
    "docs" : 217
    "src" : 106
    "tests" : 38
    "adapters" : 15
    "tools" : 11
    "root/scripts/other" : 14
```

架构方面没有发现需要通过本次标准化改变的理由。`README.md:L23-L26` 明确把 `src/core` 描述为 engine-independent、`src/ra2` 为 RA2 domain、`adapters` 为 Bot/Copilot native boundary、`legacy` 为来源参考；`README.md:L32` 记录 L0 interpretation、L1 strategy、L2 tasks/resource ownership、L3 entity autonomy、L4 command admission。源码中 `src/core/gateway.rs:L5-L207` 体现 proposal/submission/receipt/effect/unknown 状态，`src/core/coordination.rs:L5-L231` 体现 task/evidence/budget 语义，`src/core/snapshot.rs:L7-L138` 体现 incomplete/unknown/incarnation，`src/ra2/runtime.rs:L34-L131` 体现 Runtime/Order/Report 边界。因此这些内容在 P0–P3 都应视为“确认并保护”，而不是“重新设计”。

完整性审计结果如下：

| 证据范围 | 登记数量 | 当前精确匹配 | 当前不匹配 | 独立解释结果 | 当前结论 |
|---|---:|---:|---:|---:|---|
| `legacy/source-manifest.json` | 588 | 164 | 424 | 424/424 LF→CRLF 后 bytes+SHA-256 精确匹配 manifest | **P0 BLOCKER** |
| `data/matches/MANIFEST.json` payload | 2462 | 2329 个 size match | 133 个 size mismatch | 133/133 LF→CRLF 后恢复 declared size；无原始逐文件 SHA | **P0 provenance gap** |

对于 `legacy`，推荐方案是：若维护者持有可信的原始 upstream archive，先在隔离环境验证它与现有 source-manifest 的 588 个条目，然后通过**单独、可回滚、人工审批的 provenance-restoration 变更**恢复精确字节；manifest 本身不为了当前文件而改写。预计在可信 archive 已存在时约 0.5–1 人日，若还需重新取证约 1–2 人日。替代方案是接受当前 LF 状态、保留旧 source manifest 并另建 normalized-current manifest；实施较便宜，但会削弱“`legacy/vera20k` 是固定上游字节参考”的主张，因此不作为首选。

对于 `data/matches`，首选方案是**先不恢复任何字节**，只添加 sidecar integrity audit，记录每个当前文件的 SHA-256、manifest declared bytes、newline-equivalence、source availability 和核验状态。待历史源路径或可信 archive 可访问后，再决定是否恢复那 133 个文件。预计 0.5–1 人日；若进行完整 source restoration 则约 1–2 人日，并需数据/provenance 责任人审批。`MANIFEST.json` 不应被改写成“当前事实”来掩盖差异。

文档静态相对链接检查发现 **72 个缺失目标**。其中 71 个位于 `docs/legacy` 或 `legacy` 等历史/upstream 范围，不建议为“零断链指标”去重写这些历史字节；仅 1 个属于非历史候选文档，即 `docs/V4_MIGRATION_ENGINEERING_SPEC.md:L28` 指向 `sandbox:/mnt/data/source_manifest_sha256.csv`。这也强化了把该文档归入 historical/research evidence、而不是继续当现行规范的建议。

当前执行状态完整登记为：

| 检查 | 状态 | 证据含义 |
|---|---|---|
| `git status --short --branch` | PASS | 只读基线 |
| `git diff --check` | PASS | 当前工作区无 diff whitespace 问题 |
| Python native-smoke contract tests | PASS，12 tests | 工具合同/diagnostic，不是 S2 |
| `python -B tools/verify_extraction.py` | **FAIL / exit 1** | 当前 legacy provenance 不一致 |
| `cargo fmt --all -- --check` | **BLOCKED** | `cargo` 不存在 |
| `cargo check --locked --tests` | **BLOCKED** | 同上 |
| `cargo test --locked --no-fail-fast` | **BLOCKED** | 同上 |
| Clippy | **BLOCKED** | Cargo/Clippy 不存在 |
| Bot/Copilot adapter build | **BLOCKED** | Rust/wasm/SDK 前提未建立 |
| Node WASM smoke | **NOT_RUN** | 没有已构建 adapter WASM |
| S2 native long run | **NOT_RUN** | 引擎、合法素材、工具链缺失 |
| S3 controlled parity | **NOT_RUN** | 控制条件及外部前提未满足 |

Cargo 官方文档说明，`cargo test` 会构建并运行所选包的库测试、集成测试、doc tests 等目标，而 `--locked` 要求精确使用当前 lockfile 中已解析的依赖，若需要修改 lockfile 则报错退出；因此当前项目已经采用的 locked gates 有明确的可复现性依据。citeturn106727view0turn106727view5 Rust API Guidelines 自身明确声明它是“recommendations”，不是所有 crate 都必须遵守的强制 mandate，因此本研究仅将其作为 API review 参考，不把它机械升级为项目硬性规范。citeturn106727view2

## 治理、文档与双语目标

推荐的治理模型是保持规则来源数量尽可能少。根 `AGENTS.md` 负责项目级 MUST/SHOULD/MAY、任务授权、保护用户工作、只读边界、验证与交接；局部 `AGENTS.md` 只有在确有不同风险/命令时才出现。OpenAI 当前公开文档明确建议把 repository-wide checks 放在根 `AGENTS.md`，将 service-specific rules 放入更接近对应代码的嵌套文件。citeturn106727view3 对并行高风险工作，Git 官方 `worktree` 机制可以从同一 repository 创建多个独立工作树并同时 checkout 不同 branch，适合把 engine/provenance/formatting 工作隔离，而不需要 destructive reset。citeturn106727view1

因此，本研究只提供两个 scoped governance 草案：`legacy_AGENTS.proposed.md` 和 `data_matches_AGENTS.proposed.md`。暂不建议为 `src/core`、`src/ra2`、每个 adapter 复制一套根规则，否则会增加重复权威和漂移风险。根草案明确把以下内容列为未经独立审批不得改变：行为/API、L0–L4、Runtime/Gateway、seat/delegation/visibility/budget、incarnation、SDK revisions、许可、raw JSON、S0–S3。

双语治理也应限于**现行维护文档**。目标是英文 `README.md`、简体中文 `README.zh.md` 互链；现行 governance、user/developer、architecture、contribution、testing 文档配成 `.md`/`.zh.md`。机器生成 manifest、raw evidence、historical upstream、运行日志和代码注释不要求逐句翻译。这样可以降低维护成本，同时避免把历史证据变成“持续翻译中的现行规范”。

现有 `README.md:L1-L36` 主要为中文且仓库没有 `README.zh.md`，所以 P1 推荐把现有中文语义迁移到 `README.zh.md`，再生成语义等价英文 `README.md`。这应在入链扫描后完成，而不是简单 rename。`TEST_AGENT.md` 也只有在维护者确认它仍是现行测试权威后才做配对；S0–S3 语义不得因为翻译重写。

逐文件迁移清单已经覆盖 **3456/3456 tracked 文件**。关键处置原则是：`legacy/**` 和 `data/matches/**` 均 `KEEP-READONLY`；`src/**` 在 P0–P3 保持路径不动；`tests/**` 保持发现机制并添加 registry；`docs/legacy/**` 与 `docs/research/**` 保留且增加明确 status/index；`docs/CODEX_REBUILD_BRIEF.md`、`docs/L0_L3_L4_DEVELOPMENT_SPEC.md`、`docs/TEST_START_87.md`、`docs/V4_MIGRATION_ENGINEERING_SPEC.md`、`docs/VALIDATION.md` 均建议先标 `historical-or-superseded-needs-review`，只有维护者批准后才在 P4 移入 `docs/history/`。**本研究不建议按文件名自动删除任何旧文档。**

目标树为：

```text
/
├── AGENTS.md
├── README.md
├── README.zh.md
├── CONTRIBUTING.md
├── CONTRIBUTING.zh.md
├── Cargo.toml / Cargo.lock
├── src/                         # 架构保持不变
├── adapters/                    # 独立 locks / SDK pins 保持
├── tests/                       # discovery 不先改变
├── tools/
│   └── analysis/                # 未来维护的可复用分析代码
├── data/
│   └── matches/                 # 原始归档保持原位
├── legacy/                      # fixed upstream 保持原位
└── docs/
    ├── README.md / README.zh.md
    ├── glossary.md / glossary.zh.md
    ├── decisions/               # future accepted ADRs
    ├── research/
    ├── legacy/
    └── history/                 # 仅经批准的历史文档移动
```

## 数据、测试、Rust 与供应链研究

数据 schema 草案采用 JSON Schema Draft 2020-12，并要求新 sidecar manifest 至少具有 `schema_version`、生成时间/命令、source revision，以及逐文件 `category`、`bytes`、`sha256`、`immutable`、`missing_value_semantics`；可选记录 source hash、license、privacy、units、seed 和 inputs。JSON Schema 官方页面将 Draft 2020-12 定义为该规范的一代正式 draft，并提供 Core/Validation specification。citeturn106727view9 数据 provenance 设计借鉴 W3C PROV 的“来源信息可表示、交换和集成”原则，但不建议为了合规感而把项目强制改造成 RDF/PROV-O 存储；W3C PROV-O 本身是 Recommendation，可作为概念参考。citeturn106727view10

Git LFS 当前**不建议强制引入**。仓库 tracked `data/matches` 大约 10MB，而 `data/matches/README.md:L14-L15` 已把约 3.01GB 的大日志/压缩包作为 manifest-only 历史项，不实际 tracked。当前没有证明 LFS 带来的额外客户端、CI、缓存和离线复现代价值得承担。未来若新增大量合法可分发二进制或数据，再基于增长率、clone 成本和托管配额单独 ADR，而不是现在预先锁死。

测试 registry JSON Schema 已把 `unit`、`integration_contract`、`regression`、`wasm_smoke`、`native_smoke`、`benchmark`、`exploratory_probe` 分开，并要求每个 reusable test 记录 contract、inputs、expected、dependencies、command、determinism、timeout、failure meaning、owner 和 evidence tier。这样可以保留版本号回归测试而不按“老”删除，也能防止一次性 probe 冒充稳定 regression。

推荐的结果语义是：`PASS` 表示命令在声明环境执行且满足合同；`FAIL` 表示实际执行并违反合同；`BLOCKED` 表示该 gate 本应执行但缺少依赖；`NOT_RUN` 表示本次未执行。超时必须由具体 test contract 解释，不能全局等同于比赛失败。S3 只有在 `TEST_AGENT.md` 规定的同引擎、同规则/seat、paired seeds 等控制条件满足时才能使用；诊断对照继续标 diagnostic/S1/S2。

Rust 方面，根 `Cargo.toml:L1-L14` 已有 edition 2024、GPL-3.0-only、workspace；两个 adapter 的 `Cargo.toml:L1-L18` 都有固定 SDK git revision 和各自锁文件。因此治理阶段不应未经验证合并 workspace/locks。Cargo 官方说明 lockfile 保存精确的依赖解析信息并用于更可重复的后续构建。citeturn106727view5 Cargo 也支持 `rust-version` 字段供依赖解析和其他工具参考，但仓库当前没有经过维护者确认的正式 MSRV，因此不应在本研究中虚构一个版本号。citeturn106727view4

Clippy 建议先 baseline 后 ratchet。官方 Clippy 文档允许把 warning 提升为 error，但也明确这样会使相关 warning 导致失败，所以对于已存在技术债的代码库，先统计 warning 数量和类别、再逐步收紧比直接宣布 `-D warnings` 为现行 gate 更可审计。citeturn106727view6

供应链方面，`.gitignore:L1-L9` 已覆盖 target、dist、runs、local 等生成/本地目录。Git 官方文档指出 `.gitignore` 只决定**未跟踪文件**是否忽略，已 tracked 文件并不会因此失效，所以凭据审计不能用“已经加 gitignore”代替。citeturn106727view7 本次静态扫描没有形成“存在确认泄露 secret”的证据；确认存在的是历史本机绝对路径，这些路径属于 data provenance evidence，不应原地清除。若需要公开版索引，可另行生成 sanitized derivative，并保存映射。

许可方面，根 `Cargo.toml:L5` 已声明 GPL-3.0-only，`README.md:L34-L36` 要求保留上游 copyright/license 并分开处理 SDK 许可。SPDX 规范是 ISO/IEC 5962:2021 开放标准，并提供标准化 license identifier 表达；但这只支持未来建立 license inventory，不代表应该自动修改 fixed upstream 文件的 header。citeturn106727view11turn106727view12

版本与变更日志方面，可以把 SemVer 和 human-readable changelog 作为 P3/P4 之后的发布治理参考；SemVer 要求项目先定义清晰 public API，再由版本号表达兼容性变化，因此在 API 边界尚未正式确定前，不建议把版本规则写成过度严格的自动 gate。citeturn106727view8

## 架构关系、迁移流程与争议决策

```mermaid
flowchart TB
  subgraph Contracts[只读行为契约]
    L0[L0 Interpretation]
    L1[L1 Strategy]
    L2[L2 Tasks & Resource Ownership]
    L3[L3 Entity Autonomy]
    L4[L4 Command Admission]
    L0 --> L1 --> L2 --> L3 --> L4
  end

  Core[src/core<br/>engine-independent]
  RA2[src/ra2<br/>domain/runtime]
  Bot[Bot adapter]
  Copilot[Copilot adapter]
  Gateway[Shared Runtime + Gateway]
  Legacy[legacy/vera20k<br/>fixed upstream evidence]
  Data[data/matches<br/>raw historical evidence]

  Core --> RA2
  RA2 --> Gateway
  Bot --> Gateway
  Copilot --> Gateway
  Gateway --> L4
  Legacy -. reference only .-> RA2
  Data -. evidence/fixtures only .-> RA2
```

```mermaid
flowchart LR
  A[P0 只读盘点] --> B{完整性与权威分类<br/>获得人工批准?}
  B -- 否 --> X[BLOCKED / needs-review<br/>保持原文件不动]
  B -- 是 --> C[P1 治理、README、CONTRIBUTING、索引]
  C --> D[P2 数据 sidecar + test registry]
  D --> E{Rust toolchain / CI 平台<br/>已批准?}
  E -- 否 --> Y[继续离线文档/元数据<br/>Rust gate 保持 BLOCKED]
  E -- 是 --> F[P3 格式基线 + 自动化]
  F --> G{有已批准 ADR?}
  G -- 否 --> H[保持稳定目录结构]
  G -- 是 --> I[P4 小批次纯移动/重构]
  I --> J[hash + link + build + test<br/>并保留回滚提交]
```

主要争议点均提供推荐方案和替代方案：

| 决策 | 推荐方案 | 可行替代 | 主要取舍/成本 | 需要人工决定 |
|---|---|---|---|---|
| legacy 424 mismatch | 从可信 upstream artifact 精确恢复，单独 provenance PR | 保留 LF，另建 normalized manifest | 0.5–2 人日；来源错误风险最高 | 是否有可信原 archive、恢复审批人 |
| data 133 mismatch | sidecar 当前 SHA，不动 raw | 核实源后恢复原字节 | 0.5–2 人日；证据链敏感 | “原始”定义和可信 source |
| README 双语 | 英文 `README.md` + 中文 `README.zh.md` | 中文仍作主 README | 0.5–1 人日，主要风险是入链 | 对外主语言 |
| scoped AGENTS | 仅 legacy/data | 每模块一份 | 后者规则漂移和重复成本更高 | 是否存在真正的 adapter 局部规则 |
| CI | 先平台中立 | 立即 GitHub Actions | 0.5–2 人日 + runner/secret 成本 | 实际托管平台、安全策略 |
| Git LFS | 当前不引入 | 立刻启用 | LFS 增加 CI/离线依赖 | 数据增长/托管配额 |
| MSRV/toolchain | 独立 ADR 后 pin | 跟随 stable | 支持面与 SDK 兼容成本 | 正式支持矩阵 |
| 顶层旧 docs | 先 label/index，P4 再 move | 立即重排 | 立即移动断链风险更高 | 哪些仍是现行权威 |

## 分阶段任务卡与量化验收

**P0 — 只读证据基线，预计 0.5–1.5 人日。** 输入是当前 snapshot、manifests、docs/tests；允许修改范围仅为仓库外研究产物；禁止任何 repo byte/path 变化。验收标准是 3456/3456 tracked path 都有归属、588/588 legacy manifest 条目都有状态、2462/2462 data payload 都有状态、所有执行入口明确记录 PASS/FAIL/BLOCKED/NOT_RUN，并且仓库修改数为 0。人工审批点是任何 integrity remediation。

**P1 — 治理与文档权威，预计 1–3 人日。** 只允许修改获批治理/文档；禁止行为、API、SDK、license、raw evidence 变化。验收标准是维护者定义的“现行重要文档”双语覆盖率达到 100% 或每个例外有明确 exemption；现行文档断链数 0；每个 normative rule 只有一个 canonical source；历史候选都有 status/owner/scope/revision；删除旧文件默认为 0，任何删除逐文件审批。

**P2 — 数据与测试分类，预计 1–3 人日。** 只允许 sidecar manifest、registry 和经批准的小 fixture；不得改写 raw、不得转 SQLite、不得改变 test discovery。验收标准是 raw evidence before/after hash 100% 不变；2462/2462 payload 都有“当前 snapshot SHA-256”；所有 reusable test entrypoint 有 class/contract/dependencies/failure meaning/owner/evidence tier；所有未知字段保持 `unknown`。

**P3 — 格式基线与自动化，预计 1–3 人日，不含大量历史 lint 修复。** 前提是 CI platform 和 Rust toolchain/MSRV 已批准。验收标准是 fast gate 可离线复现、每个命令保存真实 exit code、Clippy 先有量化 baseline 再 ratchet、external native 不被伪装成普通 hosted gate、任何 `continue-on-error` 不会被汇报为 PASS。

**P4 — 已批准结构重构，预计 2–10+ 人日，按 ADR 范围。** 只允许 ADR 明确批准的 move/refactor；纯移动与行为变化拆开。验收标准是普通结构移动时 raw/legacy hash 一致率 100%、tracked 文件丢失 0、现行文档断链 0、reusable tests 的 discoverability 不减少、任何行为变化都有独立 ADR 和测试证据。Git 历史不通过 rewrite 来“清理失败尝试”。

当前可量化基线为：逐文件迁移 mapping 覆盖 **3456/3456 = 100%**；legacy exact match **164/588**、mismatch **424/588**；data declared-size match **2329/2462**、mismatch **133/2462**；Markdown 静态断链 **72**，其中历史/upstream 71、非历史 1。双语覆盖率目前**不报告伪精确百分比**，因为“哪些文件真正属于现行重要文档”的分母尚未得到维护者批准；P1 的首项工作应先冻结这个 denominator，再计算真实覆盖率。

## English summary

The uploaded SkyLyn snapshot was audited without modifying the repository or source evidence. The ZIP contains 3,484 entries and 3,456 Git-tracked files at commit `82600e9f564b305e85cda4a72bb79d59cc0b98f0`.

The highest-priority issue is provenance integrity. `legacy/source-manifest.json` covers 588 files: 164 match current bytes and SHA-256, while 424 do not. Every one of those 424 mismatches reconstructs exactly to the manifest’s expected byte count and hash when the current LF line endings are converted to CRLF. This establishes the byte-level discrepancy but does not establish when or why normalization occurred. The existing verifier currently FAILS; historical PASS records must remain historical rather than being relabelled as current evidence.

The match-data archive has a related provenance gap. Its manifest indexes 2,462 payload files; 2,329 match declared size and 133 do not. All 133 size mismatches are consistent with LF→CRLF reconstruction, but the manifest contains no per-file hashes. The recommended response is to preserve raw files unchanged, add a current-snapshot SHA-256 sidecar, and compare trusted original sources before any restoration.

Governance should use a minimal canonical root `AGENTS.md` plus narrowly scoped read-only rules for `legacy/` and `data/matches/`. The uploaded bilingual AGENTS file is a proposal, not the current repository policy. Current L0–L4 architecture, Runtime/Gateway and authority contracts, SDK pins, GPL-3.0-only licensing, raw JSON, incarnation semantics, and S0–S3 meanings should remain read-only during normalization.

Documentation should be classified before rearrangement. The root README is primarily Chinese and lacks `README.zh.md`; the proposed target is an English `README.md` plus Chinese `README.zh.md`. Maintained governance, user, architecture, contribution, and test manuals should be paired; generated manifests, raw evidence, historical upstream content, and source comments are exempt.

The current environment can execute Python but has no Cargo/Rust toolchain. The Python native-smoke contract suite passed 12 tests, but that is tooling-contract evidence rather than native gameplay evidence. The extraction verifier fails; Rust gates and adapter builds are BLOCKED; S2 native and S3 controlled-parity checks are NOT_RUN because external prerequisites are unavailable. Cargo's `--locked` behavior supports preserving the existing locked-build approach rather than silently changing dependency resolution. citeturn106727view0turn106727view5

No project-level CI configuration was found in the audited tracked snapshot. The delivered GitHub Actions YAML is therefore illustrative only. Implementation should proceed P0→P4: evidence baseline; governance/document authority; data/test registries; automation after toolchain/platform decisions; then only ADR-approved structural refactors.

## 可下载交付物与官方来源

完整交付包包含报告、所有草案、CSV、JSON Schema、测试矩阵、CI 示例和任务卡；bundle SHA-256 为 `a24229af4e94ffeaca8a96cdd232d2e01509c8c4047dfe1e9a1a22e30cb6b57b`。

- [完整交付包 ZIP](sandbox:/mnt/data/skylyn_deep_research_20261217_bundle.zip)
- [中文完整研究报告](sandbox:/mnt/data/skylyn_deep_research_20261217/RESEARCH_REPORT.zh-CN.md)
- [English Executive Summary](sandbox:/mnt/data/skylyn_deep_research_20261217/EXECUTIVE_SUMMARY.en.md)
- [逐文件迁移 CSV：3456 tracked 文件、当前 SHA-256、目标路径、类别、动作、风险、审批、验证](sandbox:/mnt/data/skylyn_deep_research_20261217/migration_map.csv)
- [legacy/data 完整性逐文件审计 CSV](sandbox:/mnt/data/skylyn_deep_research_20261217/integrity_findings.csv)
- [仓库 path + line 证据索引](sandbox:/mnt/data/skylyn_deep_research_20261217/repo_evidence_index.csv)
- [审计 findings CSV](sandbox:/mnt/data/skylyn_deep_research_20261217/audit_findings.csv)
- [审计量化 metrics JSON](sandbox:/mnt/data/skylyn_deep_research_20261217/audit_metrics.json)
- [双语根 AGENTS 草案](sandbox:/mnt/data/skylyn_deep_research_20261217/AGENTS.proposed.md)
- [legacy scoped AGENTS 草案](sandbox:/mnt/data/skylyn_deep_research_20261217/legacy_AGENTS.proposed.md)
- [data/matches scoped AGENTS 草案](sandbox:/mnt/data/skylyn_deep_research_20261217/data_matches_AGENTS.proposed.md)
- [README 英文草案](sandbox:/mnt/data/skylyn_deep_research_20261217/README.proposed.md)
- [README 中文草案](sandbox:/mnt/data/skylyn_deep_research_20261217/README.zh.proposed.md)
- [CONTRIBUTING 英文草案](sandbox:/mnt/data/skylyn_deep_research_20261217/CONTRIBUTING.proposed.md)
- [CONTRIBUTING 中文草案](sandbox:/mnt/data/skylyn_deep_research_20261217/CONTRIBUTING.zh.proposed.md)
- [文档索引草案](sandbox:/mnt/data/skylyn_deep_research_20261217/DOCS_INDEX.proposed.md)
- [双语术语表草案](sandbox:/mnt/data/skylyn_deep_research_20261217/GLOSSARY.proposed.md)
- [ADR 模板](sandbox:/mnt/data/skylyn_deep_research_20261217/ADR_TEMPLATE.proposed.md)
- [数据清单 JSON Schema](sandbox:/mnt/data/skylyn_deep_research_20261217/data_manifest.schema.json)
- [测试登记 JSON Schema](sandbox:/mnt/data/skylyn_deep_research_20261217/test_registry.schema.json)
- [测试矩阵](sandbox:/mnt/data/skylyn_deep_research_20261217/test_matrix.md)
- [CI YAML 示例](sandbox:/mnt/data/skylyn_deep_research_20261217/ci.github-actions.example.yml)
- [P0–P4 Agent 任务卡](sandbox:/mnt/data/skylyn_deep_research_20261217/task_cards_P0-P4.md)
- [假设与阻塞项](sandbox:/mnt/data/skylyn_deep_research_20261217/assumptions_and_blockers.md)
- [所有官方来源 URL、用途与访问日期 CSV](sandbox:/mnt/data/skylyn_deep_research_20261217/official_sources.csv)

外部研究优先采用了 Rust/Cargo/Clippy 官方文档、Git 官方文档、OpenAI AGENTS.md 官方说明、JSON Schema 官方规范、W3C PROV、SPDX、SemVer 与 GitHub 官方 workflow 文档。Cargo `--locked` 和 lockfile 的可复现语义来自 Rust 官方。citeturn106727view0turn106727view5 Git worktree/ignore 的行为来自 Git 官方。citeturn106727view1turn106727view7 数据 schema/provenance 依据 JSON Schema 与 W3C 官方规范。citeturn106727view9turn106727view10 许可元数据建议依据 SPDX 官方规范，而不是改变当前 GPL-3.0-only 决策。citeturn106727view11turn106727view12 具体 URL、来源类型、使用理由和 2026-12-17 访问日期均已集中写入 `official_sources.csv`。