# R12 集成合并 · 固定地图固定种子「美国对十国」测试

记录 2026-12-18 的一次集成与对局测试：把外部交付的 R12 集成候选源码合并进本仓库，编译验证后，用固定地图、固定种子、固定阵营（SkyLyn = America）依次挑战引擎支持的其余国家。

## 1. 合并来源与范围

- 来源：`G:/Downloads/skylyn-round12-integrated-source.zip`，自述为 R12 integration candidate，base 为本仓库 HEAD `e7643c4`，叠加 R02–R11 overlay 与 R12，无 git 历史、未做完整编译证明。
- 差异盘点：3496 个文件里 347 个完全相同、3095 个仅 CRLF/LF 行尾差、37 个新增、17 个真实内容差。
- 合并策略：只写入 37 个新增 + 16 个真实源码更新；行尾差异不动；本地唯一 tracked 改动 `docs/legacy/vera20k-autoplay/README.md`（诊断文档索引）被保护、未被 zip 覆盖。
- R12 源码改动落在 `adapters/shared/host*.rs`、`src/core/{coordination,gateway}.rs`、`src/ra2/{l0,runtime}` 及若干 tests；新增 `specialists.rs`、`front/{force,strategic,tactics}.rs`、`host/counter.rs`、`tests/round11_authority.rs` 等，以及 `tools/round12_{bench,verify,cases}`、`tools/round02_gate.py`、`ROUND02–12.md` 与对应 manifest。

## 2. 编译验证

用 R12 自带的 `tools/round12_verify.py`（本仓库已有 cargo 1.99.1 + wasm32 target）：

- `cargo test --locked --all-targets`：核心库 155 个单元测试 + 全部集成契约测试通过，0 失败。
- Bot WASM、Copilot WASM 两个 adapter 均 `cargo build --release --target wasm32-unknown-unknown` 成功（仅 1 个 `has_pending` dead_code 警告）。
- R12 文档自述的 "cargo preflight blocked / 未跑 Rust/WASM" 在本地环境已被解除；结果仅代表源码可编译，不等于原生实机效果。

## 3. WASM 兼容性修复（关键）

新编译的 `skylyn_bot.wasm`（源 SHA-256 `d436126f…`，379 KB）无法被任何本地 sim-bench 加载：

```
invalid module: uses a disallowed Wasm feature or is malformed: zero byte expected (at offset 0x2721b)
```

根因：rustc 1.99 + adapter 的 `--compress-relocations` 把 `call_indirect` 的 table index 编码成 5 字节 overlong LEB（`80 80 80 80 00`），而引擎 `wasm-ext` 依赖的 wasmparser 0.245 要求 MVP 单字节 `00`。旧编译器（产出历史上跑通的 205 KB WASM）生成的是合法 5 字节编码，故能加载。这是工具链与引擎校验器的版本错配，与 R12 源码无关。

处理：`tools/country_challenge.py` 内置 `normalize_wasm()`，把所有 `call_indirect` 的 overlong table index 原地改为 `00` + 4 个 `nop`（等长，不改 section 大小，语义不变；type index 的 overlong 保留以不破坏 relocation 目标）。本次共 patch 103 处，工作副本 SHA-256 `173296418f…`。该副本写入输出目录，不改动源 WASM。

## 4. 对局口径

| 项 | 值 |
|---|---|
| 引擎 | VERA20K `sim-bench`，fast profile（`…/owned-worktrees/1cd1e4a5ab9c9602/fast/sim-bench.exe`） |
| Bot | SkyLyn America，WASM 工作副本 `173296418f…`，`--bot 1=…`，computer seat 1 |
| 对手 | 其余席位 computer seat 2，`--original-ai 2 --difficulty hard`，国家逐一取引擎支持的 10 国 |
| 地图 / 种子 | 固定 `Arena.mmx` / seed `20414`（0x00004FBE）；该图已验证容纳 2 个电脑席位 |
| 参数 | `--ticks 200000`，无起始资金注入；并发 4 jobs |
| 判定 | `Computer1 defeated=true` = lost；`Computer2 defeated=true` = won；bot 停用/超时/启动失败单列 |

