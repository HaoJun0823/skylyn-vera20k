# SkyLyn / VERA20K：AutoPlay v4 完整能力迁移与下一代 WASM AI 全面重构工程实施规范

## 执行摘要

本次静态审计的核心结论是：**不应继续沿用“把 AutoPlay v4 的函数逐个翻译到 SkyLyn，再慢慢接线”的迁移方式。正确路线是保留 v4 已经证明有效的领域算法与行为反馈环，同时重建唯一的真实 WASM 运行链，把现有 C92 中散落的迁移算法重新挂到 L0–L4 的明确所有权上。**

AutoPlay v4 的强度并不主要来自某一个高级算法，而来自一条已经反复调试的完整控制闭环：`Observation → AssistBrain → 多阶段策略 passes → Outbox 仲裁 → ControlBoard 准入 → 原生命令 → 下一帧反馈`。其中 `AssistBrain::think` 的 pass 顺序明确注明是依据获胜的固定种子 replay 调过的；大量看似简单的规则——先救超级武器危险区、先处理专家单位、维修 IFV 优先于普通占领、先做局部威胁回应再推进、最后再做 safety/factory/native-transit 过滤——实际上共同承担了“战略稳定器”的角色。单独迁移经济、风筝或生产算法，而不迁移这些**顺序、所有权、反馈、恢复和二次过滤关系**，会明显削弱实战能力。证据集中在 `vera20k-autoplay-v4-cd3087b954/src/sim/strategy/assist/mod.rs::AssistBrain::think`、`src/sim/control/brain.rs::{Brain,Outbox}`、`src/sim/control/board.rs::ControlBoard::step`。

C92 已经积累了大量有价值代码，尤其是 `core::coordination`、`core::gateway`、`ra2::actor`、`ra2::l4` 及若干 L0 战斗、经济、采矿、站点风险、海军等模块；但**真实宿主接线严重落后于算法迁移程度**。最重要的结构缺陷是 Copilot adapter 中同时存在两条策略运行链：`Controller` 主要只得到一个显式委托单位的极小 World snapshot，而 `opening::Session` 又直接通过 SDK Survey 和自己的 Writer 执行 Move、AttackMove、DeployMcv、Harvest、QueueProduction、PlaceReadyBuilding 等命令；`render` 在 opening 活跃时直接 `opening::tick(...); return;`。这已经不是临时启动器，而是一个绕开 Controller/L2/L3/L4 的第二 AI。它必须删除为策略层，只保留成**统一核心运行时的初始化/意图模板**。`L0/L3/L4 Development Spec` 对五层边界、Group 不能替代单实体自治、L4 唯一命令出口，以及当前 Move-only adapter/LocalGraph 夹具状态的描述，与源码审计一致。fileciteturn0file0

WASM/VERA20K 本身比 C92 当前 adapter 实际使用的能力强很多。提供的 Rust SDK 已经具备 `Move/Attack/AttackMove/DeployMcv/UndeployBuilding/QueueProduction/PlaceReadyBuilding/Sell/Repair/Unload/Capture/C4/SuperWeapon/Deploy/ForceAttack/Enter/Harvest/TakeProduct` 等订单；引擎也提供 `WeaponReady`、`Ammo`、`Passengers`、`Ore`、`Placeable`、`AutomationAllowed`、`SeatHouse`、`ControlDomains`、工厂进度、通行区、部署、寄生等属性，并有 `OrderRefused` 及拒绝原因。因此“WASM 只能做简单 AttackMove Bot”并不成立。真正的阻塞集中在**等效精确性**：缺少可读的动态有效武器/目标适配查询、普通 Bot 可用的无副作用原生路径查询、足够丰富的可见弹体事实、多生产线的精确队列/归属/回执、形态转换后的实体血缘、若干特殊机制的状态和因果回执，以及每条订单缺少 caller-supplied correlation id。提供的引擎 snapshot 对合法观察的实现反而相当严格：敌方可见单位只开放有限属性，伪装单位对观察者呈现伪装类型/阵营，敌方弹体只开放类型和位置。这正适合 SkyLyn 建立合法情报模型，但意味着不能照搬 v4 的内部全知接口。`AssistBrain` 本身还明确保留了一个 `AUTOPLAY_HONEST` 对照开关：关闭时 census 可保留 omniscient enemy list；这个能力必须彻底禁止迁移到正式 WASM Bot。

提供的固定 SDK `83628381d659f7b490ebba450504f7770864b642` 与 `wasm-sdk-main.zip` 的 **Rust SDK 源码逐文件比较未发现差异**；main 的变化位于其它语言/外围文件。当前公开 VERA20K 仓库在 2026 年 12 月仍在快速迭代，官方仓库当月持续更新，最新公开 release 页面显示 v0.4.7，WASM API 仍被官方 SDK 描述为 preview，因此本规范要求所有宿主探针绑定明确 engine/API revision，不能把数值 ID 当永久 ABI。citeturn391651search0turn391651search4turn391651search5

本报告基于八个上传输入逐一解包后的静态审计。附件 SHA-256 为：

| 输入 | SHA-256 | 审计状态 |
|---|---|---|
| `vera20k-main.zip` | `761c218c8e8001a07afd9a60787d8668ff48abeabd8440641144d7c2c2ffb27f` | 已解包；8993 文件；无 `.git`，因此“main”快照的精确 commit 无法由附件本身确认 |
| `SkyLyn-C92-Source.zip` | `00b7aadd774f8b3ca8aa991f63ed7edff558a35bf5060935cb2bd417c2e81ae9` | 已解包；3345 文件 |
| `SkyLyn_L0_L3_L4_Development_Spec_v1.0.md` | `bf018a3679b2fd23b7658db9dac5154fc2b06d174ae39118b0c2283af59c1b9d` | 已完整读取 |
| `wasm-sdk-83628381d659f7b490ebba450504f7770864b642.zip` | `8c9423d61cc2823289cab60f3acae36266b699b18863967e0050d7bc35d61012` | 已解包；899 文件 |
| `wasm-sdk-main.zip` | `394ed9b14a49e972b302f8c11f923cdd1c07d8f867e4b1ea0c9995598726b394` | 已解包；900 文件 |
| `vera20k-autoplay-v4-cd3087b954.zip` | `e486675b380e2ab70362980b1bd498dfe8e313d912e8817a8982f67f84ade780` | 已解包；HEAD=`cd3087b954f2bd07f415af6eff7e91a181e0ca73` |
| `ini.zip` | `869ae11d1654bb2f20e9b70c28948a3cbab5994fdb5c80a03ace065cbd11b1e8` | 已解包；29 文件 |
| `skylyn.zip` | `ab412f29be87e56021da3d52bf2a24ddd051870c2072d8af74d42b7577285cc6` | 已解包；HEAD=`522395a98918e1cd4244c2711ee2fbaa2afcff90` |

共建立了 25,055 个解包文件的路径/大小/SHA-256 清单：[完整逐文件可追溯清单](sandbox:/mnt/data/source_manifest_sha256.csv)。本环境没有 `cargo`，因此本次不能声称“编译通过、WASM 加载通过、原生命令通过或实战达到 v4”；以下“已运行”均严格限定为**源码中存在可达的生产运行调用链**，“原生验证”另列。

## AutoPlay v4 战斗力来源、完整行为体系与关键路径

AutoPlay v4 的正式成熟核心不是 `autoplay/src/policy.rs` 那类较简单旧策略，而是 `src/sim/strategy/assist/AssistBrain`。`autoplay/src/bin/match.rs` 的默认路径选择 `AssistBrain::new(...)`，旧 policy 只在特定版本模式使用。其基础契约非常清晰：`Brain::think(&RuleSet,&Observation,&mut Outbox)` 只读模拟状态，所有请求写入 `Outbox`；`Outbox` 同时保存 object `orders`、house `intents`、直接 command replay、managed-routine attachments、blocked move、仲裁 rank、backup attack 和 proposal owner；`ControlBoard` 再统一应用 domain、budget、actor gate。`brain.rs` 注释直接说明 Brain 不写 simulation，并且“one admission rule / one door”。这部分架构思想值得保留。

