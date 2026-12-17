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

## 来源与出处

- `design|acceptance|history|optimization` 子类源自 `vera20k-autoplay` 仓库全分支全历史导出的 autoplay 文档（114 篇），原始来源逐篇记录在 [data/autoplay-docs-manifest.json](data/autoplay-docs-manifest.json)。
- `v1-implementation/` 是 SkyLyn VERA20K 开发仓库自身阶段记录，原位于 `docs/` 根目录，按主题归入此处。
- `data/` 的子文档对应对局基线数据（见 `data/` 内 README）。

## 维护说明

- 归档文档保持历史原貌，仅供考据；若与现行设计冲突，以现行文档为准。
- 新增历史资料按上述主题放入对应子类，并在 `data/autoplay-docs-manifest.json` 补充来源记录。