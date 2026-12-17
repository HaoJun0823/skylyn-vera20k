# 120 场对局基线测试 · 脚本与规则

本目录归档从 VERA20K AutoPlay 移植来的「120 场对局回归测试」全套基线资产：一个 runner 脚本和一份固定 manifest。SkyLyn 用同一套种子、同一套参数、同一个判定口径跑对局，以便与 AutoPlay v4 的历史基线做可复现的对照。

归档不代表 SkyLyn 五层架构的结论，现行设计以 `docs/ARCHITECTURE.md`、`docs/FIVE_LAYERS.md` 为准。本文只描述基线测试「怎么测、按什么判」，不描述被测实现内部。

## 1. 资产清单与落点

| 资产 | 项目内路径 | 来源（vera20k-autoplay-v4） | SHA-256 |
|---|---|---|---|
| Runner | `tools/autoplay_benchmark.py` | `tools/autoplay_benchmark.py` | `ed3f15f8d9f2dde179066ebdde8d18de8b7a0841e5c1fbb7dafa9b3c1bb6c723` |
| Manifest / 规则 | `autoplay/benchmarks/v41.json` | `autoplay/benchmarks/v41.json` | `e012c60198f66ae3560ba929fd58cc722b6757015209b50b7cc19978a6991d10` |

- 两个文件均为**原样复制**，迁移前后哈希一致；脚本只依赖 Python 标准库，3.10+ 可运行。
- 脚本用 `ROOT = Path(__file__).resolve().parents[1]` 定位项目根，默认 manifest 为 `<root>/autoplay/benchmarks/v41.json`。因此脚本必须留在 `tools/`、manifest 必须留在 `autoplay/benchmarks/`，两者相对位置不可拆散或单独移动，否则默认路径失效（可用 `--manifest` 显式覆盖，但对照时不要这么做）。
- Manifest 记录 `baseline_commit = ff55d1105`，`archive_sha256 = 13a8df5d5ede59bc2bdf803e5bbfb345d1d956ae76d2238915274c44ac403e7b`。这是**历史 V41 CSV + 日志头导出的证据基线**，不是某次真实构建的运行凭据：原始可执行文件、零售素材哈希和生效默认值当时不可用（见 manifest 的 `provenance`）。对照时要把它当参照系，不要当成受控 A/B 的另一条臂。

## 2. 「120 场」到底指什么

Manifest 里有固定的 1102 个 case（`seed` / `map` / `local` 国家 / `opponent` 国家 / `baseline` 历史结果），预切成四个套件：

| 套件 | 场数 | 用途 |
|---|---|---|
| `smoke` | 24 | 快速冒烟，开发期默认 |
| **`dev`** | **120** | **日常回归口径，即这里的「120 测试」** |
| `holdout` | 982 | 留出集，`dev` 之外的全部种子，防止对着调参过拟合 |
| `all` | 1102 | 全集 |

`dev` 的 120 个种子不是随手取的：先固定 12 个诊断锚点种子，再按 `early` / `late` / `win` / `unresolved` 四类均衡补齐到每类 30 个，在补齐时用国家/地图计数的多样性打分、种子哈希做稳定决胜。规则写在 runner 的 `select_suites()`；**不要手写种子表替换**，否则失去分层均衡意义。

> 常见的坑：`--suite all` 是 1102 场，不是 120 场。要跑 120 场必须用 `--suite all --stage dev`（`dev` 是全集的一个子集视图）。只写 `--suite dev` 会把 manifest 的 `dev` 列表当作目标全集，`compare` 阶段能配对的数量会不同。约定用法是 `--suite all --stage dev`。

## 3. 固定参数（manifest `config`）

每局由 runner 拼出的 `autoplay-match` 命令行参数固定为：

| 参数 | 值 | 含义 |
|---|---|---|
| `ticks` | 200000 | 模拟 tick 上限 |
| `per_frame` | 512 | 每帧推进 tick 数 |
| `progress` | 1800 | 进度上报间隔 |
| `difficulty` | hard | 难度 |
| `opponents` | 1 | 对手数量 |
| `credits` | 10000 | 初始资金 |
| `units` | 0 | 初始单位 |
| `wall_seconds` | 3600 | 单局墙钟超时（秒） |
| `expected_opening` | `[10000, 50000, 1, 1]` | 开局四项里程碑的期望值 |