真正重要的是 `AssistBrain::think` 的连续反馈链。每帧先统一采集事实与旧任务回执：`income.sample`、`rebuild_census`、controller/specialist/air/asset recovery 观察、`combat_feedback.observe`、factory handoff、superweapon 状态、ore refresh、perception memory、travel/order progress、capture/repair receipts、recon、readiness、regional production、squads、asset operations、mobilization、strategic board、alternate income、strategy signals、campaign。只有这些反馈完成后才开始“做决定”。这使它不是一个 stateless heuristic script，而是大量互相纠错的有限状态控制器。

随后生产域先执行 `naval::observe → composition::observe_cross_region → expand::deploy_yard_maker → build::spend → composition::fill_lines`；forces 域先处理 managed routines、生产维修，再执行超级武器躲避、超武协同、拆弹、桥梁、专家运输、资产回收、repair IFV、combat carrier、specialist jobs、capture/garrison/captured-yard packing；之后才进入 wall ring、invulnerability、liberation、mine raid、base reinforcement、garrison、fortification；再进入 `protect_base → reserve → repair_ifv → dodge → kite → hazardous attack → recovery/errand → counter production → siege → local contacts → naval → micro → avoidance → escort → harvester safety → artillery → unstuck → mission resume → fire support`；最后才是 joint operations、ordinary advance、campaign cleanup、recon、fallback、harvester/slave miner、sell、transport、deploy。所有 pass 完成后还要 `finish_orders` 做“最强请求获胜”的仲裁，然后经过 continuity、safety、site-risk、capture-prize、liberation、superweapon hazard、sale gate、regional production routing、factory handoff、fortification filter、native transit filter、late re-reconciliation、superweapon ability、fallback restore 以及 strike escape 等二次过滤。源码明确说明这套 pass order “has been tuned against winning fixed-seed replays”。这说明**顺序本身就是经过实战训练的算法资产**。

```mermaid
flowchart TD
    H[Host / Simulation] --> O[Observation]
    O --> F[统一事实与反馈采集]
    F --> E[经济/生产规划]
    F --> S[战略/战役/侦察]
    F --> T[战术与特殊机制]
    E --> P[候选 Orders / Intents]
    S --> P
    T --> P
    P --> A[Outbox 强度仲裁]
    A --> R[Safety / Continuity / Native Transit / Asset filters]
    R --> B[ControlBoard 权限、域、预算、actor gate]
    B --> N[Native command]
    N --> H
    H --> Q[任务进展、拒绝、伤害、产出、目标状态]
    Q --> F
```

**经济战斗力**并非简单“钱够了就生产”。`economy.rs` 维护 reserve、investment bank、vehicle line floor、save-for 条件；`ore.rs` 建 ore patch、richness 和 best patch；`investment.rs` 维护产能/air capacity 需求；`build.rs` 同时处理 alternate income、foreign technology、defense、yard、superweapon、naval factory；`composition.rs` 基于对手与本方库存填独立生产线并响应 threat；`regional_production.rs` 解决 producer/output routing。这种设计最大的价值是把“资金库存”“持续收入”“已有承诺”“建设产能”和“战斗需求”联系起来。值得直接保留的是 ore patch 评价、bank/reserve、生产线填充和 threat-driven composition 的算法骨架；需要重构的是大量固定阈值和对内部完整世界状态的依赖。

**军事战斗力**的核心不是 AttackMove，而是“先把单位留在一个能发挥战斗力的位置”。`tactics.rs` 有 `effective_reach_against`、`shots_to_finish`、local fire rank、ready-contact preservation；`kite.rs` 做 exposure/step-out；`safety.rs` 处理 specialist route、firing posts、withdrawal leg、air work、controller、最终 safety review；`combat_feedback` 又把实际交换结果回灌 production/composition。`micro.rs`、`avoidance.rs`、`escort.rs`、`siege_counter.rs`、`advance/fire_support` 共同形成射程、危险、位置和目标切换闭环。迁移中如果只保留“武器克制表 + 风筝函数”，但丢掉在途威胁、订单 ownership、退路、任务恢复及 final safety review，强度会显著下降。

**特殊机制和联合行动**同样是组合而非单模块：`super_ops.rs` 处理超武观察、集结、释放、保护承诺和 native-transit；`asset_ops`/`asset_recovery` 管理占领/回收资产；`capture_access` 判断工程师通路；`orders::specialist_transports`、`advanced::combat_carriers` 处理乘员/运输；`joint_ops::Director` 借出一支小 front 与 fire-support 保护战略目标。重要模式是：特殊能力首先建立 reservation/commitment，再由普通 force passes 排除已经被借出的 Actor，最终由 safety/gateway 再核验。

**看似简单但不可遗漏的职责型启发式**至少包括：同一单位本帧只让强度最高请求获胜；刚被 specialist/capture/transport 借用的单位不能被普通 advance 抢走；哈维斯特受到直接危险时可以暂时逃离但不能因此永久丢失采矿职责；危险自爆/爆炸目标需要在友军位置变化后重新检查；Move 已经提交但没有实际进展时才触发 unstuck；Capture 成功前不能把 intended asset 当己方资产；captured yard 的打包、出售等属于独立资产生命周期；攻击被 safety 删除后 fallback 只能恢复之前已经评估过的候选，不能现场制造新目标。这些并不“复杂”，但它们是避免 RTS AI 自毁、乱抢单位、重复订单和战略抖动的关键机制。

**必须直接保留或近等价迁移的 v4 资产**包括：规则驱动的 weapon/armor/projectile/warhead 解释；矿区价值与完整采矿链思想；预算/储备/产能投资框架；多生产线及 counter composition；战斗反馈；目标适配、射程/击杀枪数/优先目标；风筝与危险区逃逸；专家单位/运输/工程师/占领；基地防守与 fortification；侦察 memory；campaign/joint operation；superweapon lifecycle；asset recovery；regional production；所有 `observe → propose → arbitrate → safety filter → execute → reconcile` 的反馈结构。

**应重构的 v4 内容**主要有六类。第一，所有通过内部模拟对象直接读出的全知信息必须替换成合法 Snapshot/Memory。第二，固定 magic numbers 必须变成 strategy config、校准值或 L0 模型输出。第三，v4 的 Brain/Director 经常同时拥有战略目标、资源借用和单单位具体行为，迁入 SkyLyn 后应分别落到 L1/L2/L3。第四，weapon/effect 不能继续被简化成普通 DPS，尤其 Temporal、牵引、心控、寄生、辐射、OpenTopped、spawner。第五，很多策略依赖 native C++/Rust 内部的精确路径和状态，WASM 需要明确 host capability。第六，v4 的逐帧 pass 大量重复扫描，在大规模 WASM 对局中必须改为增量索引、分时预算和 dirty-set。

**原版主要架构限制**是一个巨大 `AssistBrain` 通过 pass 顺序隐式表达优先级；L1/L2/L3 权责没有严格类型隔离；策略组件之间通过共享 Brain state 形成隐式依赖；一部分“安全策略”依赖最终 pass 才修复早期 pass 的错误；honest perception 并非始终强制；大量数值已针对固定 replay 调优而不一定 MOD 泛化；对内部引擎对象的访问成本远低于 WASM host-call，因此不能直接照搬执行频率。

战斗力关键路径可压缩为：

```text
合法/准确事实
→ 有效规则与动态能力
→ 经济持续性
→ 合理生产与科技投资
→ 可用单位编成
→ 目标/风险/通路解释
→ 局部战术选择
→ 跨实体承诺
→ 原生命令准入
→ 实际效果观察
→ 失败恢复/策略反馈
```

