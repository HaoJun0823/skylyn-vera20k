# Bot WASM 跑 V41 dev 120 场 · 诊断结果

本文记录第一次用 SkyLyn Bot WASM 跑 V41 `dev` 120 个 case 的实际结果。跑法与口径见 [baseline-120.md 第 7 节](baseline-120.md#7-用-skyln-bot-wasm-跑同一批-120-场诊断口径)。**这是诊断对照，不是与 V41 历史基线的公平配对**，席位初始化、初始资金、对手控制方式和胜负判定都不同，不能直接比胜率。

## 运行身份

| 项 | 值 |
|---|---|
| 引擎 | VERA20K AutoPlay fork `cd3087b954`，`sim-bench` fast profile |
| Bot WASM | `skylyn_bot.wasm` SHA-256 `30865e848a9af8fbf7334a7ccfb1e879761ff0d3f49f87321b110023ed630a92` |
| 对手 | computer seat 2，`--original-ai 2 --difficulty hard` |
| 参数 | `--ticks 200000`，国家逐 case 来自 V41 manifest |
| 并发 | 主批次 16 jobs；超时局补跑 4 jobs |
| 时间 | 2026-12-17 |

## 结果

120 个 case 的分类：

| 分类 | 场数 | 说明 |
|---|---:|---|
| `lost` | 89 | Bot 席位被原版 AI 击败，分出胜负 |
| `won` | 0 | 无 |
| `launch_error` | 29 | 5 张地图按原版大厅规则只容纳 1 个电脑席位，`--computers 2` 被拒 |
| `bot_stopped` | 1 | seed 20342：WASM 超出单帧操作预算被停用，原生 AI 接管（见下） |
| `timeout` | 1 | seed 20607：单跑 900 秒仍未结束 |

- **分出胜负的 89 局，Bot 全败**，bot 胜率 0%（89 局里）。
- V41 历史基线在同样的 120 个 seed 上是 60 负 / 30 胜 / 27 wallclock / 3 timeout。二者口径不同，这里只并列陈述，不做迁移或配对。
- Bot 在这 89 局合计建成 4603 项、损失 6157 个单位；单局普遍是建成数、花费都低于对手，终局己方建筑归零。

`launch_error` 的 29 局全部来自 5 张地图：`Barrel.mmx`（13）、`Deadman.mmx`（13）、`Dustbowl.mmx`（1）、`EB3.mmx`（1）、`NewHghts.mmx`（1），错误为 `admits at most 1 computer houses beside the local one`。这些局未产生 Bot 行为数据。

## 异常：WASM 操作预算超限

seed 20342（Tsunami.mmx）在第 79306 帧被宿主停用：

```
the bot skylyn_bot.wasm on seat 2 stopped in on_frame: exceeded its operation budget;
the native AI takes over its house
```

该局记录 `ops_max=431775`、`ops_p99=356964`、`domains=0x0`。这是运行时故障，不计入胜负；其余 119 局里 WASM 未被停用（`stopped=no` 或启动即失败）。

## 口径提醒

1. 主批次 16 jobs 下有 12 局撞上 600 秒墙钟超时；补跑时降到 4 jobs，其中 11 局在 150–250 秒内正常分出胜负，说明主批次的超时是并发争抢所致，不是对局本身卡死。仅 seed 20607 单跑 900 秒仍未结束，保留为 `timeout`。
2. V41 的 `autoplay-match` 给玩家席位注入 10000 初始资金；sim-bench 两个席位都是电脑，无此注入。开局资源差异会显著影响经济与战损。
3. V41 的 `won/lost/wallclock/timeout` 依赖 census 与开局里程碑校验；sim-bench 跑满 tick 未分胜负统一记为 `unresolved`，本报告的重解析把它与墙钟超时合并记为 `timeout`。
4. 若改用 `--houses` 让容量 1 的地图也开满席位，对手会变成脚本 army AI 而非原版 AI，口径更不一致，因此这 29 局保持为未运行。

## 产物

- `target/wasm120-dev-full/`：主批次 120 局日志、`results.csv`、`summary.json`
- `target/wasm120-rerun/`:12 个超时局的补跑日志
- `target/wasm120-final/`：合并后的最终 `results.csv` 与 `summary.json`（上述数字的来源）
- `tools/wasm120.py`：驱动脚本（`run` / `report` 子命令）

运行产物都在被 gitignore 的 `target/` 下，不进提交；脚本在 `tools/`。
