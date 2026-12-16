# 职责链迁移记录

来源：`cd3087b954f2bd07f415af6eff7e91a181e0ca73`。完整源码附件不变，`legacy/vera20k/` 按原相对路径保存本次选择的迁移资料。每个文件的字节数和 SHA-256 在 `legacy/source-manifest.json`。

## 已实际移入 active 源码

| 来源 | 新位置 | 处理 |
|---|---|---|
| `src/rules/combat_capability.rs` | `src/ra2/l0/combat.rs` | 提取 WeaponEffect、DirectFire、WeaponMatch、estimate_direct、FireEstimate；以独立的 WeaponFacts/TargetFacts 改写 weapon_match；add_weapon 参数改为解释后的射程。没有复制 RuleSet 私有依赖 |
| `src/sim/strategy/assist/tasks.rs::crate_trip_frames` | `src/ra2/l0/legacy_timing.rs` | 直接迁入原距离/时限公式，保留为 RA2 领域政策；不拿它当通用移动期限 |
| `tasks.rs`、`tracked.rs`、`brain.rs`、`board.rs` 的职责语义 | `src/core/{model,coordination,gateway}.rs` | 新实现：原账本进展/失败、授权、一次命令出口、去重的思想迁移；不是旧 TaskLedger 与 Board 的完整行为等价实现 |
| `AutoPlayDomains` | `src/core/model.rs::Delegation` | 三领域、编队内外、未知授权拒绝；仅 Forces/Move 在当前 guest 中连接 |
| 原生执行 / Actor 局部职责 | `src/ra2/{world,actor,controller}.rs` | 新实现：最小 L0–L4 链路、实体各自规划及需求输出 |
| 上游 Copilot SDK API | `adapters/vera20k-copilot/` | 新编写的显式单实体移动探针；固定 SDK SHA，不是复制 SDK 的整套示例策略 |

## 保留但未接入（待逐步迁移）

| 旧路径 | 目标职责 | 下一步 |
|---|---|---|
| `src/sim/strategy/assist/`（完整选入） | L0–L3 领域实现 | 默认 AssistBrain，按实际入口追踪，不按旧层号机械移动 |
| `unit_role.rs`, `capabilities.rs`, `ai_knowledge.rs`, `combat_capability.rs` | L0 | 从有效编译规则和合法属性建立读模型，分静态能力与实时状态；校准原有估计 |
| `assist/{census,composition,investment,build,...}.rs` | L0、L1、L2、L3 | 先做经济生产闭环，保留原生矿车、厂线与生产动作 |
| `assist/{tasks,tracked,joint_ops,asset_ops,asset_recovery}.rs` | L2、L3、L4 | 保留旧追踪测试；统一资源承诺与根任务完成条件，处理时序、失效与回收 |
| `assist/{terrain,threats,recon,navigation,safety,dodge,...}.rs` | L0、L3、L4 | 优先移植真实事实与有界局部决策；受限 API 明确降级 |
| `src/sim/control/`, `src/sim/behavior/` | 宿主边界、L2、L4 | 宿主保持最终授权；不复制整个原生引擎与微操循环 |
| `src/sim/autoplay/`, app session/controls/driver, `autoplay_compat.rs` | 宿主适配 | 仅参考，按 upstream WASM 等效接口替换 |
| `autoplay/src/` | 历史 v2 备选实现 | 完整保留，非默认 AssistBrain；仍有旧 core 路径依赖，不能直接构建 |
| 原 benchmarks、旧测试工具及架构守卫 | 测试资料 | 原样保存，使用旧引擎完整 checkout 执行；不把历史测试当新工程测试 |

## 下一批迁移（建议顺序）

1. 本地先编译 alpha01 原生 Rust 测试，修复任何类型/语法问题。固定 SDK 与引擎，构建/加载 Copilot，验证选择、组范围、重复 render、移动到达、取消、拒绝、失去权限。
2. 补合法观察适配器与 typed rule facts，移植更多旧 L0 的纯计算；使用真实规则对比旧 `WeaponMatch`、动态角色权重、特殊机制。不创建第二套完整 INI 引擎。
3. 逐条迁经济/生产和基础战斗，不要求与旧版本同等性能；保留原机制与测试。逐步替换当前 `Goal::Reach` 之外的领域 Task，不能让 L2 吞掉 Actor 的具体局部规划。
4. 迁运输与 MCV 场景：同一根承诺跨占领、打包、返回，比较使用原有 Operation/AssetRecovery 与新统一契约。需要先完成宿主打包、前驱身份、可见性和命令窗口的 P0 验证。
5. 验证 Bot 宿主与确定性/公平投影，最后恢复完整自主托管；然后再以 Minecraft 反证通用核心。

`docs/reference/AutoPlay_Architecture_Review.md` 是 Astra 的详细审查报告，保留作为验证依据。其中已知 WASM 静态反例、未实测项目、原生基准限制仍适用。Alpha 01 没有修复或重新验证这些上游问题。

## 不按文件数伪造迁移百分比

472 个原始文件的迁出表示迁移资料已在独立工程旁集中保存，**不表示 472 个文件已脱离引擎依赖**。当前只有 `src/` 的新代码和被移植的纯算法参与独立 crate；可选 guest 另行编译。完整的 7 万余行 AssistBrain 尚未完成移植。