这条链上任何一个“断点”都能让其余复杂算法失去价值。特别是**合法世界事实、动态能力解释、生产反馈、L4 回执和失败恢复**是不可压缩的 P0。

## SkyLyn C92 重构决策与统一 WASM AI 运行时

SkyLyn 的五层职责应作为**硬边界**而非目录风格。L0 解释事实和机制；L1 决定“我要什么”；L2 拥有 Task/Operation/资源承诺；L3 每一个实体决定“我怎样完成分给我的事情”；L4 唯一接触 native command。Group 只能表达共享目的、Operation/formation/commitment，不得出现一个 `GroupActor` 替代成员自己的 L3。

C92 的主要模块决策如下。

| 现有模块 | 静态审计 | 决策 | 重构要求 |
|---|---|---|---|
| `src/core/model.rs` | 通用 ID/Fact/Need 等具有跨领域价值 | **保留** | 扩展 Snapshot revision、unknown/stale/evidence |
| `src/core/coordination.rs` | 已有 TaskSpec、Coordinator、资源 lease、生命周期 | **保留并扩展** | 增加 Operation、capacity resource、barrier、commitment、阶段进展；保持 L2 所有权 |
| `src/core/gateway.rs` | 已有唯一 Gateway、min interval、Submit/Attempt | **重写关键状态机** | bool sink 改强类型 receipt；失败提交不得被普通 dedupe 永久封死 |
| `src/ra2/actor.rs` | 已有真正的 ActorBank 和局部候选选择 | **保留核心、扩大职责** | 让全部可控实体长期存在 Actor state；禁止 Group 代理决策 |
| `src/ra2/l4.rs` | 已有 Executor，能 recheck task scope、tactical diversion | **保留重构** | 扩展全部 ActionKind；Gateway 仍是唯一出口 |
| `src/ra2/controller.rs` | 已聚合大量迁移组件 | **拆职责而非删除** | 降为 Runtime/Orchestrator；战略状态搬 L1、承诺搬 L2、局部决策留 L3 |
| `src/ra2/l0/combat.rs`、`site_risk.rs`、`economy.rs`、`mining.rs`、`naval.rs` 等 | 有可复用真实算法 | **合并入统一 L0 query/model** | 禁止各模块自持策略目标 |
| 多个 `*_policy.rs` | 大量是 v4 逻辑的纯算法翻译；静态引用扫描找不到 active caller | **逐项吸收或删除** | 只有进入真实 Runtime call graph 才算迁移完成 |
| `world.rs::LocalGraph` | 规范及源码均表明主要是夹具/非 adapter 实际数据 | **替换** | 以 HostSnapshot + native/path cache 为主 |
| Copilot `opening.rs` | 自己 Survey、自有策略、自有 Writer，直接 native order | **删除为独立策略链** | Opening 只变成 L1 初始 Intent/BuildPolicy 参数 |
| Copilot `lib.rs::Controller` probe snapshot | 当前只给显式 armed 单实体，不是完整 house frame | **重写 adapter** | Bot adapter 构建 house-wide 合法 Snapshot；Copilot 用同一 runtime 加授权过滤 |
| `legacy/` | 迁移语料，不在 active build | **归档只读** | 每项吸收完成后建立 provenance，不从运行时引用 |
| 各类测试 fixture | 大量算法可测试，但不证明宿主接线 | **保留** | 与 Native contract tests 分离 |

最严重的当前运行链问题在 `adapters/vera20k-copilot/src/lib.rs`：opening 存在时 `opening::tick` 后直接 return；`opening.rs` 自己从 SDK `find/read` 构造 `Survey`，自己的 `Writer` 直接提交 Move、AttackMove、DeployMcv、Harvest、TakeProduct、QueueProduction、PlaceReadyBuilding。这意味着 Controller、L2、L3、L4 对开局生产和经济没有最终所有权。整改必须是：

```text
删除：
Adapter → OpeningPolicy → OpeningWriter → SDK

改为：
Adapter → HostSnapshotBuilder
       → Runtime
          L0 facts/models
          L1 OpeningIntent
          L2 Tasks/Resources
          L3 Actors
          L4 Gateway
       → HostCommandPort → SDK
```

建议的源码结构不要按层拆五个 crate，而按“核心运行时 + RA2 领域 + 宿主适配”组织：

```text
src/
  core/
    identity.rs
    fact.rs
    snapshot.rs
    task.rs
    operation.rs
    resource.rs
    gateway.rs
    scheduler.rs
    telemetry.rs

  runtime/
    mod.rs
    ingest.rs
    cadence.rs
    reconcile.rs

  ra2/
    rules/
      loader.rs
      resolved.rs
      weapon.rs
      effect.rs
    l0/
      model.rs
      capability.rs
      spatial.rs
      mobility.rs
      intelligence.rs
      threat.rs
      temporal.rs
      dependency.rs
      economy.rs
      engagement.rs
      uncertainty.rs
      advisory.rs
    intent/
      strategy.rs
      opening.rs
      economy.rs
      military.rs
      expansion.rs
    coordination/
      production.rs
      operations.rs
      logistics.rs
      capacity.rs
    actor/
      state.rs
      movement.rs
      combat.rs
      transport.rs
      specialist.rs
      building.rs
    action/
      kind.rs
      preflight.rs
      evidence.rs

adapters/
  vera20k-bot/
    snapshot.rs
    rules.rs
    events.rs
    commands.rs
    lib.rs
  vera20k-copilot/
    authorization.rs
    input_mapping.rs
    lib.rs
```

L0 十二逻辑模型应共享一份 `FrameFacts`、`EffectiveRules`、空间索引和版本化 cache，而不是十二个独立 Agent。规范提出的 Rule、Capability、Effect、Spatial、Mobility、Intelligence、Threat、Temporal、Dependency、Economy、Engagement、Uncertainty 划分合理，应作为**计算边界**。fileciteturn0file0

建议核心 Rust 类型：

```rust
struct Runtime {
    host: HostState,
    rules: EffectiveRules,
    l0: DomainModels,
    intent: StrategyState,
    coordinator: Coordinator,
    actors: ActorBank,
    gateway: Gateway,
    scheduler: Scheduler,
}

struct HostState {
    frame: FrameId,
    tick: Tick,
    seat: HouseId,
    control: ControlDomains,
    snapshot_revision: u64,
    objects: EntityIndex,
    cells: CellIndex,
    events: EventJournal,
}

struct EntityIdentity {
    handle: HostHandle,
    incarnation: u32,
    lineage: Option<LineageId>,
}

struct Operation {
    id: OperationId,
    objective: StrategicObjective,
    tasks: Vec<TaskId>,
    barriers: Vec<BarrierId>,
    resources: Vec<CommitmentId>,
    phase: OperationPhase,
}

struct ActionAttempt {
    id: AttemptId,
    task: TaskId,
    actor: ActorId,
    action: Action,
    submitted_at: Tick,
    admission: Admission,
    native: NativeReceipt,
    effect: EffectEvidence,
}
```

`Gateway` 当前必须修正一个具体 bug/语义风险：`Attempt` 会记录一次 `submitted=false` 的拒绝，而 `submit_impl` 的同 task/revision/action 去重又不首先要求上次成功，因而同一个动作随后可能被判 `Duplicate`；虽然项目存在 retry-idempotent 分支，这仍不是一个可靠的通用命令生命周期。应该改为：

```rust
Proposed
  -> Denied             // 权限/任务/事实不允许
  -> Deferred           // 窗口/预算未到
  -> Admitted
       -> SubmitRejected(reason)
       -> Sent(local_attempt_id)
            -> NativeAccepted?      // 若宿主可证
            -> NativeRefused(reason)
            -> EffectObserved
            -> TimedOutUnknown
```

