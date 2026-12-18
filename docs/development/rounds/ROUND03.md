# SkyLyn Round 03 — Economy Recovery (cumulative R02 + R03)

基线：skylyn-vera20k-full-20261218-050842.zip
本包覆盖基线或已应用 R02 的工作树；不要重复应用旧补丁。
本轮不要求本地测试，按用户要求推迟至 R12。

## 变更
- L0：规则驱动区分普通矿车、部署奴隶矿场、移动奴隶矿场；统一结构性经济统计。
- Host：部署矿场参与开局建筑分类与生产候选准入；移动形态仅观察，不授予新命令。
- L1/Runtime：普通卸矿容量与奴隶矿场分开；正常生产不再强制要求普通矿车。
- L2/L4：保留既有任务、资金承诺、命令权限和效果验证；Harvest 仍仅限普通矿车。
- 资金：没有普通矿车报价时，以已部署奴隶矿场的正成本报价作为保守替换预留；
  未知报价不默认为零。这不是对当前可重建性的证明。
- 日志：增加 ordinary_bays、slave_refineries、mobile_slave_refineries、reserve。
- 新增 11 项 Rust 回归测试（5 个规则/统计，6 个 Runtime 生产测试）。

## 验证
Python 门禁测试 5/5 实际通过；跨文件源码检查通过。
当前环境没有 cargo/rustc/rustfmt，Rust 测试、WASM 编译、游戏实战均未执行。
R12 集成时至少执行：
    cargo test --test runtime_economy_roles
    cargo test --test runtime_production_lanes
    cargo test --test snapshot_v2
    cargo test --test gateway_attempt_v2
    cargo test
再按 adapters/README.md 构建 Bot 与 Copilot，执行已有 smoke 和实战测试。

## 未关闭问题
- 20753 的经济阻塞候选路径已修正，真实收入、胜率、生产频率仍需验证。
- 移动奴隶矿场主动部署、枯竭矿场迁移、靠矿选址尚未接线；不把结构性收入链当成实际产出。
- Money 正向差分仍是收入近似，不是总收入。
- R02 的 20342 预算故障、地图席位冲突和 Deferred/Rejected 语义未完成。
- 尚未验证不同 SDK 版本的有效规则值、生产成本和查询预算。
