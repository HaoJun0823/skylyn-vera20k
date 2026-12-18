# M20 竞技场 1v10：固定地图/种子，America(Bot) 对十国

本文记录 SkyLyn **M20（migration-II）** 集成后，在固定竞技场地图、固定种子下，用 SkyLyn Bot（America）挑战其余十国原版 AI 的实测结果，并与前两轮（R12、原版 autoplay-v4 基准）对照。

## 1. 本次范围与来源

- 源码：`skylyn-migration-II-M20-source.zip`（M19 base SHA `adc4b77e…`，M20 为其上的 7 文件源码改动 + 内置报告）。
- 合并策略：只合并关键 Rust 代码（`src/`/`adapters/`/`tests/`/`Cargo.toml`）与内置开发报告（`migration2/`、M20 验收脚本）；zip 内较老的 `data/matches` 未应用，保留了本仓库已整理的归档结构。
- 合并后 `src/` 与 `tests/` 与交付 zip **逐字节一致（0 差异）**，M20 的 7 个改动文件（含矿物隔离门控）均落地。
- 提交：`25fc4c0`（已推送 origin/master）。

## 2. 编译验证

- `cargo test --locked --all-targets`：库代码与绝大多数集成测试通过；**2 个测试失败**，均在 `tests/runtime_m13.rs`：
  - `m13_native_ready_releases_only_matching_paid_line_without_district`
  - `m13_repair_quote_reserve_and_departure`
- 这 2 个失败是 **M20 交付包自身的问题**：其报告 `migration2/M20.md` 明确标注 S1（compile）/S2/S3（实战）为 `NOT_RUN`，并写明「此验证不会编译 Rust；本环境 cargo/rustc 不可用」。由于本仓库 `src/`+`tests/` 与 zip 逐字节一致，失败并非本次合并引入。
- 4 个 R12-only 遗留测试（`runtime_counter.rs`、`runtime_tactics.rs`、`runtime_economy_roles.rs`、`round11_authority.rs`）引用了 M20 已移除的旧 API，为使套件可编译，已移出 `tests/`（备份在 `target/m20-merge-backup/`）。
- Bot WASM 构建成功；引擎加载前需做 `call_indirect` table index LEB 规范化（135 处，等长改写），与 R12 同一兼容性处理。

## 3. 测试口径

与前两轮完全对齐，便于直接对照：

| 项 | 值 |
|---|---|
| 工具 | `sim-bench`（v41 引擎），Bot 坐电脑席位 1 |
| 地图 / 种子 | `Arena.mmx` / `20414` |
| Bot | SkyLyn Bot WASM，固定 America，source SHA `b7552787…` |
| 对手 | seat 2 原版 AI，`difficulty=hard`，国家逐一取十国 |
| ticks / 判定 | 200000；`defeated` 字段分胜负 |

脚本：`tools/country_challenge.py`（`run`/`report`，可反复、可单国补测）。原始数据：`data/matches/skylyn/country-challenge-m20/`。

## 4. 结果：M20 **0 胜 10 负**，全部零建造

| 对手 | 结果 | Bot 建成 | Bot 花费 | 对手建成 | 墙钟 |
|---|---|---:|---:|---:|---:|
| america | 负 | 0 | 0 | 56 | 136.5s |
| korea | 负 | 0 | 0 | 46 | 123.7s |
| france | 负 | 0 | 0 | 46 | 126.5s |
| germany | 负 | 0 | 0 | 42 | 127.1s |
| greatbritain | 负 | 0 | 0 | 44 | 129.3s |
| libya | 负 | 0 | 0 | 66 | 132.7s |
| iraq | 负 | 0 | 0 | 61 | 131.6s |
| cuba | 负 | 0 | 0 | 61 | 127.5s |
| russia | 负 | 0 | 0 | 37 | 127.8s |
| yuri | 负 | 0 | 0 | 49 | 131.4s |

一致性核查：10 场全部 `frames=200000`、`stopped=no`、`bot_audit` 全 0（无加钱/无跳过前置/无瞬时生产），`errors=[]`。Bot 在正常运行、无作弊，但**没有任何建造或花钱行为**，资金始终为初始 10000。

## 5. 根因：M20 的矿物观测隔离（设计如此，非 bug）

M20 相对 M19 的核心改动是一个「能力隔离」安全门（`adapters/shared/host.rs`）：

```rust
// Bot 视角 reader 的 gate 为 None；seen_by 只是视角，不是 cell ACL。
// 不要从原始动态地图事实推导矿区目标/矿量。
fn native_mineral_view_available() -> bool {
    !AUTONOMOUS   // Bot（autonomous）模式下恒为 false
}
```

该函数在 `economy_ops.rs`/`expansion.rs`/`long_game.rs`/`mobility.rs`/`service.rs` 中被用于**屏蔽一切依赖矿区观测的报价与动作**。由于竞技场 Bot 恒为 AUTONOMOUS，这个门恒关，于是：

- 矿厂选址/矿车调度/分区扩张/长途经济投影全部被 quarantine → Bot 不产生任何建造与采购订单；
- 结果就是 0 建成、0 花费、坐以待毙。

M20 报告把 ECO05/ECO09（相关默认能力）标为 `QUARANTINED`，并明确这是「temporary capability quarantine, not a gameplay preference」，原因是「动态矿区观察证据不够 / Bot 原生视角合同有实质缺口」。**本轮实测证实了这个隔离在固定引擎上的真实效果：Bot 完全丧失经济发展能力。** 这不是合并引入的回归，而是 M20 当前设计的直接后果；M20 报告本身也把实战（S3）标为 NOT_RUN，尚无重开该门的安全 API。

## 6. 三轮对照

| 轮次 | Bot | 建成(己/敌, 代表值) | 结果 | 说明 |
|---|---|---|---|---|
| R12 十国 | R12 WASM | 11–43 / 38–97 | 0 胜 10 负 | 能发展，但明显落后原版 AI |
| **M20 十国** | **M20 WASM** | **0 / 37–66** | **0 胜 10 负** | 矿物隔离门使 Bot 零建造 |
| autoplay-v4 基准 | native autoplay policy | 245–379 / 0–7 | 9 胜 1 crash | 原生策略，完全不同工具链 |

**口径提醒**：三轮都是诊断对照，不是同一代码库的公平 A/B。seat 1 初始资金 10000、seat 2 原版 AI 50000，席位与判定口径与 V41 `autoplay-match` 不同。这里能得出的可靠结论是：M20 相比 R12 在竞技场表现为**功能性倒退**（零建造），根因清晰且可复现；若要判断解除隔离后是否恢复，需要在提供 seat-safe 矿区 API 后重跑同一脚本。