`country` 和 `opponent` 逐 case 取自 manifest，`map` 和 `seed` 同理。`--ai-profile original` 会额外要求单对手，并给被测程序追加 `--profile-receipt --original-ai 1`，用于校验对手确实跑原版 AI 而非 VERA AI——**SkyLyn 做 v4 对照时必须带这个参数**。

## 4. 运行

前置条件：一份新构建的被测可执行文件、一份安装了零售素材的 RA2 目录（路径写进 `RA2_DIR` 或 `--ra2-dir`）、源码外的一个全新 run 目录。

```bash
cd <skylyn-vera20k>
python -B -m tools.autoplay_benchmark run \
  --suite all --stage dev \
  --run-dir target/autoplay-results/<批次名> \
  --label <版本描述> \
  --binary <绝对路径>/autoplay-match.exe \
  --ra2-dir "$RA2_DIR" \
  --jobs 16 \
  --ai-profile original
```

运行约束（均来自 runner 实现）：

- `--suite all --stage dev`：120 场。`--stage` 只跑该子集；后续阶段用同一 run 目录会复用已落盘的收据（`results/<seed>.json`），**断点续跑只补未完成局**。run 目录有 `RUNNING.lock`，强杀之后先确认无存活 worker 再手动删锁，不要猜进程归属。
- `--binary` 必须是显式的、 freshly built 的可执行文件；runner 不隐式构建，也不接受拿历史记录当本次结果。它会把二进制 SHA、manifest SHA、runner SHA、零售素材文件指纹、Git HEAD、工具链版本等写进 `run.json`。
- `--jobs` 默认 16；并发逐局落盘，每局一份 `logs/<seed>.log` + `results/<seed>.json`，汇总在 `results.csv`。
- `--ai-profile original` 校验原版 AI 收据；收据缺失或不匹配时，该局 outcome 被强制降级为 `protocol_error`。
- 逐局策略开关通过环境变量传入（`AUTOPLAY_P3_STANDOFF` 等），取值只能是 `0`/`1`，且原样记入 `run.json` 的 `performance_env`。做 P3 A/B 时这些环境变量是配对身份的一部分。

## 5. 判定口径（runner `classify()`）

一局是否有效、胜负如何，**只看程序输出的日志**，不看内部状态：

1. 头部必须恰好一条 `autoplay-match: ... on <map>, seed <seed>, <ticks> ticks, <per_frame> per frame`，且 map/seed/ticks/per_frame 与 case 完全一致。
2. 结尾必须恰好一条 `autoplay-match: (won|lost|timeout) at tick <tick>`，tick 在 `[0, config.ticks]`，timeout 还必须落在终局 tick。
3. 开局四项 census 必须与 `expected_opening` 一致（`opening_matches`）。
4. 墙钟超时且头部/开局有效 → `wallclock`；进程非零退出 → `crash` 或 `nonzero_exit`；进程正常但协议不满足 → `protocol_error`。

结果分类固定八类：`won`、`lost`、`timeout`、`wallclock`、`crash`、`nonzero_exit`、`protocol_error`、`launch_error`。**只有前四类计入胜负统计**，且必须通过 profile / P3 策略收据校验，否则降级为 `protocol_error`。

## 6. 对照（`compare`）

```bash
# A. 与历史 V41 基线比（默认，非受控）：注意旧二进制/素材哈希不可用
python -B -m tools.autoplay_benchmark compare \
  --suite all --stage dev --run-dir <批次> --output pair.csv

# B. 两次同配置受控 A/B：--before 指向另一 run 目录
python -B -m tools.autoplay_benchmark compare \
  --suite all --stage dev --run-dir <after批次> --before <before批次>
```