`Submitted` 只能说明 ABI call 被接受进入 command pipeline，不能说明单位执行，更不能说明 Task 成功。

统一 AI 每个 simulation callback 的调用顺序应固定为：

```rust
fn tick(host: &mut dyn HostPort, rt: &mut Runtime) {
    let budget = Budget::from_host(host.budget_left());

    let delta = host.ingest_legal_delta(budget.slice(INGEST));
    rt.host.apply(delta);

    rt.gateway.reconcile_events(&rt.host);
    rt.coordinator.reconcile_effects(&rt.host, &rt.gateway);
    rt.rules.refresh_if_changed(host);

    rt.l0.invalidate(rt.host.dirty_set());
    rt.l0.refresh_high_frequency(&rt.host, &rt.rules, budget.slice(L0_FAST));

    if rt.scheduler.intent_due() {
        rt.intent.update(&rt.host, &rt.l0, &rt.coordinator);
    }

    rt.coordinator.plan(&rt.intent, &rt.host, &rt.l0);

    for actor in rt.scheduler.ready_actors() {
        rt.actors.step(actor, &rt.host, &rt.l0, &rt.coordinator);
    }

    let proposals = rt.actors.take_proposals();
    rt.gateway.admit_and_submit(proposals, host, budget.slice(COMMANDS));

    rt.scheduler.finish_frame(host.budget_left());
}
```

多时间尺度不要依赖“一帧把所有策略全部跑一遍”。建议把更新条件定义成**事件优先 + 最大陈旧期**：

| 计算 | 触发 |
|---|---|
| 命令回执、危险弹体、近战微操 | 每 tick / relevant event |
| 单 Actor 武器冷却、局部目标 | 1–3 tick 或 dirty |
| threat spatial index | 敌方 sighting/move/death + bounded refresh |
| economy delivery/production | money/factory/harvester event |
| L2 task reconciliation | 每 tick，但只扫 active tasks |
| L1 战略 | 30–120 tick + emergency event |
| expansion/tech ROI | 120–300 tick 或重大经济变化 |
| reconnaissance valuation | sighting loss/new frontier |
| full strategic board | 300–600 tick，且允许分帧 |

确定性要求：禁止 wall clock、网络、无序 HashMap iteration 和非固定 RNG；所有 search 的 tie-break 必须以 stable id/cell 排序；缓存 key 至少含 `session/frame/rules_revision/viewer/model_revision/dependency_revision`。WASM API 官方本身是沙箱且没有文件、网络和时钟，这与该设计一致。citeturn391651search5

## 功能迁移矩阵、大型开发包与最短关键路径

下面的迁移矩阵以**完整子系统**而非文件为粒度。状态“算法已有”表示 C92 有可复用实现但不意味着真实 WASM 已接入；“宿主部分”表示 ABI 已有部分基础能力，但不能完全等效 v4。

| 优先级 / 工作包 | 子系统 | v4 证据与价值 | C92 状态 | 目标层 | 宿主需求 | 实施与验收 |
|---|---|---|---|---|---|---|
| P0 / WP-A | 合法世界模型、身份、情报记忆 | `Observation`、perception、census；一切策略基础 | 当前 Copilot snapshot 过窄 | L0+Runtime | SeatHouse、分页、fog、visibility、birth/death/transfer | 全 house 合法 snapshot；分页 completeness；hidden-state non-interference |
| P0 / WP-B | 规则与动态能力解释 | `rules/*`、weapon/armor/projectile/warhead；所有 combat/counter 基础 | 部分 L0 已迁 | L0 | rules_get、type props、dynamic weapon facts | IFV 17 槽、SREF Weapon1、elite/deploy/passenger/MOD 回归 |
| P0 / WP-C | L4 命令生命周期 | ControlBoard 单一出口、refusal/cooldown | Gateway 基础存在，adapter Move-only | L4 | OrderRefused、Commanded、权限、窗口 | 所有关键 order 强类型 receipt；不得以 submit=success |
| P0 / WP-D | 经济闭环 | income、ore、investment、build、budget | economy/mining 等算法已有 | L0/L1/L2/L3 | Ore、Money、Harvester、production | 从采矿到实际入账可追踪；断矿后恢复；idle cash 指标 |
| P0 / WP-E | 多生产线/科技/建设 | `composition::fill_lines`、regional production、build | Opening 有第二实现 | L1/L2/L4 | per-factory queue/progress/placeability | 删除 Opening runtime；多工厂连续生产，无队列抢占 |
| P0 / WP-F | 基础战斗与目标适配 | tactics/kite/micro/safety/combat feedback | combat/l4 有较多算法 | L0/L3/L4 | effective weapon/cooldown/path/projectile | 单位交换、风筝、撤退、集火不溢出 |
| P1 / WP-G | 战略/战役/区域目标 | strategic board/campaign/advance/recon | 大量 policy 翻译无 active caller | L1/L2 | legal memory、region facts | Hold/Take/Contain/Scout 等变成 Intent→Operation |
| P1 / WP-H | 基地防御/塔选址 | protect_base/fortification/site risk | site_risk 较成熟 | L0/L1/L2 | footprint/placeable/power/path | 巨炮盲区、出口、Prism/Tesla 依赖回归 |
| P1 / WP-I | 运输/乘员/支援/维修 | specialist transport、IFV、combat carrier | transport 等存在 | L0/L2/L3/L4 | passengers/capacity/enter/unload/service | boarding commitment、动态乘员能力、失败恢复 |
| P1 / WP-J | 工程师/占领/MCV/资产回收 | capture、asset ops/recovery、pack captured yard | capture/recovery 已迁部分 | L2/L3/L4 | capture/repack/lineage | Capture→ownership→pack→new MCV 全链确认 |
| P1 / WP-K | 海军/空军 | naval、air battery/work、regional demand | naval 模块存在 | L0-L4 | Ammo、dock、sub/ASW、RTB | 海岛图可独立维持海空军循环 |
| P1 / WP-L | 间谍/专家单位 | spy approach、specialist supervision | policy/特殊机制散落 | L0/L2/L3/L4 | disguise/detection/infiltration/effect | 等待/绕行/暴露/渗透效果确认 |
| P1 / WP-M | 超级武器与多阶段联合行动 | `super_ops`、`orders::supers` | C92 有 chrono/special 结构 | L1-L4 | charge、multi-stage target、effect receipt | Iron Curtain/Chrono/Force Shield lifecycle |
| P1 / WP-N | 高级特殊效果 | radiation、parasite、mind control、magnetron、chaos | 多为算法/规则合同 | L0/L3/L4 | 原生状态/控制关系 | 特殊效果不冒充 DPS；免疫和终止条件正确 |
| P1 / WP-O | 联合行动/承诺/容量 | joint_ops、squads、escort | Coordinator 尚偏单 Actor/exclusive | L2 | 无额外 host 但需稳定 identity | Operation/barrier/capacity；Group 不成为 Actor |
| P2 / WP-P | 局部交战推演 | v4 分散在 tactics/safety/composition | 规范设计较多、未形成运行闭环 | L0 | projectile/path/status 精度 | 只报经校准的区间/概率 |
| P2 / WP-Q | MOD 泛化 | v4 rules 体系 + ini | 部分 parser | L0 | merged rules + unknown semantics | 参数修改自动生效；未知语义显式 Unknown |
| P2 / WP-R | 大规模性能/缓存 | v4 内部扫描成本较低 | 尚无完整 WASM profiling | Runtime | budget_left/batching | 200+ unit、长局不超预算、不失去确定性 |

依赖关系应按下图执行，而不是“完成全部 L0 后再做 AI”：

