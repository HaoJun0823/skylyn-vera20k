# SkyLyn VERA20K · C88 开局托管

本轮从 Continuation 87 接入项目，沿用 v4 的开局建造顺序。原始参考见 legacy/vera20k/src/sim/strategy/assist 的 expand.rs、plan.rs 和 build.rs。架构依据为 SkyLyn v1.0 的 AUTH、TASK、ACTOR、EXEC 和 EFFECT 不变量，以及 L0/L3/L4 开发规范的规则事实、经济生产与原生行动契约。

## 使用

房间需允许 AutomationAllowed。客户端启动默认关闭自动化。

| 热键 | 操作 |
|---|---|
| Ctrl+Alt+B | 授权开局部署与建筑生产。再按一次停止 |
| Ctrl+Alt+X | 停止后续下令，已发出的命令仍由游戏处理 |
| Ctrl+Alt+G | 取消现有任务并切换编组范围。默认仅接管编组外对象 |
| Ctrl+Alt+M | 单选己方单位移动到光标格，与开局托管互斥 |

B 同时授予当前范围内的基地车部署和建筑队列使用权。新建造厂需重新满足编组判定。收到本玩家的 COMMANDED 事件会结束开局托管。生产栏已有其他项目时不接管，授权不含取消队列、出售、回收基地车、操作其他单位或超武。

## 实现

- L0 的 src/ra2/l0/opening.rs 从可读规则的 DeploysInto 和 ConstructionYard 解析转换关系，复用 build_candidates 的 core_role。只在有可用证据时选择能力。未知属性读取失败、不可解析的布尔值或不完整普查会终止开局。缺省可选键按未配置处理。
- src/ra2/opening.rs 的 L1 依次选取 BUILD_PLAN_STEPS 前四项中的缺口。按名义价格筛选可负担的同类候选，优先低价，其次按供电量和类型标识排序。这项排序是当前简化策略。前四项为电厂、兵营、精炼厂、战车工厂。
- L2 使用 Coordinator 持有任务及建筑队列租约。移动与开局互斥，各自有独立会话。单次任务内等待同类型产品就绪，再放置并等待队列清空和己方对应建筑完成。建造成功是世界状态，未声称掌握因果回执。多建造厂会停止。当前没有多策略并行调度。
- 原移动路径保留 L3 的路线选择。开局只用当前格部署和原生建造命令，未引入基地车寻路或挪车。开局每 15 个模拟帧重新观察，最长 10800 帧。对接管事件和房间权限检查不等待下次普查。
- adapters/vera20k-copilot/src/opening.rs 通过客户端 SDK 获取合法事实，由 Gateway 和 Writer 提交命令。SDK 客户端不可读取 Team。使用可见的任务、移动和目的地进行预筛，最终准入由宿主决定。放置查询采用建造厂 14 格附近首个非空结果页中的近点，提交前复查。未证明出口畅通、跨区可达或全局最优。每类普查上限四页，每页 32 个结果。
- 队列只有类型、数量和就绪状态。无法可靠区分同类型外部替换，无法精确归因原生生产票据。现阶段拒绝或超时会停止，不自动重购。真实游戏可能遇到预算不足、原生拒绝、资金或科技不足、地图没有可用位置等情况。

## 构建与复现

在项目根目录运行。需要 Rust、wasm32-unknown-unknown、Node 和可用的固定版本 SDK。

```powershell
cargo check --locked --tests
python -B tools/verify_extraction.py
Set-Location adapters/vera20k-copilot
cargo build --locked --release
node ../../tools/opening_smoke.cjs target/wasm32-unknown-unknown/release/skylyn_ra2_copilot.wasm
node ../../tools/movement_smoke.cjs target/wasm32-unknown-unknown/release/skylyn_ra2_copilot.wasm
```

Rust 1.99.1 和 SDK 83628381 构建通过。Node 24.14.0 加载实际优化版 WASM。模拟开局共 9 条命令，含 1 次部署、4 次购买及 4 次放置。另覆盖玩家接管、已有队列、禁用、拒绝、取消、无效果和产品被替换。移动模拟覆盖 10 种输入。模拟器直接提供规则、位置与队列状态，固定剩余预算，不代表引擎计费、真实加载或对局验证。

C87 的原始验证记录只适用于对应历史版本。上轮诊断有 12 个失败项，含冲突断言和生产恢复场景。本轮保留其断言，仅处理编译问题。frontier 测试补齐的 settlement_reach 采用同夹具给定的火力半径 5。完整回归和校准另行进行。

当前没有自动采矿、连续单位生产、军事调度和超武的完整客户端接线。开局结束后不会接管整场对局。
