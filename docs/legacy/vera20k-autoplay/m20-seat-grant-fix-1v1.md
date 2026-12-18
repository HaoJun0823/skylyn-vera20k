# M20 seat-grant 修复与 America 1v1 复测（2026-12-18）

## 问题与修复

M20 的 bot 在 arena 1v10 中全部零建造（`c1_built=0`）。根因链：

- 引擎的 mod-AI 席位给 bot 授予 `ControlDomains = DOMAIN_ALL = 15`（bit 0/1/2/3 = production/forces/abilities/super-weapons）。
- `skylyn::ra2::runtime::seat::delegation()` 旧实现只接受 `0..=7`，把 mask=15 判为无效并返回 `None`。
- 于是 bot 的 `native_grant()` 失败 → 席位不激活 → 零建造。

应用 `SkyLyn-M20-seat-grant-proposed.patch`（因行尾/上下文差异手动等价应用）修复：

- `Delegation` 新增独立字段 `super_weapons`，`delegation()` 接受 `0..=15` 并解析 bit 8；未知位仍 fail-closed。
- `adapters/shared/host/ability.rs` 的战略能力门要求 abilities + super-weapons 双授权。
- `adapters/vera20k-bot/src/lib.rs` 记录席位激活与 grant 失败诊断。
- `tests/runtime_m12.rs` 覆盖 bit 8 与 DOMAIN_ALL=15。

验证：`cargo test --lib` 148/148、`cargo test --test runtime_m12` 7/7 通过；WASM bot 用
rustc 1.99.1 重编成功（`skylyn_bot.wasm` 1,356,431 B）。

## 1v1 复测：America（SkyLyn bot）vs America（冷酷/hard AI）

地图 `Arena.mmx`，seed 20414，200000 ticks，`difficulty=hard`，改造后的
`tools/country_challenge.py` 强制录像。结果目录 `target/seat-grant-final/`。

席位激活日志（tick 1）：

```
skylyn seat active raw_domains=Ok(15) grant=Delegation { production: true, forces: true,
abilities: true, super_weapons: true, group_scope: Outside }
```

最终 census：

| 项 | seat 1 = SkyLyn bot | seat 2 = 原版 AI（hard） |
| --- | --- | --- |
| defeated | true | false |
| built | **60** | 132 |
| spent | 41,578 | 112,189 |
| units_lost | 110 | 139 |
| buildings_lost | 14 | 0 |
| buildings（终局） | 0 | 45 |

**结论：修复生效——bot 席位正常激活，能建造、出兵、交战**（M20 的零建造消失；
相较 M20 全场 built=0，本次 built=60，双方互有伤亡）。对局判定为 `bot_stopped`。

## 仍需后续处理（与席位修复无关）

1. **Bot 操作预算耗尽**：tick 13846 `stopped in on_frame: exceeded its operation
   budget`，此后原生 AI 接管其席位（`domains=0x0`，`domains_seen=0xf`），bot 席位最终被击败。
   这是 bot 自身每帧 ops 预算问题（`ops_p99=391712`，`ops_max=498406`），不是授权问题。
2. **frame-zero 录制时长**：`--record-skirmish-replay` 录制的是无 bot 的 frame-zero 世界，
   Arena.mmx 在约 frame 11814 因 trigger hold 停止，无法录满 200000 帧。`country_challenge.py`
   已加 `--replay-ticks`（默认 9000，clamp 到 `--ticks`）独立控制录制帧数，保证录像可产出。
   该录像可渲染、可从帧零复现，但**不含 bot 决策序列**；bot 行为证据以 log/census 为准。
