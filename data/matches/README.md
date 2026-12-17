# 对局数据归档

从两个历史目录整理的 AutoPlay 对局数据。用户要求：**保持 json 原文件、不做 SQLite**，因此这里保留原始文件结构，只额外生成索引与统计。

## 来源

两个历史来源目录已**合并归档在同一个 `autoplay-results/` 目录**下，来源标记保留在 `MANIFEST.json` 的 `source` 字段：

| 标记 | 原始路径 | 归档位置 |
|---|---|---|
| `autoplay-results` | `E:/Projects/vera20k-autoplay-v4/target/autoplay-results` | `autoplay-results/`（顶层：100 个早期 jsonl 诊断散件 + 15 个 E 盘批量 run） |
| `autoplay-runs` | `G:/Projects/_E_Projects/vera20k-autoplay-v4/autoplay-runs` | `autoplay-results/runs/`（11 个 G 盘批次，如 ap010/ap019/r5a–r5f/p3/p31/integration） |

## 入库内容

- **结构化数据原文件入库**：`.json` / `.jsonl` / `.csv`（以及少量 `.py/.md/.txt/.lock` 附带文件），共 **2462 个文件、8.9MB**，按上述归档位置保存。
- **大文件仅登记不搬运**：`.log`（约 2.74GB）与 `.zip/.rar`（约 330MB）合计 2352 个文件、3.01GB。这些是逐局完整日志与压缩包，体积过大，只在 `MANIFEST.json` 的 `large_files_skipped` 中记录原始路径、字节数与修改时间；需要时按原路径取用。

## 索引与统计

- `MANIFEST.json`：逐文件索引（路径、字节数），以及被跳过的大文件清单。`sources.autoplay-results.file_index` 覆盖 E 盘来源，`sources.autoplay-runs.file_index` 覆盖 G 盘来源（路径相对各自归档位置起算）。
- `SUMMARY.json`：从 28 个 csv 的 `outcome` 字段汇总的统计，`by_source.autoplay-results.runs` 为原 G 盘批次的统计。

### 对局结果概览

共 **2534 场**对局记录：

| 结果 | 场次 | 说明 |
|---|---|---|
| won | 1200 | 获胜 |
| lost | 699 | 失败 |
| wallclock | 345 | 到达墙钟上限，非胜负判定 |
| timeout | 50 | 到达 tick 上限，非胜负判定 |

分来源、分批次明细见 `SUMMARY.json` 的 `by_source`。

> 这些数据是历史 AutoPlay 版本的对局产物，供复盘与回归对照，不直接代表当前 SkyLyn 五层架构的行为。
