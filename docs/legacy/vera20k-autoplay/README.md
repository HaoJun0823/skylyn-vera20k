# vera20k-autoplay · 旧资料归档

本目录收纳 VERA20K AutoPlay 项目的历史文档与基线数据索引，按主题分子类，便于考据与回归对照。**归档不代表当前 SkyLyn 五层架构的结论**，现行设计以 `docs/ARCHITECTURE.md`、`docs/FIVE_LAYERS.md` 为准。

## 子类索引

| 子类 | 内容 | 文件数 |
|---|---|---|
| `design/` | 设计文档、规格、架构评审（AutoPlay 独立化评审稿、spec、matrix、任务拆解 T00–T07 等） | 26 |
| `acceptance/` | 验收与回归对照（acceptance、acceptance-v48、ap010-validation） | 3 |
| `history/` | 历史迭代过程（round-* 系列、plan、queue、session-close 等全历史导出） | 47 |
| `optimization/` | 性能与效率优化记录（optimization-v49/51/52、regression-recovery-v53、tactical-efficiency-v55） | 5 |
| `v1-implementation/` | SkyLyn V1 逐阶段实现记录与迁移清单（V1_IMPLEMENTATION_01–87、MIGRATION_INVENTORY_58–87） | 111 |
| `data/` | 对局基线数据索引与全历史文档导出清单（MANIFEST/SUMMARY + 归档说明） | 索引 |
| [`baseline-120.md`](baseline-120.md) | **120 场对局基线测试**的脚本与规则说明：资产落点、`dev` 120 种子口径、固定参数、运行/判定/对照方法、Bot WASM 跑法 | 1 |
| [`wasm120-diagnostic-run.md`](wasm120-diagnostic-run.md) | Bot WASM 首次跑 V41 dev 120 场的**诊断结果**：分类统计、地图容量错误、WASM 操作预算超限 | 1 |
| [`country-challenge-r12.md`](country-challenge-r12.md) | R12 集成源码合并、编译验证、WASM 兼容性修复，及固定地图/种子「美国对十国」对局结果 | 1 |
| [`country-challenge-m20.md`](country-challenge-m20.md) | M20 migration-II 合并、编译验证（含 2 个上游失败测试说明），及同口径「美国对十国」实测：矿物隔离门导致 Bot 零建造、0 胜 10 负 | 1 |

## 来源与出处

- `design|acceptance|history|optimization` 子类源自 `vera20k-autoplay` 仓库全分支全历史导出的 autoplay 文档（114 篇），原始来源逐篇记录在 [data/autoplay-docs-manifest.json](data/autoplay-docs-manifest.json)。
- `v1-implementation/` 是 SkyLyn VERA20K 开发仓库自身阶段记录，原位于 `docs/` 根目录，按主题归入此处。
- `data/` 的子文档对应对局基线数据（见 `data/` 内 README）。
- `baseline-120.md` 配套的 runner（`tools/autoplay_benchmark.py`）与 manifest（`autoplay/benchmarks/v41.json`）从 `vera20k-autoplay` 原样复制，属运行资产而非历史文档，哈希记录在 [baseline-120.md](baseline-120.md) 第 1 节。

## 维护说明

- 归档文档保持历史原貌，仅供考据；若与现行设计冲突，以现行文档为准。
- 新增历史资料按上述主题放入对应子类，并在 `data/autoplay-docs-manifest.json` 补充来源记录。