# data/ · 对局基线数据与归档清单

本目录保存对局基线数据的**索引与统计**，以及全历史文档的导出清单。

## 内容

| 文件 | 作用 |
|---|---|
| `autoplay-docs-manifest.json` | vera20k-autoplay 全历史 autoplay 文档逐篇来源清单（114 篇：来源提交、最后改动提交、日期、持有分支） |
| `data/matches/MANIFEST.json` | 对局数据逐文件索引（路径、字节数、被跳过的大文件清单） |
| `data/matches/SUMMARY.json` | 从 28 个 csv 汇总的对局结果统计（共 2534 场：won 1200 / lost 699 / wallclock 345 / timeout 50） |
| `data/matches/README.md` | 对局数据归档说明 |

## 数据本体

结构化数据（`.json` / `.jsonl` / `.csv`，共 2462 个文件、约 9MB）已随仓库入库，位于 `data/matches/autoplay-results/` 与 `data/matches/autoplay-runs/`。

逐局完整 `.log`（约 2.7GB）与 `.zip/.rar` 压缩包因体积未入库，仅在 `MANIFEST.json` 的 `large_files_skipped` 登记原始路径与大小。完整基线数据（含全部 log 与原始压缩包，约 623MB 归档包/约 3.1GB 原始）已单独整理为 `skylyn-baseline-data.zip` 本地归档，不进 GitHub。

> 这些数据是历史 AutoPlay 版本的对局产物，供复盘与回归对照，不直接代表当前 SkyLyn 五层架构的行为。