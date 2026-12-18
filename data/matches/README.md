# 对局数据归档

三轮诊断测试与历史 AutoPlay 对局数据的统一归档。用户要求：**保持原始文件、不做 SQLite**，因此这里只做目录整理、索引与统计，不改动数据内容。

## 目录结构

```
data/matches/
├── README.md / SUMMARY.json / MANIFEST.json   # 索引与统计
├── skylyn/                                    # 四轮 SkyLyn 相关诊断测试（2026-12-17/18）
│   ├── wasm120/                               # 第一轮：Bot WASM 跑 V41 dev 120 场
│   ├── country-challenge-r12/                 # 第二轮：R12 集成候选，America 对十国
│   ├── country-challenge-baseline/            # 第三轮：原版 autoplay-v4 十国基准（对照）
│   └── country-challenge-m20/                 # 第四轮：M20 migration-II，America 对十国（0 建造）
├── legacy/                                    # 原 autoplay-results，全部为 legacy autoplay-match.exe 产物
│   ├── 26 个历史批次                          # 原 15 个批量 run + runs/ 下 11 个批次（ap010/ap019/r5a–r5f/p3/p31/integration），已平铺同级
│   │   v48/ v52/ v55/ v66/ v93-r3/ u5/ u25/ rc11*/ rc12*/ upstream147*/ campaign-smoke/ ...
│   │   ap010*/ ap019*/ ap020r5*/ r5a–r5f*/ p3*/ p31*/ integration-original-ai-20261208/
│   └── misc/                                  # 原 autoplay-results 根目录散件（104 个）
└── (large_files_skipped 见 MANIFEST.json)     # .log/.zip/.rar 仅登记原路径，不搬运
```

## 四轮测试（skylyn/）

四轮都固定 `Arena.mmx` / seed `20414`（wasm120 为 V41 dev 120 个固定种子），bot 阵营 America，`difficulty=hard`。各轮的**工具、席位与判定口径不同，不能混算胜率**，详见各自 summary 与 `docs/legacy/vera20k-autoplay/`。

| 轮次 | 工具 / bot | 结果 | 录像 | 说明 |
|---|---|---|---|---|
| 第一轮 `wasm120/` | `sim-bench` + SkyLyn bot WASM，坐在电脑席位 | 120 场：lost 89 / launch_error 29 / bot_stopped 1 / timeout 1，决定局胜率 0% | 无（仅汇总 CSV/JSON） | 诊断，非公平配对；`final` 为最终汇总，`dev-full` 为全量首跑，`rerun` 为低并发补跑 |
| 第二轮 `country-challenge-r12/` | `sim-bench` + R12 集成候选 WASM，seat 1 | 10 场全败（0%），建成 11–43 vs 38–97 | ⚠ 无（仅 log，见 `NO_REPLAY.md`） | R12 源码合并后编译验证通过；WASM 经 tableidx LEB 规范化才能被引擎加载 |
| 第三轮 `country-challenge-baseline/` | native `autoplay-match`，seat 1 | 9 胜 0 负 1 crash，决定局胜率 100% | ⚠ 无（仅 log，见 `NO_REPLAY.md`） | **来自原版 autoplay-v4（非 WASM bot）**，见下方来源标注；iraq 场触发上游 `sim_object_admission.rs:642` 占用断言，见 `REPORT.md` |
| 第四轮 `country-challenge-m20/` | `sim-bench` + M20 migration-II WASM，seat 1 | 10 场全败（0%），**10 场全部建成 0 / 花费 0** | ⚠ 无（仅 log，见 `NO_REPLAY.md`） | 矿物观测隔离门（`native_mineral_view_available = !AUTONOMOUS`）使 Bot 零建造；源自 M20 交付包设计，非合并回归 |

> **录像要求（改造后）**：`tools/country_challenge.py` 从本次起要求每场必须录制录像
> （`replays/vs_*.json`，可被 `vera20k --replay-video` 渲染），缺录像的场次标记为
> `replay_missing`。上表四轮均为改造前的历史数据：三轮 1v10 只有 `vs_*.log` 文本日志，
> 已用 `NO_REPLAY.md` 标记，不能渲染为视频；`wasm120` 只有汇总 CSV/JSON。
> 录像为 sim-bench 的 frame-zero authored replay，可从帧零复现与渲染，但**不含 WASM bot
> 的决策序列**，bot 行为证据仍以 log 为准。

> **基线来源**：`country-challenge-baseline/` 来自**原版 autoplay-v4 的 native autoplay
> policy**（`autoplay-match.exe`，`tools/country_challenge_baseline.py`），不是本仓库的
> SkyLyn WASM bot；仅作诊断对照，不与 WASM 轮次混算胜率。详见目录内 `NO_REPLAY.md`。

四轮的关系：第二、三、四轮是同图同种子同国家的直接对照（9:1 / 0:10 / 0:10），但工具链与席位注入不同；第一轮是更大规模的 WASM 诊断。M20 相较 R12 出现功能性倒退（零建造），根因是 M20 主动隔离了 Bot 的矿区观测能力。若要公平 A/B，需同一工具、同一席位方式，只切换 candidate/reference。

## legacy/ 数据（历史 AutoPlay）

- **结构化原文件入库**：`.json` / `.jsonl` / `.csv` 及少量 `.py/.md/.txt/.lock`，见 `MANIFEST.json` 的 `sources.autoplay-results` 与 `sources.autoplay-runs` 的 `file_index`。两者现都归档在 `legacy/` 下（原 `runs/` 的 11 个批次已平铺到 `legacy/` 根目录，与其余 15 个批次同级）。
- **大文件仅登记不搬运**：`.log`（约 2.74GB）与 `.zip/.rar`（约 330MB）合计 2352 个，只在 `MANIFEST.json` 的 `large_files_skipped` 记录原始路径、字节数与修改时间。
- **misc/**：原 `autoplay-results` 根目录的 104 个散件（100 `.jsonl` + 2 `.py` + 1 `.txt` + 1 `.json`）。`.jsonl` 是 `autoplay_check` 工具的逐场诊断输出（字段含 `brain=assist`、seed、country、result、own/enemy 等），多为 2026-11-21/22 的早期实验；用户标记为来源不明，统一归档于此，不删除。
- 历史批次统计见 `SUMMARY.json`（2534 场：won 1200 / lost 699 / wallclock 345 / timeout 50）。

## 索引与统计

- `MANIFEST.json`：逐文件索引（路径、字节数）、被跳过的大文件清单、来源与归档路径。`sources` 三块：`autoplay-results`（E 盘来源，散件路径已加 `misc/` 前缀）、`autoplay-runs`（G 盘来源，`archived_path` 已指向 `legacy/`，runs 批次平铺）、`skylyn`（四轮结果）。
- `SUMMARY.json`：legacy 历史 2534 场的 outcome 汇总 + 四轮 skylyn 的单独统计（`by_round`），两者不混算。

> legacy 数据是历史 AutoPlay 版本的对局产物，供复盘与回归对照，不直接代表当前 SkyLyn 五层架构的行为。