```mermaid
flowchart LR
 A[WP-A 合法 Snapshot] --> B[WP-B 有效规则/能力]
 A --> C[WP-C L4 生命周期]
 B --> F[WP-F 基础战斗]
 C --> F
 A --> D[WP-D 经济]
 C --> E[WP-E 生产/建设]
 D --> E
 E --> G[WP-G 战略/战役]
 F --> G
 F --> H[WP-H 防御]
 E --> H
 B --> I[WP-I 运输/支援]
 C --> I
 I --> J[WP-J 占领/资产]
 F --> K[WP-K 海空]
 I --> L[WP-L 间谍]
 G --> M[WP-M 超武]
 B --> N[WP-N 特殊效果]
 G --> O[WP-O 联合行动]
 F --> O
 O --> P[WP-P 局部交战]
 B --> Q[WP-Q MOD]
 A --> R[WP-R 性能]
```

最短关键开发路径不是“先迁完所有算法”，而是：

**WP-A → WP-B → WP-C → WP-D/E → WP-F → WP-G/O → 特殊体系。**

达到“完整可玩的 WASM Bot”最低标准时，至少要同时完成合法 snapshot、经济生产闭环、基础战略、完整军事 Actor、L4 receipt/failure recovery；只完成前三个无法称为 v4 等价。

可并行分成五条工程流：Host/ABI 流做 A/C 与 PR；Domain 流做 B/Q；Economy 流做 D/E/H；Combat 流做 F/I/K/N/P；Coordination 流做 G/J/L/M/O。共同接口冻结在 `Snapshot / EffectiveRules / Task+Operation / ActorOutput / ActionAttempt`，而不是冻结 C92 的所有内部 API。

每个大型开发包的 Definition of Done 必须同时满足：真实数据源已接入；对应功能有 production caller；L0/L1/L2/L3/L4 owner 明确；所有原生命令走 Gateway；有拒绝/超时/信息未知场景；有 host contract test；有完整对局测试；如果只通过纯 Rust fixture，不得标“迁移完成”。

## WASM SDK / VERA20K 能力审计与上游 PR 设计

提供的 SDK 已暴露大量基础能力。`rust/vera20k-sdk/src/props.rs` 包括 `Ammo(16)`、`PassengerCount(19)`、`TransportSpaceLeft(20)`、`DisguiseType/Owner(23/24)`、`Cloaked(25)`、`PrimaryWeapon/SecondaryWeapon(50/51)`、`Ore(95)`、`Passengers(130)`、`Passable.*(173–180)`、`Destination(181)`、`WeaponReady(182)`、`Deployed(183)`、`Parasite(185)`、`ControlDomains(188)`、各类 Factory Type/Progress/Ready/Queued(189–212)、Zones、`Obstructed(226)`、`AutomationAllowed(227)`、`ProductionQueued(234)`、`SeatHouse(240)`。`Command` 0–30 还覆盖绝大多数普通玩家级行动。

引擎的合法观察实现是重要正面结论。`src/sim/ext_modules/client_reads.rs` 的 `SEEN_OBJECT` 只允许敌方可见实体读取 Type/Owner/Category/Health/Strength/位置/OnMap/UnderConstruction 等有限信息；非己方其它属性返回 hidden。伪装实体会对 viewer 显示 worn type/house，而真实 health fraction 保留；不可见目标直接 Gone。可见敌方 projectile 更严格，只暴露 Type/Category/坐标。这一实现满足“普通 Bot 不应获得内部全知状态”的基本方向；SkyLyn 应建立在这套合法观察上，而不是要求开放真实伪装身份。官方仓库也明确支持独立 `Bots/<name>.wasm` 和 `Copilots/<name>.wasm` 两种部署模型。citeturn391651search5

能力矩阵中的 “✓” 表示当前源码足够确认存在基础实现，“△” 表示部分支持，“✗” 表示缺少达到 SkyLyn 等效语义所需的接口。

| 能力 | 引擎机制 | ABI | Rust SDK | 普通 Bot 合法观察/动作 | 无副作用可行性 | 原生反馈/效果确认 | 结论 |
|---|---:|---:|---:|---|---|---|---|
| Fog/合法视野 | ✓ | ✓ | ✓ | ✓ | n/a | 观察式 | **现有接口基本足够** |
| 伪装对敌显示 | ✓ | ✓ | ✓ | ✓，按 worn 身份 | n/a | 可观察 | **足够，SkyLyn 未充分使用** |
| SeatHouse / ControlDomains | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | **足够** |
| 有效 merged rules | ✓ | ✓ `rules_get` | ✓ | ✓，过滤 scenario-sensitive section | read-only | n/a | **部分足够** |
| 引擎默认值/完整 resolved rules | ✓ 内部 | ✗统一接口 | ✗ | △ | ✗ | n/a | **ABI 缺口 P1** |
| 动态有效武器 | ✓ | △ primary/secondary + props | △ | own unit 部分 | ✗完整 target-specific query | △ | **P0/P1 缺口** |
| `CanFireAtTarget` | ✓ | ✓ prop | ✓ | own entity | ✓当前 target | n/a | **可用但表达能力不足** |
| Weapon cooldown | ✓ | ✓ `WeaponReady` | ✓ | own | ✓ | 观察式 | **基础足够** |
| 在途弹体 | ✓ | △ | △ | enemy 仅 Type/位置 | ✗完整预测 | 无因果关联 | **P1 缺口** |
| 原生通行属性 | ✓ | ✓ | ✓ | visible/current | ✓ cell query | n/a | **基础足够** |
| 原生路径查询 | ✓ | decide hook 有 PathFound | △非查询式 | △ | ✗普通 Bot 任意查询 | ✗ | **P0 缺口** |
| Ore 数量 | ✓ | ✓ `Ore` | ✓ | 当前可见 cell | ✓ | n/a | **足够** |
| 实际资金 | ✓ | ✓ Money | ✓ | own house | ✓ | 资金变化 | **基础足够** |
| 采矿订单 | ✓ | ✓ Harvest | ✓ | ✓ | △ | 任务/钱变化 | **基本足够** |
| 多生产类别总体状态 | ✓ | ✓ | ✓ | ✓ | ✓ | progress/ready | **部分足够** |
| 每个具体工厂 queue/订单归属 | ✓ 内部 | △ | △ | △ | ✗完整 | △ | **P0 缺口** |
| 建筑 Placeable | ✓ | ✓ | ✓ | own viewpoint | ✓当前状态 | n/a | **当前摆放足够** |
| 未来清障后 Placeable/出口 | ✓ 内部计算可组合 | ✗ | ✗ | ✗ | ✗ | n/a | **P1 query 缺口** |
| Passenger/capacity | ✓ | ✓ | ✓ | own | ✓ | passenger events | **基础足够** |
| 动态乘员武器 | ✓ | △ | △ | △ | ✗目标特异查询 | △ | **归入 effective-weapon PR** |
| Deploy/Undeploy | ✓ | ✓ | ✓ | ✓ | △ | Deployed/event | **基本足够** |
| Repair/garrison | ✓ | ✓部分命令 | ✓ | ✓部分 | △ | 状态变化 | **需 native probe，不先判缺** |
| Spy disguise | ✓ | ✓属性 | ✓ | own spy 可读 | △ | 状态可读 | **基础足够** |
| Spy infiltration effect | ✓ | 普通 order 可表达进入/相关命令 | △ | △ | ✗精确效果预览 | △ | **需 probe；部分效果 API 可能不足** |
| Engineer Capture | ✓ | ✓ CaptureBuilding | ✓ | ✓ | △ | ownership/event | **基础足够** |
| MCV pack/unpack | ✓ | ✓ | ✓ | ✓ | △ | 新旧实体关联弱 | **P0 lineage 缺口** |
| Superweapon basic launch | ✓ | ✓ | ✓ | ✓ | △ | event/status | **基础足够** |
| Chronosphere 两阶段 | ✓ | △ | △ | 需实测 | ✗明确 stage query | △ | **阻塞，先实验；可能 P0** |
| Ammo/air | ✓ | ✓ Ammo | ✓ | own | ✓ | 观察式 | **基础足够** |
| Dock/RTB/slot ownership | ✓ | △ | △ | △ | ✗完整 reservation query | △ | **P1 缺口** |
| Parasite | ✓ | ✓ prop | ✓ | own | ✓ | ✓ | **已有基础** |
| Mind control/control capacity/source | ✓ | △ | △ | △ | ✗ | ownership change 但因果弱 | **P1 缺口** |
| Radiation/chaos/magnetron state | ✓ | △/不统一 | △ | △ | ✗ | △ | **P1 特殊状态缺口** |
| OrderRefused | ✓ | ✓ | ✓ | ✓ | n/a | reason 充分 | **已有** |
| caller correlation id | 引擎内部 command 有上下文 | ✗ | ✗ | ✗ | n/a | ✗ | **P0 缺口** |
| budget_left | ✓ | ✓ | ✓ | ✓ | ✓ | n/a | **足够** |
| 批量 snapshot/一致性 revision | ✓ 内部 | △ find page | △ | △ | △ | n/a | **P1 缺口** |
| Native generic micro routines | ✓ RoutineKind | ✓ Action | ✓ | 权限需区分 sim/client/bot | △ | △ | **不可当作普通 Bot 已可用，需 probe** |