脚本：`tools/country_challenge.py`（`run` / `report` 子命令）。每次 `run` 要求新的空 `--out` 目录，可反复执行；`--opponents` 可只跑单个国家用于快速复测；`report` 可从 `results.csv` 重算汇总。产物在 `target/country-challenge-r12/`（被 gitignore，不进提交）。

## 5. 结果（2026-12-18）

10 场全部正常分出胜负，无 `launch_error`、无 `bot_stopped`、无超时。SkyLyn America **0 胜 10 负**：

| 对手 | 结果 | SkyLyn 建成 | 对手建成 | 墙钟 |
|---|---|---:|---:|---:|
| america | lost | 29 | 53 | 139.3s |
| korea | lost | 33 | 69 | 128.0s |
| france | lost | 21 | 39 | 128.4s |
| germany | lost | 21 | 42 | 117.5s |
| greatbritain | lost | 43 | 81 | 128.7s |
| libya | lost | 11 | 38 | 114.9s |
| iraq | lost | 40 | 97 | 137.8s |
| cuba | lost | 11 | 38 | 115.0s |
| russia | lost | 15 | 48 | 114.2s |
| yuri | lost | 27 | 82 | 122.6s |

每局 SkyLyn 建成数都显著低于对手（约为 30–55%），与既有 V41 dev 120 诊断的 0% 胜率方向一致，但本轮口径更干净（同图同种子、无地图容量错误、单 bot 席位）。`bot_audit` 全 0，未使用加钱/跳过前提/即时生产等作弊接口。

## 6. 口径提醒与后续

- 这是诊断对照，不是公平配对：seat 1 初始资金 10000、seat 2 原版 AI 50000；席位初始化与 V41 `autoplay-match`（玩家席位注入 10000、单对手）不同，不能直接与 V41 历史胜率做迁移比较。
- R12 文档把 release 标记为 blocked（部署、修复/占领/运输、>512 实体、Copilot 细粒度交接等未完成）；本次只验证「源码可编译 + 固定对局可运行」，不代表这些能力已达标。
- 建议后续：若要检验 R12 的战术/经济改动是否改善胜负，应做配对（candidate vs reference WASM）并独立核对开局状态与资源哈希；单纯同种子对原版 AI 只能看绝对表现趋势。

## 7. 原版 autoplay-v4 基准对照（2026-12-18）

同一地图/种子/难度/资金条件下，原版 `autoplay-v4`（native `autoplay-match HEAD cd3087b954`）跑同一组国家：**9 胜 0 负 1 crash**（iraq 场触发引擎 `sim_object_admission.rs:642` 占用断言，确定性复现），决定局胜率 100%。对照本轮 SkyLyn R12 的 0 胜 10 负，差距非常明确。两者工具链与席位注入方式不同，不是同代码 A/B；详见 `E:/Projects/vera20k-autoplay-v4/autoplay-runs/country-challenge-baseline/REPORT.md`。

## 8. M20 migration-II 后续对照（2026-12-18）

再下一轮 M20（migration-II）合并后，用与本文完全相同的地图/种子/席位口径跑同一组十国：M20 **0 胜 10 负，且 10 场全部建成 0 / 花费 0**——相较 R12（建成 11–43）出现功能性倒退。根因是 M20 新增的矿物观测隔离门 `native_mineral_view_available() = !AUTONOMOUS`：Bot 恒为 autonomous，所有依赖矿区观测的经济/扩张动作被 quarantine，Bot 完全不发展。该设计在 M20 交付包中标注 S3（实战）NOT_RUN，本轮实测首次证实其效果。详见 [`country-challenge-m20.md`](country-challenge-m20.md)。
