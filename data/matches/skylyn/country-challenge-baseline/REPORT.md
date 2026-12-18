# 原版 autoplay-v4 十国基准（与 skylyn R12 对照）

本报告记录原版 `autoplay-v4` 在 `Arena.mmx` / seed `20414` 固定条件下，用美国（America）作为本地 autoplay 阵营挑战其余国家的基准结果，并与 `skylyn-vera20k` 的 R12 集成候选 WASM bot 结果对照。两次测试都用同一张地图、同一种子、同一 tick 预算与同一难度，但**工具链与 bot 实现不同**，只能作为诊断对照，不能视为同一套代码的公平 A/B。

## 测试口径

| 项 | 原版 autoplay-v4（本基准） | skylyn R12（对照） |
| --- | --- | --- |
| 工具 | `autoplay-match.exe`（native，dev profile） | `sim-bench.exe` + SkyLyn bot WASM |
| Binary / WASM | `893d88787c8e089…`（HEAD `cd3087b954`） | run copy `173296418fab0d7d…`（source `d436126f2dba…`） |
| 本地阵营（seat 1） | America，原生 autoplay policy | America，SkyLyn bot WASM |
| 对手（seat 2） | 原版 AI，`difficulty=hard` | 原版 AI，`difficulty=hard` |
| 地图 / 种子 | `Arena.mmx` / `20414` | `Arena.mmx` / `20414` |
| tick 预算 | 200000，`per_frame=512` | 200000（WASM bot） |
| 初始资金 | 本地 10000 / 电脑 50000 | seat1 10000 / seat2 50000 |
| 判定 | `autoplay-match: won/lost at tick N` | `Computer1/2 defeated=` |

命令与解析写在 `tools/country_challenge_baseline.py`，原始日志、CSV、JSON 都在本目录。

## 结果

- 原版 autoplay-v4：**9 胜 0 负 1 crash**，决定局胜率 **100%**。
- skylyn R12（对照）：**0 胜 10 负**，胜率 **0%**。

| 对手国家 | autoplay-v4 结果 | a4 建成（己/敌） | a4 结束 tick | skylyn R12 结果 | skylyn 建成（己/敌） |
| --- | --- | --- | --- | --- | --- |
| america | 胜 | 356 / 2 | 86201 | 负 | 29 / 53 |
| korea | 胜 | 338 / 3 | 78877 | 负 | 33 / 69 |
| france | 胜 | 345 / 0 | 90058 | 负 | 21 / 39 |
| germany | 胜 | 379 / 1 | 86145 | 负 | 21 / 42 |
| greatbritain | 胜 | 315 / 7 | 81649 | 负 | 43 / 81 |
| libya | 胜 | 280 / 0 | 45841 | 负 | 11 / 38 |
| iraq | **crash** | 159 / 58 | ~41675（panic） | 负 | 40 / 97 |
| cuba | 胜 | 362 / 1 | 51883 | 负 | 11 / 38 |
| russia | 胜 | 290 / 0 | 48556 | 负 | 15 / 48 |
| yuri | 胜 | 245 / 2 | 122747 | 负 | 27 / 82 |

## iraq 场的 crash（确定性引擎 bug）

原版 autoplay-v4 在 iraq 场没有分出胜负，而是在 tick ≈ 41675 触发引擎断言：

```
thread 'main' panicked at src/sim/world/sim_object_admission.rs:642:13:
cell-marked entity 2062 missing occupancy at (47, 66)
```

- 该断言来自上游提交 `1320b37c7d`（2026-11-29，"Hand the remaining world functions the owners they use"），是 `debug_assert!` 的占用格一致性检查。
- 原跑和单场补跑都在**同一实体、同一格、同一 tick、同一建成数（159/58）**复现，是确定性的，不是偶发或并发问题。补跑日志见 `../country-challenge-baseline-iraq-retry/`。
- 这是**引擎侧 occupancy 一致性 bug**，与 autoplay policy 决策无关；dev profile 才会触发（release/fast 下 `debug_assert!` 不编译）。
- 统计上把它单列为 `crash`，不计入胜负；即使把它当作败场，autoplay-v4 仍是 9 胜 1 负。

## 解读与限制

1. **这是基准，不是同一套代码的 A/B。** 原版 autoplay-v4 是长期迭代的 native policy；skylyn R12 是刚集成、未在本引擎里充分验证的 WASM bot。两者通过不同工具进入引擎（native seat vs WASM bot seat），`per_frame` / WASM budget 等调度口径也不同，不能据此得出"R12 变弱"的因果结论。
2. **可以确定的：** 在完全相同的地图、种子、难度与资金条件下，当前 fork 的 autoplay policy 能稳定击败原版 hard AI（9/9 决定局），而 R12 WASM bot 全败。这给出了一个明确的能力基线：任何声称"R12 已达到原版水平"的判断都需要先解释这 9:0 与 0:10 的差距。
3. **下一步（若要做公平 A/B）：** 用同一工具（native `autoplay-match` 或同一版 `sim-bench`）、同一席位注入方式、同一 policy 开关，只切换 candidate/reference 两份实现，并独立核对开局状态与资金；同时单独跟踪并修复 `sim_object_admission.rs:642` 的 occupancy 断言。