需要特别避免一个错误：SDK 中的 `Action::*` 与 `Order::*` 不是同等级权限。`Action::fire_weapon`、`add_passenger`、`attach_routine` 等属于 simulation-module/native action 能力，不能因为枚举存在就假定独立普通 Bot 可以合法直接调用；WASM Bot 的核心控制面应该优先使用 player-equivalent `House::order`，除非引擎明确授予 Bot 特定 sim action 权限。

确认值得上游提交的 PR 卡如下。

**PR：Target-Specific Effective Combat Query — P0。** 影响战斗微操、counter production、IFV/OpenTopped、部署/elite、特殊武器。v4 可直接访问已经解析的有效对象与 rules，WASM 当前只有 Primary/Secondary、WeaponReady、当前 `CanFireAtTarget` 等离散属性，无法可靠回答“此单位在当前状态下针对目标会选择什么 weapon/effect”。建议在 `crates/wasm-ext/abi` 增加只读 query，例如 `combat_query(actor,target,kind)`，返回 selected weapon type、CanAcquire/CanFire/CanAffect、minimum/effective range、ready frames、effect flags；不能返回观察者无权知道的目标隐藏属性。SDK 封装为 `Techno::combat_against(target) -> Result<CombatFacts,Status>`。Unknown 必须与 false 分开。验收覆盖 IFV passenger、SREF、deployer、elite、AA/AG、immunity、disguise。未合并前 SkyLyn 用 rules model + 当前 own-unit properties，有不确定项时保守降级。

**PR：Native Path Query — P0。** 影响所有移动、风筝、运输、工程师、间谍、扩张。引擎内部已有原生 pathfinder，ABI 的 `PathFound` 属于 decision/interception，不是任意只读查询。新增 `path_query(actor,destination,flags,max_nodes)`，返回 `Reachable/Blocked/Unknown`、cost、有限 path prefix、最后可达 cell、failure reason；不得模拟不可见动态障碍的真实位置，查询结果只能依赖 viewer 合法地图事实或 actor 自己真正可使用的 native path knowledge。SDK 返回有界 vector，不允许无界路径。未合并前用 passability A* + Native Move 实际进度纠偏。

**PR：Order Correlation / Receipt ID — P0。** 影响 L4 去重、重试、Task 因果确认以及所有不可逆动作。当前 `Order` 只有 command/target/value/units，`OrderRefused` 和 `Commanded` 没有 caller correlation。增加可选 32/64-bit `client_token`，Commanded/OrderRefused 原样回显；不参与 simulation gameplay semantics，必须 deterministic。旧 ABI 无 token 时保持兼容。SDK 提供 `order_with_token`. 未合并前，同 Actor 的不可逆同类命令串行化并通过状态差分确认。

**PR：Production Instance Facts — P0。** 影响多工厂并行、生产暂停/恢复、订单归属、regional production。现有 house-level Factory_* 只能表达类别总体状态，不能稳定重建每个 producer 的产品、进度、等待出口和 primary ownership。建议为 own factory 暴露 `FactoryKind/CurrentProduct/Progress/Suspended/Ready/QueueDepth/Primary/ExitBlocked`，并在 ProductionQueued/Completed/Cancelled event 中加入 factory ref 与 product/ref token。普通 Bot 仅能读取己方。未合并前必须保守将同类别生产视为共享 lane，不能宣称复刻 v4 multi-line 行为。

**PR：Entity Transformation Lineage — P0。** 影响 MCV↔Construction Yard、部署型单位、未来任何 old-handle→new-handle 转换。新增 `Transformed { from,to,reason }` 事件或 `LineageId`，使 L2 对同一资产的任务、保护、resource commitment 能跨实体重建。必须只向有权观察变换的一方发送。未合并前占领/打包流程在变换后暂停，只有满足 owner/type/location/time 多重强证据才重绑定，绝不能“取附近最近 MCV”。

**PR：Visible Projectile Combat Facts — P1。** 影响集火溢出、躲炮、火炮/导弹、预计伤害。当前敌方可见 projectile 只有 Type/Category/位置。建议只对已经可见 projectile 暴露合法的 owner relation、target ref（如果目标本身合法）、weapon/projectile type、velocity、预计 native impact frame 或 remaining travel；不能因此泄露隐藏 shooter/target。若某字段会暴露隐藏信息返回 Hidden。未合并前只做类型+运动轨迹的有界估计，不声称精确 expected damage。

**PR：Resolved Rule Facts — P1。** 影响 MOD 泛化与默认值。`rules_get` 给 merged raw INI value 是优秀基础，但 SkyLyn 仍需自己复制引擎默认、引用解析和特殊机制解释。建议新增少量 typed `effective_type_prop`/`effective_weapon_prop`，重点只覆盖容易与 engine default 偏离且策略关键的字段；不要让引擎实现 SkyLyn 的策略。返回语义必须区分 `Explicit/Default/Inherited/Unsupported/Hidden`。未合并前保留规则证据链并把未确认默认值标 MODEL/UNKNOWN。

**PR：Snapshot Generation / Paged Completeness — P1。** 影响大局 200+ 实体的一致事实帧。现有 Find 分页和单 prop read 能工作，但需要明确一次 callback 内分页是否共享 simulation revision，并能检测页间世界变化。增加轻量 `snapshot_generation()` 和 page continuation generation；generation 不一致则客户端丢弃本轮集合重读。不得复制全世界隐藏数据。未合并前在一个 simulation callback 内完成关键页并记录 tick，超预算集合标 `Incomplete`。

**PR：Special-State Relations — P1。** 影响心控、磁电牵引、混乱、辐射、寄生、维修/支援。现有 Parasite 等单项 property 不足以统一表达 source/receiver/capacity/remaining/immune。建议不是添加一个万能 enum，而是开放最小原生事实：`ControlSource`、`ControlSlotsUsed/Capacity`、`StatusKind+Source+Remaining` 的 viewer-safe query。只暴露自身或合法可见目标的可观察状态。未合并前这些能力只在明确能从 owner/status 差分确认时自动化，否则作为 Conditional/Unknown。

**PR：Native Placement/Exit Feasibility Query — P1。** 当前 `Placeable` 已真实调用 build-area 和 BuildingType `CanPlaceAt`，因此“当前顶左格能不能放”不缺；缺的是给规划器的 footprint/exit/candidate diagnostics。新增 `placement_query(type,cell)` 返回 footprint cells、具体失败原因、factory exit obstruction，不支持“假想先清掉未知对象后能放”的作弊查询。未合并前用 Placeable 枚举 + 自建 footprint/traffic 模型。