- 配对逐种子进行：缺失、任一局非有效结果（`protocol_error` 等）、`opening_matches` 为假、或受控模式下 `launch_config` 不一致，都会进 `missing` / `errors` / `opening_drift` 并从配对里剔除，不会被当成「输」。
- 输出：胜负迁移矩阵、`decided_win_rate`（won / (won+lost)）、`all_win_rate`（won / 有效局数）、`early_losses`（lost 且 tick < 30000）、以及 `lost->won` / `won->lost` 种子清单。
- 受控 A/B 必须用 `--before`，runner 会校验两次的 manifest SHA 和配置身份一致；Git HEAD 不同会告警。P3 各策略的 A/B 有专门开关（`--p3-ab` 等），要求同一二进制、profile 收据和 P3 规则哈希一致，防止把策略变化以外的因素算进效应。
- 口径提醒：历史 V41 未记录实际二进制/素材哈希，且报告用 16 jobs；`wallclock` 类结果不可直接跨机器比。SkyLyn 自己的长跑（sim-bench + bot WASM，见 `TEST_AGENT.md`）与本基线是两套不同实现，对照属于诊断性 / S3 受控证据，报告时要说明席位初始化、对手、阵营、出生点、合法视野是否对齐。

## 7. 用 SkyLyn Bot WASM 跑同一批 120 场（诊断口径）

`tools/wasm120.py` 是另配的驱动：它复用第 1 节 manifest 的 `dev` 120 个 case（同样的种子 / 地图 / 国家对），但把被测对象从 native `autoplay-match.exe` 换成编译好的 Bot WASM，经 VERA20K 引擎的 `sim-bench --bot` 加载。

```bash
cd <skylyn-vera20k>
python -B tools/wasm120.py run --out target/wasm120-dev-full --jobs 16
python -B tools/wasm120.py report --out target/wasm120-dev-full   # 由 results.csv 重算汇总
```

- 被测 WASM 默认 `adapters/vera20k-bot/target/wasm32-unknown-unknown/release/skylyn_bot.wasm`；引擎用 `E:/Projects/vera20k/.../fast/sim-bench.exe`（fast profile）。可用 `--wasm` / `--sim-bench` / `--ra2-dir` / `--ticks` / `--timeout` 覆盖。
- 席位映射：WASM 坐 computer seat 1，case 的 `local` 国家给它；case 的 `opponent` 国家给 seat 2，由 `--original-ai 2 --difficulty hard` 驱动原版 AI。国家名从小写转驼峰（`greatbritain` → `GreatBritain`）。单局 `--ticks 200000`。
- 胜负取自引擎收尾的 `computer Computer1/2 ... defeated=` 行：`Computer1` 败、`Computer2` 胜记为 `lost`，反之 `won`，都未败记为 `unresolved`。同时记录 `built` / `units_lost` / `spent` / WASM 是否被宿主停用（`stopped`、`reason`）和 WASM 的 SHA-256。
- 每局日志落在 `<out>/<seed>.log`，结果在 `<out>/results.csv`，汇总在 `<out>/summary.json`。

**这不是第 4 节的等价替换，不能与 V41 历史数字直接配对**，差异必须随结果一起报告：

1. **席位不同**：V41 是「玩家席位 autoplay vs 1 个电脑对手，注入 10000 初始资金」；这里两个席位都是电脑，无初始资金注入，开局资源不同。
2. **胜负口径不同**：V41 有 `won/lost/wallclock/timeout` 并看 census；sim-bench 跑满 tick 未分胜负统一记 `unresolved`，没有 `wallclock` 类别。
3. **地图容量**：23 张 dev 地图里有 5 张（`Barrel/Deadman/Dustbowl/EB3/NewHghts`）按原版大厅规则只容纳 1 个电脑席位，`--computers 2` 会直接报 `admits at most 1 computer houses` 并以 `unresolved` 记入——共 29 个 case。若要用 `--houses` 让玩家席位参战，对手会变成脚本 army AI 而非原版 AI，口径更不一致，因此默认不这么做，报告中须把这批单独列出。
4. **WASM 停用**：若 `stopped=yes`，该局结果无效，需按 `reason` 记为故障而非胜负。

## 8. 维护

- 基线文件是冻结参照：规则口径与历史数据不要随手改。确需扩展时，更新本文第 1 节的哈希表与 `config` 说明，并说明新口径与 V41 不可直接配对的原因。本套脚本/manifest 属运行资产，不列入 `data/autoplay-docs-manifest.json`（该清单只记历史文档）。
- 让被测实现输出符合第 5 节头部/结尾/census 契约的日志，这套 runner 无需改动即可复用；否则要改的是适配层，不要改 runner 的判定逻辑来迁就某个实现。
- 运行产物（日志、CSV、录像）留在被忽略的 `target/`、`runs/` 等目录，不进提交。