所有 PR 都必须遵守一个原则：**引擎只提供可靠事实、原生机制查询、动作与回执；战略权重、目标选择、ROI、部队编成、战术组合仍在 SkyLyn。**

## 超越 AutoPlay v4 的实战增强方案

SkyLyn 超越 v4 的重点不是把每个 heuristic 换成昂贵规划器，而是利用新架构消灭 v4 的几个系统性误差：静态阈值、错误能力抽象、火力溢出、跨任务资源竞争、合法情报和内部全知混用，以及命令提交与实际效果混淆。

| 增强 | 实战收益 | 实现成本 | Host 依赖 | 预算策略 | 验证 |
|---|---|---|---|---|---|
| 实际收入/消耗现金流预测 | 少停产、少闲钱、扩产更合理 | 中 | Money/Ore/factory/delivery | 事件驱动 O(1) 更新 | idle cash、starvation、产能利用率 |
| 动态科技/扩产 ROI | 不按固定时间无脑 tech | 中 | production facts | 低频 120–300 tick | 同资源下军力/科技 timing |
| 有效武器驱动单位价值 | MOD、IFV、elite 更准确 | 高 | EffectiveCombat PR | type cache + dirty state | counter matchup 对照 |
| 敌方“能力”而非 tag 反制 | MOD 泛化、特殊单位处理更好 | 中高 | rules + legal intel | 类型级聚合 | 固定 tag baseline 的交换率 |
| 冷却/射程/在途攻击微操 | 减少白送与过量集火 | 高 | cooldown/projectile/path | 只在局部战斗 Q0/Q1 | damage taken / damage dealt |
| 火力 allocator | 显著减少 overkill | 中 | projectile facts 可降级 | 每局部 cluster 有界 bipartite | overkill HP、TTK、目标存活数 |
| 局部 frontage/地形推演 | 狭道、射击位更强 | 中高 | path/terrain | 候选 ≤N，事件数硬上限 | choke map 交换率 |
| 支援/维修/运输动态组合 | 保存精英/稀缺资产 | 高 | transport/service/state | 仅 active operation | asset survival、repair ROI |
| 风险预测 + 侦察价值 | 减少盲追、合理 scout | 中 | legal memory | belief envelope 而非 full probability | ambush loss、intel freshness |
| 防御塔顾问 | 建塔更少封路、覆盖更实用 | 中 | placement/effective weapon | build event 时运行 | defense survival / traffic |
| 间谍渗透顾问 | 特殊机制真正产生战略价值 | 高 | disguise/detection/path | 单 spy 有界时空搜索 | infiltration success/effect |
| 小队区域交战顾问 | L1/L2 能比较攻/等/撤 | 高 | combat/path/projectile | Q3 分帧 | loss/time prediction calibration |
| 多阶段 Operation 自恢复 | 长任务不因一步失败崩溃 | 中高 | receipt/identity | active task only | injected refusal/asset loss |
| 统一 effect model | 特殊武器不再错误算 DPS | 高 | rules/status | type-level cache | 专项原生 fixture |

经济预测应采用真实 closed-loop：

```text
Expected Net Cash(t)
 = Current Cash
 + Scheduled Harvester Deliveries
 + Other Income
 - Committed Construction
 - Production Burn
 - Repair/Service Burn
 - Reserved Emergency Floor
```

不要把 `Storage`、矿车载量或理论采矿速度直接视为收入。每类矿车学习 `mine → travel → queue → unload → return` 的实际周期，用指数平滑或稳定窗口预测下一次 delivery；预测本身只用于规划，不改变真实账本。

生产/科技投资可以比较“增加一个 War Factory、Tech Lab、refinery、miner 或战斗单位”对未来一段窗口的边际军力/收入，但不要输出伪“胜率”。应返回例如 `cash_gap`, `extra_throughput`, `time_to_first_extra_unit`, `risk_exposure`, `dependency`。只有对该地图/规则有历史校准以后，才允许 L1 使用经验胜率作为额外特征。

兵种反制从：

```text
enemy_tag = Tank -> build AntiTank
```

改为：

```text
Observed enemy capability distribution
  = armor classes
  + effective ranges
  + mobility
  + target domains
  + special effects
  + detection/control/immunity
  + expected operational availability

candidate unit marginal value
  = expected useful effect against that distribution
  - vulnerability
  - production time/cash/tech opportunity cost
  + composition synergy
```

这样才能真正支持 YR 和 MOD。

火力分配不需要求全局最优。每个局部 combat cluster 维护：

```text
remaining_effective_hp(target)
- confirmed incoming damage
- conservative in-flight expected damage
```

然后优先分配下一发能最大降低敌军有效能力、且不过量的 shooter。对控制武器、Temporal、mind control、repair、area effect 使用独立 utility，不转换成假 DPS。

L3 风筝应至少比较 `HoldFire/ContinueAttack/StepBack/SideStep/Retreat/Reacquire`，将自己的 `weapon_ready_in`、目标进入射程时间、移动时间、转向成本、最小射程和当前 projectile exposure 放到同一短时域。C92 `l4::Executor` 已有好的雏形：只有在真实交战、native target 持续、可安全打断、移动后能在 reload 窗口内返回时才做 diversion；这部分应保留，而不是用每个 tick 的距离比较替换。

三个重点顾问应直接进入生产运行链，而不是作为离线 API：

**防御塔选址**由 L1 提出保护资产和预算，L0 枚举合法 footprint/覆盖/盲区/支援/供电/交通，L2 预留资金和建设能力，building Actor/L4 提交 Place；任何 Placeable、power、出口、敌情变化使建议失效。巨炮必须纳入 MinimumRange，Prism 必须纳入 support network，Tesla 必须纳入 power/charge。

**间谍渗透**由 Operation 持有目标和必要 support，不由“spy group actor”控制。L3 Spy Actor 自己比较直达、绕行、等待、请求 escort/transport；L0 只能使用可见 detector 和历史 memory，不得根据隐藏狗的位置规划完美路线。

**小队区域交战**不是“把 squad 变成 Actor”。L0 可以对参与者集合做有界模拟；L2 分配 Operation/角色/资源；每个 Actor 仍选择本地射击位、退路、目标。只有实际 actor commitments 的总和形成联合行动。

## 实战基准、工程验收与公平对照

源码实现、静态审计、编译、WASM load、原生 contract test 和完整对局必须分别打标签。当前研究只能确认**静态源码层**；本环境缺 `cargo`，且未运行 VERA20K native match，所以不能声称 SkyLyn 已达到 v4。

建议建立同一 `BenchmarkManifest` 驱动两边：

```rust
struct BenchmarkManifest {
    map: MapId,
    seed: u64,
    side: Side,
    country: Country,
    opponent: Opponent,
    rules_hash: Sha256,
    engine_revision: String,
    sdk_revision: String,
    start_resources: i64,
    fog_policy: FogPolicy,
    control_domains: ControlDomains,
    max_ticks: u64,
}
```

公平对照最关键的规则是：**v4 也必须在与 SkyLyn 等价的合法观察条件下运行。** 如果 AutoPlay v4 使用内部 omniscient census，而 SkyLyn 使用 WASM fog，则结果不是策略能力对比。因此 v4 baseline 应强制 `AUTOPLAY_HONEST` 等价模式，并对任何无法降权的内部信息单独标记。双方同地图、同 rules hash、同起始资金、同国家、同 seed、同对手和相同 command-rate 限制；如果内部 v4 没有 WASM 指令预算，则“CPU/预算”不能直接横向比较，只比较游戏行为，另外单独测 SkyLyn host budget。

最低实验矩阵应覆盖 Allied/Soviet/Yuri 三阵营及至少两个国家变体；小/中/大地图；富矿/贫矿/分散矿；纯陆地、跨桥、海岛；固定 deterministic seeds 和外部对手集合。每组不能只跑单局，至少形成足以观察方差的 seed batch；但报告胜率前要先给样本数与区间。

核心指标与初始验收阈值建议如下。这里的阈值是**工程 gate，不是“成功概率”预测**：

| 领域 | 指标 | 首个 v4-parity gate |
|---|---|---|
| 开局 | first refinery / war factory / combat unit timing | 在同规则 seed 集合中中位数不劣于 v4 超过 5%，且无明显 tail regression |
| 经济 | idle cash ratio | 不高于 v4 +10% 相对差；不能以停产换低现金 |
| 生产 | production idle while affordable | 不高于 v4 |
| 采矿 | harvester loss / delivered credits | 不劣于 v4；死亡后恢复时间不高于 v4 +10% |
| 扩张 | viable remote ore capture rate | 不低于 v4 |
| 战斗 | damage dealt / value lost | 中位数至少 v4 parity |
| 集火 | overkill damage ratio | 明显低于 v4，目标建议至少降低 20% |
| 风筝 | ranged matchup loss ratio | 对指定可风筝 matchup 不劣于 v4 |
| 撤退 | valuable unit survival after retreat trigger | ≥ v4 |
| counter | response latency from observed threat to production commit | ≤ v4 |
| 特殊机制 | task completion/effect confirmation | 不允许 false-positive success |
| 联合行动 | operation abort/recovery after injected failure | 所有失败都进入定义状态，无永久卡死 |
| 长局 | 60–120 分钟 | 无 task/resource leak、ID reuse 错绑、无无界 cache |
| 命令 | native refusal rate | 正常稳定阶段 <1%；高拒绝场景必须可解释 |
| L4 | duplicate irreversible order | **0** |
| 合法观察 | hidden-state differential test | **0 个输出差异**，当合法输入完全相同时 |
| 确定性 | same seed/config | action trace hash 完全一致 |
| WASM | budget exhaustion | 正常帧 <0.1%；压力帧允许 partial result 但不能错命令 |
| 内存 | steady-state heap | 长局达到平台，不随 tick 单调增长 |

“超过 v4”必须要求至少三个层面同时成立，而不能只看胜率：经济效率不下降；战斗交换/任务完成显著改善；同合法观察条件的对局胜率在独立 seed set 上改善。尤其对局胜率必须报告 confidence interval，不能把少量固定 seed 的赢局直接称为更强。

测试应分六层：

| 层次 | 内容 |
|---|---|
| Static | source call graph、layer ownership、无第二 native writer |
| Unit | rules/effect/path/cost/Actor candidate |
| Contract | SDK/ABI property/order/event 精确语义 |
| Native probe | 单机制真实 VERA20K 小地图 |
| Scenario | 经济、combat、capture、spy、superweapon 纵向任务 |
| Match | 完整 AI vs baseline，多 seed、长时间 |

原生最小探针应优先验证：fog/disguise；SeatHouse/ControlDomains；OrderRefused/Commanded 时序；WeaponReady/CanFireAtTarget；passenger dynamic weapon；Deploy/Undeploy；Placeable；生产线和 TakeProduct；Capture→ownership；UndeployBuilding→MCV identity；Chronosphere 两阶段；visible projectile；path blockage；player takeover/AutomationAllowed；budget exhaustion。

任何 API/机制无法确认时，验收结果必须是 `Blocked/Unknown`，不能通过“模型里算出来了”替代 native test。

## 最终实施包与 A–J 交付映射

本次研究的最终落地应按以下工程包执行，而不是再以 C93/C94 或“新增多少函数”组织。

| 交付 | 本规范给出的实施内容 |
|---|---|
| **A. AutoPlay v4 完整能力与战斗力来源审计** | `AssistBrain::think` 全闭环、Observation/Outbox/ControlBoard、经济/生产/战术/特殊机制、pass ordering、safety/reconciliation、关键缺陷与关键路径 |
| **B. C92 重构决策表** | `core` 保留扩展；Controller 降为 Runtime；Actor/L4 保留；未接入 policy 吸收或删；Opening 独立运行链删除；legacy 只读 |
| **C. WASM AI 目标架构** | Runtime、HostState、EffectiveRules、L0 十二模型、L1 Intent、L2 Operation/Task、L3 ActorBank、L4 ActionAttempt/Gateway、调度/缓存/数据所有权 |
| **D. 完整迁移矩阵** | WP-A 至 WP-R，按完整子系统记录 v4 来源、C92 状态、层归属、host 依赖、接入及验收 |
| **E. 可编码大型开发包规范** | P0/P1/P2 工作包、Rust 类型、目录、调用顺序、状态机和 DoD |
| **F. SDK/引擎能力缺口** | 逐项区分 engine/ABI/SDK/legal observation/action/feedback/effect；明确 existing/partial/missing |
| **G. 上游 PR 设计** | EffectiveCombat、NativePath、OrderCorrelation、ProductionInstance、TransformationLineage、ProjectileFacts、ResolvedRules、SnapshotGeneration、SpecialState、PlacementQuery |
| **H. 超越 v4 增强方案** | 现金流、ROI、能力驱动 counter、在途火力、frontage、运输支援、合法风险、三大顾问、多阶段恢复 |
| **I. 测试与对局基准** | 公平 v4 baseline、指标/阈值、六层测试、长局/预算/确定性/合法观察 |
| **J. 最短关键路径与并行包** | A合法 snapshot → B有效规则 → C L4 → D/E经济生产 → F战斗 → G/O战略协调；其余特殊体系并行 |

最核心的代码实施约束可以压缩成十条，后续任何 PR 如果违反其中一条都不应合并：

1. **只有 L4/Gateway 可以产生 native order。**
2. **Opening 不再拥有独立 Snapshot、Policy、Writer 或策略状态。**
3. **所有战略目标属于 L1，所有跨实体资源/承诺属于 L2。**
4. **每个可控实体都保留自己的 L3 Actor；Group 不是 Actor。**
5. **L0 返回事实、候选、效果、风险、未知和证据，不拥有战略偏好。**
6. **命令提交、原生接受、效果发生、Task 成功必须是四个不同概念。**
7. **不可见真实世界状态绝不能通过缓存、事件、预测或 debug metadata 泄露。**
8. **特殊效果不得在没有语义依据时折算成普通 DPS。**
9. **算法存在、测试 fixture 存在或迁移登记存在，都不等于功能已迁移；必须有真实 runtime caller 和 native effect test。**
10. **v4 的成熟行为优先保留其反馈结构和实战语义，而不是保留旧类层次和混合权责。**

最终建议的第一个可合并“大重构版本”不是一个功能不全的“新 Controller”，而应同时交付：**完整 Bot HostSnapshot、统一 Runtime、有效规则/能力核心、重做 L4 receipt、基础经济生产闭环、基础 combat Actor，以及删除平行 Opening runtime**。这会第一次把 C92 过去约 88 轮积累的算法从“迁移代码集合”变成真正连续运行的 WASM RTS AI。随后再把防御、运输、占领、间谍、海空、超武和高级特殊机制以纵向子系统接上同一 runtime。

剩余阻塞也应明确记录：附件中的 `vera20k-main.zip` 缺 `.git`，因此其精确 commit 不能从本地包证明；本环境没有 Cargo，未进行 Rust 编译、WASM loader、native probe 或完整 match；Chronosphere 两阶段、部分 repair/garrison/spy 语义、Bot 对 engine-side routine 的权限、若干 MOD 特殊状态仍需要最小原生实验才能最终定性。这些项目在实验前应保持 `Unknown/Blocked`，不得因 ABI 中存在同名枚举或属性就标为完成。当前外部官方仓库仍处于持续变化状态，WASM API 官方也明确仍是 preview，因此所有上游 PR 与 SkyLyn host adapter 都应绑定 API revision 并保留 capability negotiation。citeturn391651search0turn391651search5