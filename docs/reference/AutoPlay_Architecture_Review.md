# AutoPlay 独立化架构评审

**2026-12-15　｜　决策稿　｜　VERA20K / Rust / WASM**

## 1　结论与决策顺序

**建议独立开发，先以 Copilot 验证玩家委托，再把同一条行动链移到 Bot。保留五种职责，采用一个协调器、一套事实视图和一条命令出口。** L0 是按需调用的知识服务，L1 给出取舍，L2 持有所有跨实体承诺，L3 是单实体在承诺内的局部策略，L4 尽可能借用原生动作。L3 和 L4 最初可以在一个执行器里。授权与宿主适配独立于层号。

最值得保留的是玩家对行动的选择权。玩家可以留下自己愿意做的部分，把高频、精细、需要同步的操作交出去。系统从本局机制找出能做事的实体，明确哪些资源已经答应给谁，并以玩家有权观察的结果判断是否兑现。**同一意图在证据不足时能降低承诺、停止并归还资源**，比增加一个决策者更有研究价值。

### 五个最先会改变设计的风险

| 优先级 | 发现 | 决策后果 |
|---|---|---|
| P0 | 上游有 `UndeployBuilding` 编码。普通 Bot 自有建造场很可能过不了原生人类所有者或授权检查，见 §3.3 | 把能否打包按宿主列成独立能力。在验证前禁止 Bot 为回收目标投入不可逆成本 |
| P0 | 客户端身份关联有损，命令没有自带用户标签。部分操作没有 `Commanded`。客户端自动下令受每实体 15 模拟帧窗口约束 | 跟踪尝试、执行与结果三种证据。必须预先给撤离留时间。无法确认转换来源时不得自动接管陌生 MCV |
| P0 | SDK 示例的敌方筛选与客户端可读属性存在静态冲突。Bot 可读更宽，旧观察又依赖引擎内部能力 | 先验证可见性、伪装、分组和拒绝，再迁策略。两种模式应分别标注公平性 |
| P1 | 旧系统已有协同、任务和追踪，部分成功条件在占领时结束，后续由别处重新认领 | 把跨阶段目标保护和回收任务放在同一生命周期中。保留旧的提案来源、回滚与失效测试 |
| P1 | 有效 INI、编译后的规则、当前合法性、策略价值有不同含义 | 仅对已解释且能执行和验收的机制组合做自动泛化。未支持的机制保留未知值 |

### 先运行的三个实验

| 实验 | 最小输入与预期 | 失败会阻断什么 |
|---|---|---|
| A　授权移动，见 §10.2 | 未改引擎、单一可控对象。读分组、移动、观察到达、撤权，重复渲染不能重复提交 | 如果无法合法控制或停止，暂停该宿主发布 |
| B　可见敌人，见 §3.3 B | 在同一场景中比较 SDK 示例与受限字段查询，另改动不可见对象观察输出 | 隔离有问题的敌情策略或公平性声明，保留不依赖它的工作 |
| C　打包与归属，见 §3.3 A、C | 从己有建造场开始，对照玩家、Copilot、Bot，加入一个无关同型后继 | 只停用该宿主的严格 MCV 回收，独立验证移动与经济仍可继续 |

**阅读路径**　准备开发时先看 §3 接口表、§4 权责和 §10 验证步骤。追查历史故障从 §2、§5 入手。评估长期价值看 §6 规则、§7 跨游戏、§8 无障碍、§9 对照实验及 §11 待决策项。

### 证据与边界

- **O • 附件实读**　ZIP 中 Git HEAD 为 `cd3087b954f2bd07f415af6eff7e91a181e0ca73`，ZIP SHA-256 为 `e486675b380e2ab70362980b1bd498dfe8e313d912e8817a8982f67f84ade780`。使用附件解压后的相对路径和行号。已通读两份任务材料、旧设计、覆盖、维护及配置等文档，沿入口、控制、策略、规则、测试和原生实现追踪关键路径。未逐行审计引擎全部源码。
- **E • 上游实读**　[引擎固定快照 35750c844befec0d82f1c53de1a91a4eca331eab](https://github.com/YuriPlanet/vera20k/tree/35750c844befec0d82f1c53de1a91a4eca331eab)。**S • SDK 实读**　[固定快照 83628381d659f7b490ebba450504f7770864b642](https://github.com/YuriPlanet/wasm-sdk/tree/83628381d659f7b490ebba450504f7770864b642)。已核对公开仓库中的相关文件，两者没有在本机配对编译。
- **文档** 指规范、PR 描述或 RFC 的承诺。**推断** 指静态路径能支持但欠运行证据的判断。**提案** 包括 §4 起的契约、例子和验收标准，均未实现。**实测** 仅限 §10 列出的检查。历史故障缺少原始逐帧复现场景，不能唯一归因。

## 2　旧系统实际由谁决策、持有状态和下令

下文 O 的 `A/` 表示 `src/sim/strategy/assist/`，`C/` 表示 `src/sim/control/`，`B/` 表示 `src/sim/behavior/`，`M/` 表示 `src/app/match_runtime/`。表内文件后的数字是原文件行号。

### 2.1　两条策略入口与一条客户端执行链

**文档依据**　`autoplay/docs/spec.md` 的 V2.1、`architecture.md` 和 `coverage.md` 规定旧 L3 Strategy、旧 L2 Coordination、旧 L1 Execution，另有共享知识与 Host。覆盖清单是产品目标。`docs/ai-layers.md` 约束源码依赖，不能从层号推出运行时的全部所有者。旧 `docs/autoplay.md` 中的入口说明应以本快照的 app 代码为准。

**源码实读**　箭头表示实际调用、提交或回调，虚线表示观察与回执。旧层号仅标明设计意图。

```mermaid
flowchart TD
  UI["Offline controls"] --> H["AutoPlay session"]
  T["Ordinary simulation tick"] --> H
  H --> D["Host and ControlBoard"]
  D --> V["Observation and rules"]
  V --> A["AssistBrain default"]
  V --> P["Policy v2 opt-in"]
  A --> S["Old L3 strategy"]
  S --> J["Old L2 jobs and joint plans"]
  J --> L["Old L1 local proposals"]
  L --> O["Outbox and final review"]
  A --> O
  P --> O
  O --> G["Board goals and standing orders"]
  O --> I["Intents and direct commands"]
  O --> R["Managed routines"]
  R --> F
  G --> F["Goal and Funnel"]
  F --> K["Command gate"]
  I --> K
  K --> N["Native queue and simulation"]
  K -.-> A
  N -.-> V
```

1. `src/app/in_game_dispatch/autoplay_controls.rs` 27、39–104、120–188 安装单机客户端控制，排除网络、回放和自定义授权等不兼容情况。默认使用 `AssistBrain`，环境选择 `VERA20K_BRAIN=v2` 时才走另一策略。安装预算为 512。领域切换与手动保留在这里进入，暂停中也可改变委托。
2. `M/sim_tick_driver.rs` 2596–2659 处理 tick 与待提交输入，`M/autoplay_session.rs` 29–36、92–119、129 起只在新的普通模拟帧运行，投影编队，调用 `step_with_pending_input` 并维护 UI 状态。`src/app/state.rs` 118、`src/app/loading/transitions.rs` 653 和 `src/sim/autoplay/host.rs` 25–45、100–130 界定寿命。读档后不得继续沿用旧实例的未完成输入。
3. `C/board.rs` 446–538、581–647 刷新权限并构造只读观察，调用 `Brain::think(&RuleSet, &Observation, &mut Outbox)`。`C/brain.rs` 44、105、124–175、259–324、526–587 定义接口。`want` 数字较小者优先，同级先到者胜，`resolve` 由调用者组织。直接命令、Intent、挂接微操有独立通路。来源相同与目标值相同是两件事。
4. `C/board.rs` 653–736 处理意图等待、拒绝、微操挂接与直接命令，778–865 排除已有 managed 控制的单位，893–1054 轮转，1087 起预检部分协同行动，1181–1235 处理常驻目标，经 `B/order.rs` 99 的 `Funnel::prepare` 和 1264–1367 的准入与原生提交。`C/budget.rs` 29 的默认值是每帧轮转至多 64 个微操对象，安装参数 512 则是每帧命令预算。只有后续世界状态能证明任务真正完成。
5. `src/Cargo.toml` 31–32、`src/bin/autoplay-match.rs` 850–853、926 是 core 自带的 Assist 路径。另有**同名** `autoplay/src/bin/match.rs` 239、990–995、1067，支持 `--brain retail|v2`。`autoplay/Cargo.toml` 10–53 仍以路径依赖 core 和原生测试设施。`autoplay/src/policy.rs` 133、419、722、807、1073–1102、1196、1313–1330、1446 可见 profile、多个 manager、提案、分工和默认工作。该 runner 还要求启用 `retail-fixture`。仅迁出此 crate 会漏掉实际默认策略。基准必须记录 package、二进制摘要与选脑参数。

### 2.2　状态与竞争证据

| 事实或权限 | O 中实际持有者和写入点 | 交接或风险 |
|---|---|---|
| 真实实体、机制、队列、结果 | Simulation 和原生命令接收器。`src/sim/world/autoplay_compat.rs` 20–119、166–305 另给旧模块私有帮助 | 只读借用仍是强耦合。不能把借用对象直接换成 WASM 指针 |
| 玩家领域、分组、临时保留 | `C/board.rs` 59–111、136–169，`C/player_authority.rs` 10–107，app 投影与 pending input | 分组是玩家 0–9 组的内或外。旧保留含显式切换、约 90 帧实体和 15 帧阵营窗口，推断来源与显式授权要分开 |
| 观测和情报 | `C/observation.rs` 802–850、1995–2035、2144–2162、3746–3750，`A/mod.rs` 1293–1356 | 己方 census、敌方当前可见与记忆有不同寿命。旧路径按可见格筛实体并可持实际类型，不能据此担保伪装等价 |
| 目标、态势、预算 | `A/mod.rs` 404–828、1390–1458、1690–1696，`strategy.rs` 344–380，`plan.rs` 203–232 | 目标优先与安静期，扣除承诺和保留额，建造先用、编成用余量。次序本身隐含政策 |
| 专业任务与尝试 | `A/tasks.rs` 30–95、207–217、367–418、591–718，`tracked.rs` 270–320、553–645 | 专项 Job 按实体登记，提案前留快照，可结算或恢复。primary、paused、占领份额、运输等也参与恢复，不能删掉其中一本账就宣布统一 |
| 协同与资产 | `A/joint_ops.rs` 28–45、100–144，`asset_ops.rs` 89–122、361–502，`asset_recovery.rs` 20–36 | 有 Operation、地点阶段、转换等待与归航记录。对象粒度分别为行动、地点、实体，部分事实重叠，终点不同 |
| 本帧赢家与持续控制 | `C/brain.rs` 124–324，`C/board.rs` 778–1054，`C/micro.rs` 79–258，`B/managed/mod.rs` 33 起 | 目标竞争、常驻命令、原生例程、原始命令是不同寿命。微操已有退出和回退，勿再用第二个循环抢同一实体 |
| 回执和进度 | `A/mod.rs` 1970–1992、2178–2274，`C/brain.rs` 526–587 | 区分未入选、推迟、拒绝、已排队、已在执行。直接命令的布尔提交缺少同等的逐 Goal 回调。意图等待与普通拒绝也不总能一一还原 |

**确证有多处提案和事后修正。** `A/mod.rs` 1720–1755、1783–1854 安排运输、集结、占领、打包、规避、恢复、联合行动和出售，1860–1952 再裁决、保护战利品、审查并回填。`C/brain.rs` 的 `identical_goals_from_different_issuers_do_not_share_a_receipt`、`final_urgent_order_invalidates_a_joint_origin_even_with_identical_goal` 正是这种风险的回归资产。**未证实**同一单位同一帧被两个独立 AI 最终下令，也未证实重复访问就重复做昂贵计算。旧系统已有缓存、轮转和来源撤销。应分别计数提案、获准、实际提交、原生覆盖、每查询键的计算次数。

**回执异构是已确认的实现差异。** `C/board.rs` 659–685 对冷却中的 Intent 直接跳过，等待中的 `LaunchSuperWeapon` 有独立回调，其他等待走拒绝。718–736 的直接命令只在准入成功时额外追踪 Move。994–1055 的微操另分 Queued、Standing、Deferred、NotReady、Refused。应从这些语义迁出显式枚举。`A/task_receipt.rs` 57、124 与 `capability_receipt.rs` 60、126 是只读采样或提案统计，可保留其分析维度，不能拿来替代命令结果。

**空间和风险知识。** `A/strategic_board.rs` 168–201 调用 `intelligence::strategic_field`，`intelligence.rs` 50–94、158–192 区分实验性影子输入和实际有界场计算。`terrain.rs` 146、`threats.rs` 63、`recon.rs` 283、`navigation.rs` 21、209、`safety.rs` 2845、`site_risk.rs` 48、270 含空间、信息时效、停滞和风险逻辑。保留算法和测试，先测同一事实的调用频率、缓存命中和误差，再决定哪些上移到共享视图。

### 2.3　迁移裁决

| 旧资产 | 处理 | 新所有者与边界 |
|---|---|---|
| `Brain` 只读输入与提案、来源测试、单向依赖守卫 | 保留 | 每次决策只读同一版事实，单写入出口。重写依赖测试，保留原语义 |
| `AssistBrain`、strategy、plan、composition | 重构 | L1 持目标与政策，L2 认领生产额度，L0 做条件估算。清除对调用次序的隐式依赖 |
| tasks、tracked、joint_ops、asset_ops、asset_recovery | 重构 | L2 同一份任务和资源记录，L4 保存尝试证据，L0 持观测。地点统计可重建 |
| unit_role、combat_capability、空间与风险算法 | 保留并校准 | 游戏领域解释器，移除对引擎私有类型的引用。以原生小场景作对照 |
| Goal、Funnel、managed、原生寻路、采集循环 | 待验证，按宿主复用 | 保留控制语义和失败测试。能调用原生就交给引擎，客户端单独验证可达的退化版本 |
| Board、Observation、Host、app 面板与回放绑定 | 替换 | 两个薄适配器、一个本地授权网关。保留用户设置、生命周期和拒绝测试 |
| 历史 v2 的整套 manager、旧 CLI、环境读取、私有 compat 和 Simulation | 不迁移到 guest | 旧 runner 仅作参照。单独借鉴有对照收益的 manager 或测试 |
| 测试计划、场景清单、回放提取、候选检查和许可证据 | 保留 | 独立工具读取，不编进实时策略。详见 §10 |

`src/architecture_guards/mod.rs` 4534–4565 的 `sim_ai_layers_depend_one_way` 在生产代码中约束 behavior、control、strategy 的引用方向。旧约束“不得增加额外 commander”仍有价值。独立工程应把它落实成只有适配器能提交命令，不能把三层目录检查当成运行时单写者的充分证明。

## 3　上游边界与 API 覆盖审计

### 3.1　哪些成果已交付

| 材料 | 已核对的范围 | 对本项目的含义 |
|---|---|---|
| [VERA20K #5049](https://github.com/YuriPlanet/vera20k/pull/5049) | 查阅时为 Draft / WIP，讨论中已有战略否决、护送和任务追踪的历史 | 用来解释 O 的动机，不当成已合入能力 |
| [Issue #6400](https://github.com/YuriPlanet/vera20k/issues/6400) | 讨论把角色、信息、执行与额外优势分离，提出由宿主保障的标准玩家 AI、游戏 AI 和配对世界测试 | 很好的公平性测试依据。当前 Bot 的实际可读面仍须查代码 |
| [PR #6419](https://github.com/YuriPlanet/vera20k/pull/6419) | 已合入 `019b5c417a2cbb37215e64438ac61498de7c92c8`。离线遭遇战可选择安装的 Copilot，有效选择会打开自动化，默认关闭，有用户目录和随包版本 | 可沿用加载、选择与授权入口。PR 中网络房间的默认值不能推导任意在线可用性 |
| [SDK #11](https://github.com/YuriPlanet/wasm-sdk/pull/11) | 已合入 S，含可折叠面板、偏好迁移与示例。S 的示例为独立实现 | 可用作构建、生命周期与交互参考。没有证据表明旧 AssistBrain 已移植 |
| [E release.yml 226–248](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/.github/workflows/release.yml#L226-L248) | 上游发布固定 SDK `83129cced530fd10d73e11f31b44b332a2d1ce11`，构建示例、复制到 `dist/Copilots/`、跑加载验证 | 和 S 的提交号不同，内容是否相同需对树或成品比对。CI 同时测发布组合和拟采用组合 |

**定位索引。** 以下简写均指固定提交，链接可直接核查。

- E 的 [R 主 RFC](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/docs/en/rfcs/0001-wasm-extension-modules.md)、[Q API 附录](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/docs/en/rfcs/0001-wasm-extension-modules-api.md)、[ABI 常量](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/crates/wasm-ext/abi/src/lib.rs#L865-L890)、[客户端 ABI](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/crates/wasm-ext/abi/src/client.rs#L20-L28)、[客户端加载](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/crates/wasm-ext/src/client_module.rs#L119-L141)。
- E 的 X 为 `src/sim/ext_modules/`，含 [orders.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/orders.rs)、[client_reads.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/client_reads.rs)、[mod.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/mod.rs)、[props.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/props.rs)、[cells.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/cells.rs)、[actions.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/actions.rs)、[client_outbox.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/client_outbox.rs)。
- E 的 U 为 `src/app/ui_modules/`，含 [local.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/app/ui_modules/local.rs)、[mod.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/app/ui_modules/mod.rs)、[host.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/app/ui_modules/host.rs)、[storage.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/app/ui_modules/storage.rs)。另见 [skirmish_launch/bot_files.rs](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/skirmish_launch/bot_files.rs#L50-L221) 的摘要、复核读取和同名优先级。
- S 的 K 为 `rust/vera20k-sdk/src/`，含 [lib.rs](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/rust/vera20k-sdk/src/lib.rs)、[client.rs](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/rust/vera20k-sdk/src/client.rs)、[props.rs](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/rust/vera20k-sdk/src/props.rs)。AC 和 AB 分别指 [Copilot 示例](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/examples/rust/autoplay-copilot/src/lib.rs) 和 [Bot 示例](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/examples/rust/autoplay-bot/src/lib.rs)。

R 254、304、393、1029–1031 描述分别导入 `vera:client@1.0` 或 `vera:sim@1.0` 的普通 WASM 函数。WIT 仍是计划项。R 页首与正文出现不同版本标记。**发布契约以固定引擎、SDK 源码、实际导入导出及加载测试共同确定**，仅匹配命名空间不足以证明属性、时序和权限兼容。

### 3.2　同一决策核心，两份运行约束

| 维度 | Copilot / Player | Bot / Seat | 定位 |
|---|---|---|---|
| 实例与入口 | 客户端加载选中的 `Copilots/*.wasm`，本地 UI、热键、偏好 | `Bots/*.wasm` 按席位实例化，读 `SeatHouse`，启动和帧回调，无 Bot 规则写入阶段 | E U/mod 483–532、732–812，R 778–807，S AC 1674–1681、AB 619–652 |
| 时间与命令 | 每渲染帧可能调用，模拟步可重复或跳过。发往本地玩家命令流，不能假定同帧生效 | 每模拟帧预算，S AB 1542 的每 15 帧是示例选择。F 排队，F+1 命令步在玩家命令后处理，单位通常从 F+2 的对象更新响应 | E U/host 267–275、U/local 706–792，R 638，X/orders 1–19 |
| 授权 | 回放、旁观、无本地方会拒绝。自动指令要有 `AutomationAllowed` 且受窗口约束。有效玩家输入有单次例外，不借用它跑自动策略 | 只能给自己席位下令，默认认领四个原生 AI 领域，可归还。原生单位反应仍运行。新局用玩家经济规则，席位仍是电脑 | E R 748–754、778–807、972，X/orders 202–257 |
| 信息与公平 | 宿主按当前玩家过滤，尊重伪装、视野和归属，真实内部状态未必可读 | 模拟侧可见面更广。明确使用本席 `Visible` / `Revealed` 并限制属性、事件和派生量。额外经济、瞬产、免前置等一律禁用 | E X/client_reads 12–41、691–764，R 766–767、803 |
| 反馈 | 本地可接收有限己方模拟事件，追认来源为尽力匹配，隐藏引用可归零。模块本地故障导致 UI 和自动化消失 | 合法模拟事件及触发器，确定性队列与拒绝。超预算等停止后原生 AI 可在同帧接手，必须记为 Bot 故障 | E Q 647–669、737，U/local 1003–1105，R 807、935–936 |
| 回放与存档 | 录原生命令，读档重建模块，持久偏好不等于活跃计划，不可假定 Replay 重跑策略 | 模块参与重模拟和状态哈希，匹配文件摘要，存档涉及模块字节、内存、全局、队列和随机状态。保留旧构建供复现 | E X/orders 4–19，R 778–827、935–936 |

**没有通用逐命令回执。** E R 762 中 `Commanded.id` 是发出者类别，0 表示玩家，1 表示客户端模块尽力匹配，2 可表示模拟模块或原生指挥者。这个值无法唯一标识本地尝试。客户端的 DeployMcv、UnloadPassengers、ToggleInfantryDeploy 可能都编码为原生 Unload，且没有 Commanded。生产或资金类动作还可能没有主体 ID。对格式相同的命令必须把可观察效果、在途指纹和来源置信度分开存放。

**时间预算。** E ABI 与 R 1103、1117–1138 的主要边界为 Bot 每模拟帧和 Player 每渲染帧各 500,000 操作量级，线性内存各 32 MiB，初始化相应回调各 5,000,000。R 列单帧 1,024 事件、单查询最多 16 条子句，单次搜索至多检查 16,384 项且受回调预算约半数限制。模拟命令上限 256 条、4,096 个单位项、单条 1,024 项，S K/lib 1591–1615 的 Rust 封装还限制到 64。各限制在对应作用域内取交集。RFC 的计费量不能换算成实测毫秒。

**更紧的实时边界。** [E U/local 706–792](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/app/ui_modules/local.rs#L706-L792) 对自动命令实行每单位滚动 15 个模拟帧 1 次、阵营级 4 次。批量下令要各成员窗口可用。阵营级由 X/orders 290–302 的单位列表决定，不能拿“生产”开关代替。假设单位在 100 帧刚收到自动移动命令，101 帧发现危险，下一次自动指令最早在 115 帧，另加渲染和执行延迟。优先级再高也不能收回窗口。对硬期限短于响应下界的动作，改用有保证的原生行为、提前驻守或拒绝承诺。旧版逐帧闪避质量不能直接承诺。

### 3.3　三项源码反例直接决定可行域

**A　Bot 打包的授权断点，静态高置信，待运行证实。** E [X/orders 1–19](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/orders.rs#L1-L19)、565、734 把操作 7 转成 `UndeployBuilding`，模拟命令源为 `HouseOrder`。[world_commands.rs 464–467](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/world/world_commands.rs#L464-L467) 将它解为 `sender=None`，551–559 因而没有 `granted_source`，1299–1318 仍要算 `delegated`。[admission.rs 355–374](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/world/world_commands/admission.rs#L355-L374) 要求有来源且 FullControl。[world_spawn.rs 4813–4877](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/world/world_spawn.rs#L4813-L4877) 对建造场要求 `delegated || house.is_human()`，还查 `mcv_redeploy` 和受控状态。[house_state.rs 1851–1873](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/house_state.rs#L1851-L1873) 明确区分 Bot 的玩家经济和人类身份。[production_sell.rs 848–878](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/production/production_sell.rs#L848-L878) 在转换阶段再检查。

**推断**　普通非人类 Bot 自有建造场走这条路径时，即使类型与选项允许，也预计被拒。不能从“能下达命令”推导“可以回收”。单独跑人类原生命令、Copilot、普通 Bot 三组，交叉切换选项、建造状态和所有者。记录初次返回、执行拒绝、所有权、转换事件及新单位可操作性。若结果成立，向上游提交带最小复现的**规则语义问题**，由宿主决定正常席位是否应有该权。不可通过换命令、伪造委托或改规则取得权限。

**B　示例可能永远找不到可见敌人，静态推断。** [S AC 1564–1604](https://github.com/YuriPlanet/wasm-sdk/blob/83628381d659f7b490ebba450504f7770864b642/examples/rust/autoplay-copilot/src/lib.rs#L1564-L1604) 对对象同时过滤 `Visible=1` 和 `Relation=Enemy`，1630、1641、1651 附近消费。E [X/client_reads 111–146](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/ext_modules/client_reads.rs#L111-L146) 的非己方对象可读列表没有这两个属性，阵营公开属性有 `Relation`。727–729 对非己方禁读返回隐藏状态，889–901 子句仍经该门，X/mod 1810–1836、1910–1934 非 OK 不匹配。模拟侧的视点查询不能原样用于客户端。

候选 A/B 测试放置己方、友军、明敌、伪装者和不可见敌人。A 跑原查询，B 仅用客户端自动可见过滤加 `OnMap`、`HealthPercent` 等公开项，读投影后的 `Owner`，再在阵营引用上查 `Relation`（X/mod 1645）。记录每个状态码、页数和当前可见列表。B 应找出明敌，排除友军与未见对象，按可见身份处理伪装。若 A 也成功，先核对加载摘要、版本和实际子句求值，撤销该缺陷判断。若 B 成功而 A 失败，优先修 SDK 示例和契约测试。

**C　新旧实体关联在客户端可能被抹去。** E [world_spawn 4759–4769](https://github.com/YuriPlanet/vera20k/blob/35750c844befec0d82f1c53de1a91a4eca331eab/src/sim/world/world_spawn.rs#L4759-L4769) 在旧建筑销毁前产生双向 `Deployed(old,new)` 与 `Birth(new,old)`。Q 737 的客户端事件子集含 Birth，未列 Deployed。U/local 1067–1105 对交付时不可见的 `other` 清零，X/client_reads 606–620 对不存在实体不能给出可见证明。事件生成到转发间旧实体可能已消失。需实测两端交付顺序、是否保留旧 ID、丢事件与读档情形。即使只有一个新对象恰好在附近，也可能是工厂刚生产的同型单位。**严格回收默认要求可验证的身份链。**

### 3.4　API Coverage Audit

覆盖结论针对每行的狭义需求。等效仅指所列操作或事实。缺失指在本次核对的公开入口中未找到同等语义。未验证处不以猜测填充。行内中央两列对应 O 和 E/S。

| 现有调用者与需求 | 现有引擎接口 | 上游 WASM 对应能力 | 证据 / revision | 覆盖状态 | 建议处理与风险 |
|---|---|---|---|---|---|
| P0 会话、时钟和己方身份 | `AutoplaySession`、`Observation::tick` | client 帧和本地阵营，Bot SeatHouse | O M/autoplay_session 92–119，S K/client 118–153、AB 619–652 | 已等效覆盖 | 只认模拟时间推进。渲染重复仍消费 UI 事件 |
| P0 编队内外 | app 投影、`grouped_only` | own `ControlGroup`、Selected | O C/board 59–111，E U/mod 1029–1075、X/client_reads 711–724 | 已等效覆盖 | 仅限客户端成员判定，读失败不能当无组 |
| P0 玩家临时保留、源鉴别 | pending、显式手动表 | `Commanded.id`、本地匹配、拒绝 | O C/player_authority 10–107，E U/local 601–659、1003–1053 | 部分覆盖 | 来源不精确，显式保留优先。禁止据静默推定权限 |
| P0 敌方态势与记忆 | `visible_enemy_entities`、Perception | 分页查投影属性、Owner 关系、可见格 | O C/observation 1995–2035，E X/client_reads 691–764、889–901 | 可由组合查询推导 | 客户端按 §3.3 B 做。Bot 单用 `seen_by` 不会自动去掉隐藏项 |
| P0 旧规则图 | `Brain::think` 直读 RuleSet 和编译表 | `rules_get`、类型属性、枚举 | O C/brain 526 起，E X/client_reads 1040–1075，S K/lib 1625–1647 | 部分覆盖 | 合并文本受限，区分缺键、拒读、未支持。不能重演所有编译修正 |
| P0 受控移动 | `Goal`、Funnel、命令 | `Order::move_to`、Client / House order | O B/order 99，S K/lib 1488–1513、K/client 525–549 | 已等效覆盖 | 仅指发移动，抵达另查位置。X/orders 506–549 允许筛除部分成员 |
| P0 单次提案对应原生结果 | `orders_admitted`、deferred、refused | 即时状态、Commanded、OrderRefused、后续事实 | O C/brain 526–587，E R 762、Q 652–669、X/orders 835–883 | 部分覆盖 | 无回显 tag，多种 client Unload 编码无 Commanded。同目标尝试串行化 |
| P0 占领效果 | `can_take_building`、`engineer_takes_in_one` | CaptureBuilding 17、Owner、血量和事件 | O C/observation 2859–2942，E X/orders 565–582、734–798 | 部分覆盖 | 允许尝试可能只损伤或修理，按效果分支，禁止盲重发 |
| P0 建造场打包与权利 | `can_repack_yard`、`own_undeploy_origin` | UndeployBuilding 7，公开字段 | O C/observation 4172–4190，E §3.3 A | 部分覆盖 | 缺同等预判、精确落点与 Bot 成功保证。独立验证准入 |
| P0 转换来源 | `match_new_maker`、旧对象集合 | Birth.other，模拟 Deployed | O A/asset_recovery 151–212，E Q 647–664、737 | 未验证 | 按 §3.3 C 检查客户端。没有强证据时进入待确认 |
| P0 获取隐藏敌情、调用内部剧本、修改规则绕过限制 | Simulation 内部、调试或原生状态 | 客户端门控、Bot 特有高权限 | E X/mod 1313–1332，X/client_reads 1040–1075，R 766、803 | 不应开放 | 适配器只提供最小合法投影，连不可见候选个数也不能作为策略输入 |
| P1 矿车载货与运输状态 | `miner_cargo_bales`、`inside_transport` | Storage、Transport、PassengerCount、SpaceLeft | O C/observation 1432–1456、A/orders/mining 409，E X/props 248–263 | 可由组合查询推导 | 可判断已登载和占用。容量单位、矿种与满载边界需夹具对齐 |
| P1 乘载兼容、工厂交接、维修接触 | `can_enter_transport`、`own_factory_handoff`、`own_repair_service` | Enter 25、装载与任务公开量 | O C/observation 2604–2681、3436，A/composition 2342，E X/orders 72–84、734–798 | 部分覆盖 | 空位不保证可进入。Enter 会改变任务，不用真实写入做预检 |
| P1 生产类别、排队与完成 | `factory_line`、ready、精确进度、维修承诺 | 己方六类 Factory 的 Type / Progress / Ready / Queued | O C/observation 1780–1953、A/investment 88，E X/props 654–683 | 部分覆盖 | 批量取类别，生产完成还要跟踪放置和实体，未知花费保留上界 |
| P1 摆放、排障后预测 | `placement_admits[_after_units_leave]` | Cells + 类型视点 Placeable | O C/observation 3565–3662、A/build 2292，E X/cells 184–238 | 部分覆盖 | 可问当下建造格，不推导假想移走后结果或 MCV 部署 |
| P1 路径与局部危险 | `can_reach`、perimeter、`own_route_prefix` | Land、Height、Zone、可见占用、桥面 | O C/observation 957、2543、4214，A/safety 1592、1842，E X/client_reads 148 起 | 部分覆盖 | 局部有界搜索加进度校正。旧路径前缀取至多 24 项，旧区域格缺失也可能乐观返回 |
| P1 原生路由前缀与在途弹体全集 | 路径内部、`incoming_shots` | 可见单体有限属性，未找到等效枚举和前缀 | O C/observation 2356–2392、2543、A/dodge 685，E Q 1633–1640、X/client_reads 132–135 | 缺失 | 退为预防性风险判断。仅考虑合法可见危险或原生避险，不请求隐藏弹道 |
| P1 当前目标适配和乘员效果 | `engage`、`fire_estimate`、`active_gunner_weapon` | WeaponReady、模拟侧 Engage 需对象视点 | O C/observation 1511、1604、1713、3243，E X/props 50–65、614–628，S K/lib 1856–1864 | 部分覆盖 | 客户端视点被限制，SDK 常规 seen_by 接受阵营。核实低层查询，禁止把临时失败当机制不兼容 |
| P1 原生微操和退出 | `managed_fallback` | 模拟 AttachRoutine / DetachRoutine，Retreat、Kite、SpyApproach、AirSplit | O C/micro 79–258，E R 774–776、X/actions 1002–1151，S AB 1463–1533 | 部分覆盖 | 每单位一个，来源上限 512，错开执行且可能自动脱离。Player 无同等挂接 |
| P1 超级能力可用与定点合法性 | `ready_super_weapons`、`super_target_admits` | 自有能力引用、属性、Launch 类命令 | O A/super_ops 111、C/observation 3819、3955，E X/client_reads 894、X/orders 734–798 | 未验证 | 对照禁用区、金钱和多阶段状态，缺少无副作用预判时不试射 |
| P2 偏好与诊断 | 环境变量、磁盘、旧 CLI | Player 本地 KV，模拟侧模块状态、限额日志 | O tools/autoplay_candidate_check.py 44 起，E U/storage 38–46、R 304、1134 | 部分覆盖 | 配置显式注入，诊断外置，禁止依赖文件、网络和墙钟 |

上表的 21 项按用途选取，不能按行数计算“迁移完成率”。例如普通移动完全可表达，只要目标身份、授权或结果读回有一项不可靠，完整回收仍不可交付。

### 3.5　可落地的适配与上游请求

- 一个共享内核只收过滤后的值和有界查询结果。按**所有权、可读属性集合、时效**分组使用 `get_many`。Q 315 指出遇非 OK 有首个失败状态语义，失败批次拆小复查，不把未读单元填零。`find_page` 空页而 `next≠0` 必须继续，跨帧分页标记完整度，不能把未扫到当死亡。事件更新脏集合，周期做低频全面校对。
- Bot 采用固定迭代顺序、定点或有界整数、确定性择优与自有种子。公平投影要过滤伪装、财力、任务、事件、衍生统计、搜索截断及排序。隐藏单位增加可能让同预算下可见页变短，单用可见性过滤仍有侧信道。做两个可见历史相同、隐藏世界不同的对照，比较**净化后的输入、候选、输出与首次分歧帧**。在宿主没有硬隔离前只称自限 Bot，测不过就分榜。
- 首选通用上游修补依次为①纠正示例查询并补宿主一致性测试，核实正常席位打包语义，②仅对自己控制的转换提供不泄密的前驱关联，提供逐实体尝试标识回显与明确拒绝，③在实测确有瓶颈后增加视野安全的批量合法性、编译后能力摘要或等价观察配置。未知敌方阻挡不能通过预检变成探测器。每项都要有隐藏世界对照和计费测试。
- 不请求 `get_assist_brain_state`、原生 AI 工作队列、任意内存视图、强制任务成功接口或绕过限频的紧急命令。上述增强均不阻断首个移动闭环。构建、选择入口和验收步骤见 §10.2。

## 4　架构决策记录　｜　保留职责，减少有状态边界

### 4.1　三个有实质差异的组织方案

| 方案 | 谁拥有进行中的行动 | 优点 | 何时会失败 |
|---|---|---|---|
| A　五个常驻模块顺序传递快照，各自有工作队列 | 各层缓存上游批准和下游进度，逐级回报 | 更新节拍天然分离，适合已有独立进程和明确延迟的外部系统 | 跨层撤权或身份替换无法靠 FIFO 保序解决。WASM 内重复物化与版本同步成本高，L0 易变全知调度器 |
| B　集中式 L2 + 按需 L0 + 单实体执行器，推荐 | 一个协调器持任务、资源和跨实体条件。L1 持政策，L3 与 L4 共享执行器的生命周期，网关单独持尝试 | 可按帧确定性推进，撤销和交接在一处落账，单实体行为可单测。复杂行动只需定义领域阶段 | 需明确控制 L2 体积与预算。若把每一步行走也登记为全局 Task，会退化成集中微操 |
| C　Actor 接单并自行协商资源，中心只发目标 | 单元本地计划和局部承诺，靠竞价与协议协调 | 真正分布式、通信有限或各方私有目标时有意义 | 单 WASM 已共享视图，还需处理竞价收敛、跨角色屏障和死锁。撤权和复盘更难，破坏 L2 唯一登记原则 |

选择 B 的前提是单席位内可集中仲裁、一个写出口，且主要行动有可观察结果。只有当第二游戏的多个控制者确实不能共享协调状态，才重评 C。A 的异步边界只留在外部高层意图输入。简单的“守住此区域”可以用一个 Task 和一次原生驻守完成，完全无需建立多阶段对象。

### 4.2　权力方向和数据方向分开看

**图一　决策权限。** 实线授予有限执行权，虚线为约束或请求。L0 没有向任何实体下令的权力。最外层权限独立作用于计划与提交两个时点。

```mermaid
flowchart TD
  P["Player delegation"] --> A["Authority policy"]
  A -.-> D["L1 objective owner"]
  A -.-> C["L2 task and resource owner"]
  D --> C
  C --> B["L3 individual actor"]
  B --> S["L4 skill"]
  C -->|"House action"| S
  B -.->|"Request"| C
  S --> G["Single command gateway"]
  A -.-> G
  C -.->|"Lease and protection"| G
  G --> H["Native authority"]
  K["L0 evidence and options"] -.-> D
  K -.-> C
  K -.-> B
```

**图二　一次更新的数据流。** 箭头指向消费者，回路跨时刻。读入与写出由同一宿主适配器的两端承担。只有实线出口接 SDK 写操作。

```mermaid
flowchart TD
  H["Host events and reads"] --> V["Filtered snapshot"]
  V --> K["L0 cached queries"]
  V --> R["Reconcile prior attempts"]
  R --> W["L2 task store"]
  K --> D["L1 decision"]
  D --> W
  K --> W
  W --> M["Mandates"]
  M --> E["Actor and skill step"]
  K --> E
  E --> Q["Proposals"]
  Q --> G["Validate and submit"]
  V --> G
  G --> J["Attempt journal"]
  G --> O["SDK writer"]
  J -.->|"Next update"| R
  O -.->|"Observed later"| H
```

### 4.3　所有权矩阵

| 唯一写者 | 可读和可调用 | 唯一可写的事实 | 禁止与退出条件 |
|---|---|---|---|
| 宿主、Game Adapter 读端 | SDK、回调、合法批读 | 真实世界归宿主。适配器持视图版本、时钟、实体代际、读完整性和事件游标 | 不做策略，投影外引用不得进内核 |
| 授权控制器 | 玩家开关、域、编队与保留、宿主信号 | `grant_epoch`、准许范围和保留项 | 策略不能改授权。信息不足则缩小可用集 |
| L0 知识服务 | 视图、规则数据、解释器依赖 | 派生事实及来源、时效、估计区间和候选 | 不持任务和意图，不许因候选高分就预留实体 |
| L1 目标选择器 | L0 候选、玩家目标、当前承诺摘要、可选外部建议 | 目标版本、效用取舍、资源上限、风险边界、放弃条件、允许的次优目标 | 不派实体，不占队列，不把 LLM 结果直接送往 SDK |
| L2 协调器 | 目标、能力、状态证据、Actor 请求、尝试日志 | Task 生命周期、角色绑定、全部稀缺资源和保护承诺、跨实体计划阶段 | 只能授予权限子集。不会写世界事实或追认低层无法证明的成功 |
| L3 单实体状态机 | 自身事实、局部条件、当前任务授权，调用 L0 与 L4 | 局部路线选择、恢复进度、短期记忆、需求提案 | 无任务时空闲，原生反应可继续。不得改目标、占用他人或建立第二份全局任务 |
| L4 技能执行器 | 受限局部步骤、当前状态与上次回执 | 单次动作阶段、重试请求、原生例程附着意图和停止意图 | 只给网关提案，不认领任务成功，不在原生持续动作旁重复驱动 |
| 命令网关和适配器写端 | 授权、有效租约、保护、尝试日志、宿主限额 | 提交尝试、即时结果、窗口和在途关联。只有它能触达 SDK 写端 | 不能分配资源或放宽权限。原生命令接收器仍有最终否决权 |

L0 可给出“南侧有可回收候选，可信度中等、路径不明”，L1 可决定“保经济底线，优先回收，不接受仅占领”，L2 才能决定“绑定哪位工程师、何时出发、何时撤回”。L3 可绕过临时堵点，前提是仍在授权范围、时间窗和风险上限内。若绕路要借运输工具或穿过受保护区域，只能提出 `Need`。L4 处理输入时序、去重、原生例程注册与失效，不重新择目标。

### 4.4　最小契约与调度顺序

以下为语义草图。先用普通类型和枚举，暂不固化公开插件 ABI。

```rust
struct Version { session: Session, objective: u64, grant: u64 }
struct EntityKey { world: Session, native_id: Id, incarnation: u32 }
struct TaskKey { id: Id, generation: u32 }
struct Lease { resource: Resource, holder: TaskKey, fence: u64, until: Tick }
struct Decision {
    version: Version, based_on: SnapshotId, valid_until: Tick,
    objective: Goal, must_hold: Bounds, alternatives: AllowedGoals,
}
struct TaskSpec {
    effect: Predicate, roles: Requirements, maintain: Vec<Invariant>,
    earliest: Tick, deadline: Tick, no_progress_limit: Duration,
    cancel: ExitPolicy, evidence: EvidencePolicy,
}
struct Mandate {
    task: TaskKey, actor: EntityKey, rights: Vec<Lease>,
    limits: Bounds, allowed_skills: SkillSet, version: Version,
}
enum ActorOutput { Step(Proposal), Need(Request), Wait(Reason), Unable(Reason) }
struct Attempt {
    local_id: Id, task: TaskKey, actor: Option<EntityKey>, version: Version,
    fences: Vec<Fence>, submitted_at: Tick, fingerprint: Fingerprint,
}
enum Observation<T> { Known(T, Stamp), Unknown(Reason), Stale(T, Stamp) }
```

1. **读与对账。** 每次回调先收授权、事件和必要的己方变化。按原始顺序归档。撤权、死亡和世界切换先使旧票据失效，随后让旧事件更新可验证的世界事实。对同帧“工程师消失且目标转为己有”先算效果再判执行者失败。对同帧“建造场易主且经济申请出售”先转移保护再审提案。
2. **更新条件与目标。** L0 惰性刷新，被引用的条件过期即失效。L2 先处理持续条件、超时和撤离。目标完成、显著威胁或资源变化才唤醒 L1，平稳期按较慢节拍和滞回更新。未变目标不递增版本。新高层意图经过可行性检查才替换旧目标。
3. **分配。** L2 过滤硬约束，先处理撤销与必须保全的承诺，按截止余量、目标收益、切换成本、稳定 ID 排序。小规模直接贪心加有限次换位，有反例再引入匹配算法。实体、席位、资金、厂线和输入窗口按同一候选集试分配。一次本地提交全部必要资源，失败即释放暂占。跨帧只持真实承诺，避免一边占住 A 一边无限等 B。长期等待可提高软优先级，不突破硬约束。
4. **执行。** L3 对有任务且到期或受影响的单元更新。请求采用 `(task, actor, need_kind, target)` 去重和限频。只涉及自身且未超额的短步骤留在本地。新增全局工作只有 L2 能登记，可拒绝、合并、补给资源或让原任务终止。需求不得无限递归。
5. **复核与提交。** 按授权、代际、保护、全部受影响实体、预算、窗口和最晚可执行时刻复核。L2 裁决资源，网关只检查已有裁决和必要安全约束。发出前写暂定尝试，返回后记录结果，按每个成员分别结算。本地资源原子分配无法使多条宿主命令原子执行。部分成功应进入恢复，不能假设全员在场。
6. **控制负载。** 模拟时间相同不重复自主下令，不能跳过撤权和回执收集。跳过数帧时只重算当前状态，不补发过去的动作。优先对账、撤销、保护和执行，之后才做候选搜索。以 `budget_left` 与当前批次代价估算能否收尾，不足则保留游标、停止新承诺。Bot 不按真实墙钟截断决策。帧率改变只允许改变客户端可达时机，不能改变授权和成功定义。

**没有实体的命令是五层串联的直接反例。** 生产队列等阵营级命令没有单位列表。L2 用阵营授权和预算创建受限的 L4 步骤，仍走同一个网关，不额外制造一个“阵营 Actor”。如果指定了生产者、改变主厂或影响具体实体，必须补查相关对象。反过来，正在由原生机制维持的单实体行为可长时间只观察，无需 L4 每帧发指令。这两条路径都保留完整系统里的目标、登记与验收职责。

**Actor 寿命。** 依据可独立行动和承担任务决定是否建 Actor。生产建筑可有 Actor，但共享厂线属于 L2。不可控召唤物、货物、资源点只建事实。登载使相应通道暂停，登载证据优先于 `OnMap=false`。死亡终结实例。所有权失去立刻使令牌失效，再取得时创建新控制代次。部署、打包和换型按宿主身份规则重新绑定，旧状态只通过显式交接传递。撤权后的清理本身也需要权限。不能为了“停止”再对已归玩家的对象发 Stop。

## 5　复杂行动的可靠性　｜　以回收建造场为例

### 5.1　旧代码已经解决什么，断点在哪里

**源码实读**　`A/tasks.rs` 已有专项 Job、阶段和终止原因，591–657 能以桥梁修复、进驻和部署证据结算。工程师在目标已属己且不能继续作用时可记作 `TargetChanged`。`A/tracked.rs` 的提案前快照、暂停恢复、运输与目标份额，以及 `A/orders.rs` 4921–5054、5144 起的运输跟踪和 ETA，都是应保留的局部能力。`asset_ops.rs` 260–268、361–502 已区分安全、集结、占领等地点状态。`joint_ops.rs` 不是空壳，已有编组、破墙、重新选位、掩护、撤退和归属追踪。

**断点一　能找到工程师，未必能按时交付。** `joint_ops.rs` 369–460 的 `create_for` 接受已有渡运候选、可达工程师或具备一定生产条件的情况。524–533 的 Operation 保存前后排、地点、破墙、进度和提案，没有同一份已锁定的工程师、运力与交付截止契约。`composition.rs` 1833–1860 提升相关需求的优先级也不保证到达。647–777 有清障和进度控制，仍可能在等待者到达前消耗掩护。**推断**　清障成功后人员迟到可能由生产、分配、装运、窗口或最后路段任一环节引起。逐段记录承诺时间、实到时间、失约原因和掩护剩余时间，能区分这些假设。

**交接顺序能进一步定位迟到。** O `A/joint_ops.rs` 235–245 的 `screened_prize()` 只在 Screen 返回目标。`A/orders.rs` 602–615 中既有中转目标和原工程师任务排在它之前，667–675 的绕行和 5256–5265 的渡运只据此排序。`A/mod.rs` 的编成 1690–1696、占领 1747 和打包 1751 都早于联合行动 1831 本次推进。若某次 `run` 才转入 Screen，本轮较早的消费者看不到这个新信号。这不排除其他路径更早派人。修正重点是把“提前备妥人员”和“允许最后进入”拆成两件事，过早放开占领也会让人员先遇险。

**现有超时有保护，也有边界。** `A/joint_ops.rs` 28–42、78–81、176–195、737–772 给 Screen 设置 1,050 帧无进展阈值和 2,700 帧阶段硬上限。活跃购买、占领或任务会影响短阈值，转阶段会重写 `changed`。反复 Clear ↔ Screen 时单阶段上限无法直接证明根行动有界。应加一条交替威胁注入，验证总期限不会被切换刷新。已有 `joint_ops.reserves` 在 `advance.rs` 1900、`safety.rs` 1283、`escort.rs` 189 等地参与筛选，说明成员保留在运行。迁移要把散落的冲突规则集中起来。

**断点二　占领成功只完成了较短的目标。** `joint_ops.rs` 536–624 在己有时调用 `adopt_capture_screen` 后 `finish(..., true, ...)`。`orders.rs` 144–173 另从观测维护资产。`asset_recovery.rs` 218–283 另选远端建造场，要求己方场数大于一、距离大于 14、可打包、有锚点且路线通过等。占领与撤回之间可以出现“所有子系统都按自己的定义成功，最终任务仍没完成”。若原目标只是占领，旧终点本来就合理。

**断点三　最终提案仍可能没有执行。** `asset_recovery.rs` 277–282 在 `out.command` 之前写 tracked、yard_commit 和单个 pending。77–87 的 `reconcile_pack_proposal` 检查命令仍在最终 Outbox，不能证明之后获准。严格分支 151–212 要原对象消失、原地可见、600 帧内、正确类型、距离不超过 2、非旧单位且唯一、可控、非手动和非工厂交接，歧义会终止，重试延迟 450 帧。89–148 有归航与重选锚点，`expand.rs` 107、148、306–372 和 `escort.rs` 144、257 继续处理。保留失效与歧义保护，用宿主关联取代猜测的优先级最高。

### 5.2　“被卖掉”不能只找一个出售函数

| 竞争解释 | O 的证据 | 复盘分辨法 |
|---|---|---|
| 己方主动卖场 | `A/orders.rs::sell_hard_to_hold` 3680–3793 把建造场列入战略资产并在实际出售条件排除。`A/dodge.rs` 155–185 经 `C/observation.rs` 1121–1141 也排除。`A/mod.rs` 1892–1903 审查出售意图 | 先找针对该 ID 的 `SellBuilding`、来源、当时类型与实际接纳。当前两条路径证据降低这个解释的概率，仍要核对历史版本、MOD 标识与其他来源 |
| 原生占领后自动处置 | `src/sim/world/sim_house_ownership.rs` 1854 起，`src/sim/production/production_sell.rs` 402–430、489，`house_state.rs` 1851–1873 | 查新主人、会话和规则策略。玩家经济或战斗规则有豁免，不能把普通电脑阵营逻辑套给人类。参照 `production/captured_building_sale_tests.rs` 283–319 |
| 正常打包进入出售流程 | `world/world_spawn.rs` 4782–4876，`production/production_sell.rs` 835–877、1305–1348 | 找 `UndeployBuilding`、SellOrder、后阶段资格、旧 ID 到新 ID 的事件和可控单位。出售动画和建筑消失都不足以判断 |
| 转换被拒、变为移除或落地失败 | `world/world_spawn.rs` 4445、4623–4652、4762–4765，`world/failed_yard_repack_tests.rs` 204、363 起，`world/failed_undeploy_defeat_tests.rs` 1–6 | 区分收单拒绝、后段资格变化与生成失败。按规则可能退款、留下 limbo 或删除。金钱增加也不能独证主动出售 |
| 敌方先卖、目标被毁、失去视野或新所有者变化 | `A/orders.rs` 1065–1199 已防部分直接及范围误伤，`C/observation.rs` 2144–2162 有视野过滤 | 先确定最后可信归属和事件次序。视野丢失记未知，不能填成敌方出售。只有可见证据足够时才分类 |

建议旧版复现场景只加测试侧记录，按 `frame → target + owner → issuer → original command → admission → native transition → new object → position` 串起来。回放可验证原生结果，不能凭回放还原已被裁掉的策略提案。无法观察的原因保留为未知。

### 5.3　计划方案比较与最小可靠单元

| 方案 | 机制适配与 MOD | 编写和实时成本 | 可靠性与变化恢复 | 测试、可插拔性和跨游戏范围 |
|---|---|---|---|---|
| 通用 Task 加规则调度 | 独立采集、巡逻、维修好。新能力容易入选 | 单插件便宜，交互规则随组合数增长 | 高分任务可把接应者调走，难表达跨阶段保护及同步 | 单测易，跨插件反例多。适合共享分配内核 |
| 手写复合任务 | 最能利用原生例外。每个变体可能再写一条链 | 开局快，运行成本可控，长期重复恢复逻辑 | 阶段明确，进入条件和撤销容易审计。组合爆炸时脆弱 | 可做剧情式回归，复用多限于同游戏 |
| 声明式 GOAP 或 HTN | GOAP 从前置与效果搜索。HTN 由领域方法约束分解。都依赖正确模型 | GOAP 分支与搜索预算敏感。HTN 可控但要写分解知识 | 能替换实现。持续事实、资源和不可逆动作仍需执行监控，黑箱机制会误导搜索 | 便于生成反例和检验方法，跨游戏仅复用算法与执行语义 |
| 领域模板 + 可复用任务与技能 + 集中协调，推荐 | 约束写一次，角色按能力绑定，替换运输或占领方法 | 比裸工作流多资源与证据契约。运行只展开当前阶段及有限备选 | 显式守护、交接、撤销与局部重选。失败能定位在方法、资源或证据 | 可对执行器做性质测试，领域模板用场景测。核心复用边界清楚 |
| 仅用反应式行为树和共享黑板 | 适合局部避险、短流程与有优先级的后备 | 每次遍历可限额，易调试 | 重新选择分支会丢失在途动作，仍需显式退出、资源与身份语义 | 用作 L3 的可选实现，暂不作为全局任务事实源 |

**推荐把复杂计划做成 L2 中一个有类型的领域 Task，先用阶段枚举和少量并发子任务。** 只有重复出现相同依赖、分支和恢复代码，才提取计划图或 HTN 方法。单次任务用 `Achieve(predicate)`，保持任务用 `Maintain(predicate, until, max_gap)`，后者要明确维持到哪个事件和允许的观测间隙。危险动作前证据必须新鲜。连续未观察到违例不等于连续成立，观测不足应报未确认。

插件最少声明目标效果及证据、角色所需能力、约束与占用、必须持续的条件、进展与退出方式。可指定不可替换的对象，例如“这一座场的后继”，执行者通常后绑定。插件只生成可比较的方法和下一步提案。删除一个方法后，同一任务能换方法，或明确报告无可行实现。首版采用静态注册与编译期选择，免去热加载、反射、全局字符串黑板和嵌套 WASM。

**任务状态与命令状态分别记录。**

- Task 允许 `Proposed → Reserved → Ready → Running → Satisfied`，可转 `Blocked / Recovering / Cancelled / Failed / Unconfirmed`。每个等待都有绝对期限和无进展期限，切换方法不重置总期限。只有当前代次的效果判定能置成功。
- Attempt 允许 `Proposed → Suppressed / Deferred / Rejected / Submitted`，之后可能 `ObservedExecuting / Refused / TimedOut / Superseded`。效果有时早于或完全没有回执。能证明目标已成立时可结束任务，归因另记“本次导致、他因满足或未知”。捕获成功与回收来源绑定使用不同强度的证据。
- `(session, task generation, entity incarnation, grant epoch, lease fence, local attempt)` 用于本地防旧写。释放用比较后删除，旧令牌不能释放后来者。宿主没有回显这些字段，故同一实体、命令、目标或等价格的未决请求不能并发。旧单可能迟到时隔离冲突指纹，先对账，再依据已知延迟界重试。无上界的非幂等动作如切换、花费、打包不能靠超时盲重试。日志过期后证据仍不足就终止为未确认。
- 撤销只阻止未来提交。已出队命令、飞行中的效果、已经支付的费用无法事务回滚。退出时检查在途影响，必要时保留只读保护或资源负债直至结算。仍有授权才可撤销原生任务。旧执行回执可以更新世界状态，永远不能复活旧任务。

### 5.4　MCV 全流程推演

**候选验收场景，未执行。** 设玩家允许本次涉及的生产和战斗委托，宿主已在前置实验中证明可以打包、关联前驱并控制后继，拥有安全锚点 H。目标 Y 是可见的敌方建造场。L1 选择 `Recover(Y,H)`，成功要求确认从 Y 转换的 M 在截止前存活、可控、处于己方指定安全区域并通过一次后续稳定检查。若要求重新部署，另加 `DeployAt(M,H)` 和第二条关联证据。不能把“已有一辆同型车到家”算作成功。

**先排除不值得启动的计划。** L0 提供候选地点、占领结果分支、打包机制和开关、预期落点、返回走廊、支援时窗与证据质量。L1 比较回收、就地持有、其他发展选项的价值，扣除产能挤占、损失和失守风险。L2 检查合法观察、可分配角色、占领次数、打包与后继授权、撤离窗口。仅编队内模式下新 M 可能没有继承玩家编队。若无法合法指挥后继，事前降低承诺或放弃，不替玩家编组。若打包为未知且 L1 不接受仅占领，先在独立测试局验证，正式局不拿 Y 试错。

| 阶段 | 责任方和可并发工作 | 放行证据与保持条件 |
|---|---|---|
| Survey | L2 建根任务 R，L0 评估方法。登记目标资产键，跟踪 Y 当前所有权 | 未进入不可逆阶段。禁止己方候选对 Y 产生相冲突的直接或可预见范围效果 |
| Reserve | L2 绑定工程师 E1、运输 T 和座位、清障 B、掩护 S1/S2、回程保护与 H，必要时先订生产额和厂线 | 资金可用不等于生产完成。生产阶段只做低风险预备。确认实体交付、有效授权、可行退路后才能承诺暴露 |
| Stage | T 与 E1 集结并核实登载，B 和 S 分别到位，L3 可自行避开局部阻塞 | 读到运输关系或合法替代证据、可卸载和安全接近点。检查成员当下状态，不能用组平均值通过屏障 |
| Open / Cover | B 只处理阻挡，S 维持指定区域的风险上界。L2 同步工程师最后路段 | 通道当前可通过，支援仍能覆盖至撤离承诺点，目标保持可占领。墙被破坏只是一次事件，每次跨越前重查 |
| Capture | E1 获得独占占领尝试，必要时按实际机制另分配后续人员 | 观测 `Owner(Y)=self` 才完成占领。仅受损则重算，失去视野就暂停。E1 消耗与归属变更可同帧出现 |
| Secure / Pack | L2 在同次对账中将目标保护续为己方保留资产，释放已完成角色，保持护送。L4 核实当前资格后只发送打包 | 保持 Y、预计后继、转换地点和撤离通道的保护。拒绝卖场、生产冲突和误伤提案。不能禁止原生打包内部合法出售阶段 |
| Bind | L4 收前驱和后继事件，L0 核类型、归属、可控、存在与新旧集合，L2 将保护转移至 M | 强关联成功后终止 Y 的 Actor，创建 M 的新代次并复核范围。没有证据时禁止猜配，超时返回未确认 |
| Return / Verify | M 选择许可范围内路线，S 保持掩护到交接点，L2 在 H 丢失时按已准许的备用锚点重算 | 核实位置、存活、所有权及稳定条件。归航后再释放保留和护送，报告结果及未决成本。重部署需要独立后置条件 |

**屏障用时间区间表达。** 对每个候选方法，用最近观测和同类历史推算完成时间上界。令 `start = max(人员就位上界, 掩护就位上界, 清障就位上界, 各必要命令窗口)`。并行分支取最大值，串行分支累加。将开路、最后接近、占领、转换、交接至安全点、撤退余量及回执等待分别纳入。每个阶段重算 `slack = min(目标期限, 当前保护可维持到的时刻) − 预计需保护到的时刻`。归航剩余段另验总期限。负值、关键条件未知或没有可行撤出窗口时，禁止进一步暴露。估计上界是风险约束，须用超界率校准。

**时间预算示例。** 从同一模拟时间原点计，工程师最晚 180 到、掩护 120 到、清障 140 到、最晚可用输入窗口 165，从开路到安全交接点需 90 帧，退出余量 30，掩护可维持到 280。最早可信开始为 180，所需时刻 300，余量为 −20。即使清障者能先行动，也应先缩短运输或延后暴露。改由本地已有工程师在 145 到且使最后窗口提前至 150，所需时刻为 270，才有 10 帧余量。这些数字是逻辑夹具，未测得游戏常数。禁止把统计百分位改写成必达保证。

**先验证一段可单独复现的冲突。** 构造同一快照内 Y 刚易主、R 尚在 Capture、工厂要花费、经济要卖 Y、原掩护者想返回待命的情况。对账先将 Y 的保护从“避免己方破坏”转为“禁止处置，允许指定转换”。L2 仅释放已完成的 E1，继续承诺必要掩护。若预算可以承受，工厂仍可生产无关项目。网关拒绝卖 Y，对合法打包保留唯一位置。本地不能撤回已经进入宿主的冲突命令，预检发现该风险就先等对账，不允许假称提交原子性。这段测试不需要 AI 对手，能把仲裁错误与游戏难度分开。

### 5.5　成功与故障注入矩阵

以下均为**候选验收测试**。每条都要求在根期限后不再有无限等待、有效孤儿租约或重复非幂等写入。未完成的原生效果要保留结算记录。所有“终止”均指当前目标，不能把自动改成的另一目标算为原成功。

| 编号和注入次序 | 状态变化及责任 | 必须满足的断言 |
|---|---|---|
| S0 正常。绑定成功 → 到位 → 开路 → 己有 Y → 打包 → 获得 Y→M 证据 → M 抵达 H | L2 从 Reserve 到 Verify，L4 每步归档，L3 只管各自角色 | 根成功恰一次，先有就位证据后进入暴露段，打包有效提交一次，保护无间隙，归航前无根成功 |
| F1 开路前 ETA 恶化或清障刚完成工程师仍迟到 | Stage 暂停，或 Open 退回安全会合点。L2 重算时窗 | 余量为负时无新暴露，下达合法撤回或进入安全等待，不能无限守缺口 |
| F2 登陆后工程师死亡 | Capture → Recovering。L2 先查同帧所有权，再找同效果替补 | 已己有就不再派人，仍敌有且替补赶不上则撤离，释放旧席位 |
| F3 运输被征用、不能装载或乘客不属于授权范围 | Reserve / Stage → 改用步行、飞行或取消。L3 报 Need | 不把空位当登载成功，不移动或卸下保留乘客，不留下无主生产承诺 |
| F4 掩护撤退、局部风险持续越界 | Cover 失效。L2 禁止新进入，必要时中止或独立保全已获资产 | 维持条件一旦失效，下一个可控时机执行退出策略。不能因已投入很多而续期 |
| F5 通道重封、桥失效或原线路变更 | 相关空间版本失效，Open 重算一次可行方法，否则退出 | 旧的“已清障”不能绕过当前可达性。其他无关已完成工作不重复 |
| F6 已占有，当帧经济提出出售，另一单元提议会误伤目标的行动 | L2 先续保护，网关拒冲突。复核已在途风险 | 针对 Y 的冲突提交为零。合法 `UndeployBuilding` 继续可用。已发生的不可取消效果如实记损失 |
| F7 敌方主动出售或拆除，或只丢失视野 | 可信消失则根 Failed，L1 可另选目标。仅丢视野进入有期限的 Unknown | 不再给消失对象下令，不从雾中推断出售，不把邻近建筑继承为原目标 |
| F8 打包本地拒绝、执行时拒绝、或收到成功命令后落地失败 | Pack 按原因等待、降级到已准许的持有或失败。Bind 超时未确认 | 暂时限流等窗口，永久不允许不重发。即使旧 ID 消失、收到退款也不判转换成功 |
| F9 同帧产生两辆同型 MCV，或原转换失败只出现一辆无关车，Birth.other 为 0 | Bind → Unconfirmed，L2 屏蔽自动绑定 | 强证据缺失时对两种夹具都不接管新车，旧 pending 不永久阻挡其他行动 |
| F10 任务取消后相同对象、相同目标重新分配，旧回执和旧释放延迟抵达 | 网关隔离指纹，L2 比对代次与 fence | 旧任务不能复活、释放新持有者或确认新尝试。当前事实仍可用于重新评估 |
| F11 转换中撤权、读档、控制权切换，或 M 不在委托编队 | 会话或授权代次失效，L2 取消，适配器重建视图 | 不以强制归队、编组、Stop 或新命令争回控制。已提交的效果单独记录 |
| F12 工程师只使目标受损，或需多名工程师 | Capture 仍未满足。L0 重新判结果，L2 重估人数、风险和预算 | 归属未变时零打包。不能因损伤被认作“能作用”而误判接管 |
| F13 回程锚点 H 被摧毁或回调跳过多个模拟帧 | Return 重算已授权备用锚点、就地等待或期限内终止 | 新锚点须符合原目标定义，不补发漏帧动作，不把任意安全位置算作原 H |

**三种 MOD 改写。** 飞行工程师若能合法降落并作用于目标，只替换接近方法，可跳过前往目标的运输和部分清障，MCV 回程仍要单独验地面通路。远程占领需确认新的可达条件、通道占用和成功观测，沿用归属判断、保护、转换和归航。禁止打包时从候选图移除转换，若目标只接受回收就事前拒绝。允许“仅持有”才创建新目标，并标明原回收未完成。

## 6　规则解释与 MOD 泛化

### 6.1　旧系统既有机制推理，也有手工政策

| O 源码证据 | 真实语义 | 迁移时应改变什么 |
|---|---|---|
| `src/rules/object_type/reader.rs` 1642–1648、1698–1705，`object_type.rs` 352–366，`object_type/queries.rs` 1794 | `ConstructionYard`、`Capturable` 等由键读入。步兵 Engineer 还经专门 pass 合并，并影响 infiltration | 直接解析某一节会错过类型族、默认值与阶段修正。不要看到原始布尔值就认定最终可执行 |
| `src/rules/native_processing/pass_techno.rs` 1120–1133 | `DeploysInto` 从建筑族、`UndeploysInto` 从车辆族解析引用，初读时字段可为空 | 保留引用是否成功、目标类型和方向。不可把两个字符串当成必然互逆 |
| `src/rules/capabilities.rs` 16、86 起 | Tag 从机制键派生，是能力索引，词表有限 | 可作为候选检索加速，禁止把单位名到标签映射当最终能力。条件和效果必须另算 |
| `src/rules/unit_role.rs` 100–118、165–180、212–336、420–539、558–569 | `is_army` 有资格筛选，`RoleTable::build` 动态归一，`RoleWeights::answer` 做需求匹配。按 Damage、Burst、ROF 的 60 比例、护甲簇平均、AA/AG 等算权重 | 连续画像适合粗筛。60 标度不直接等于真实秒输出。多个槽各维取最大、弧线系数 1.5、侦察与支援权重都有人工假设 |
| `src/rules/combat_capability.rs` 140–198、377–407 | `WeaponMatch` 区分 Direct、Incompatible、Unmodeled，检查实际交互、免疫、范围和机制分支，按 90 帧标度估算 | 这是更好的起点。保持未建模状态，不能与前一表的标度直接相加 |
| `A/composition.rs` 1169–1208、3515–3540、3730–3763 | `fresh_aa` 与 `live_aa` 区分新造和实际乘员状态。护甲样本取最大且非 Direct 可落为零。`assault_mass_score` 有类别排除、20/12/4 截断及距离、耐久权重 | 类别、阈值、加权是可消融的政策。测试段 4456 起出现的具体名字不能自动算作生产硬编码。未知应保留到最终降级决策 |
| `src/rules/ai_knowledge.rs` 28–45、96–126、143–166，`A/intelligence.rs` 50–94 | 已有编译画像、未知机制计数、规则身份校验和外部提示。mod_id 有格式检查，不能单凭它证明适配 | 借鉴验证与证据来源。影子路径不代表默认决策全面采用。WASM 不依赖磁盘提示 |

### 6.2　L0 的最小解释器和信息寿命

**规则提供事实，解释器定义机制语义，政策决定愿意付出什么。** 输入为这个宿主允许读到的有效文本、类型属性和当前事件。若公开材料不能重建引擎编译后的关键条件，就记录缺口。不要维护第二个渐渐分叉的完整规则引擎。

```rust
struct Mechanism {
    method: MethodId, effect: EffectKind, target: TargetConstraint,
    requires: Conditions, consumes: Costs, locks: Channels,
    transition: Option<ModeChange>, evidence: EvidenceSource,
}
enum Availability { Ready, Blocked(Reason), Unknown(MissingFact) }
struct Assessment {
    method: MethodId, subject: EntityKey, against: ContextKey,
    available: Availability, duration: Interval, value: Interval,
    dependencies: Vec<FactVersion>, verify_by: Predicate,
}
```

| 计算对象 | 依赖和缓存键 | 何时重算 |
|---|---|---|
| 静态机制 | 引擎与 SDK 版本、规则身份、扩展模式、场景覆盖、解释器版本、类型及引用闭包 | 换局、规则覆盖、解释器升级或新增已知字段。无可信规则摘要则仅在本局使用，不跨局复用 |
| 当下能否施行 | 实体代次、模式、所有权、乘客、状态、目标、冷却、授权、宿主支持 | 事件或关键属性变动、时效到期、执行前。机制可行与当前获授权分别记录 |
| 局部空间和信息 | 视点、可见区块、地形与占用版本、移动模式、最后见到时刻 | 地形、阻挡、视野、桥梁或位置改变，过期只保留记忆及不确定度 |
| 任务价值 | 上述事实版本、目标、期限、预算、机会成本、队友实际承诺 | 对手变化、支援撤销、资源重分配、任务阶段推进。依赖不能确定时缩短寿命 |

L0 只管理有向依赖、缓存、成本和失效。先按请求解析类型及引用，再求作用条件和模式，再结合实体与空间，最后生成候选和区间。解释器只声明输入输出，不能互相发任务。初始化检查依赖环。模式转移环放入有限状态搜索，不能靠递归解释器调用处理。常见查询批量计算，稀有机制按需展开。对“不存在、禁止、暂不可用、无权读取、未建模、观测过期”分型。用于不可逆动作的未知按不放行处理，低风险候选可保留并请求合法观察。

### 6.3　真实机制端到端示例

**工程师是最能揭示接口陷阱的例子。** 从上述步兵 pass 与 `Capturable` 得到“可尝试作用”的方法。O `C/observation.rs` 2859–2863 的 `engineer_takes_in_one` 要原生 `Capture`，2884–2915 的 `can_take_building` 同时接纳 `Capture`、`Damage` 和部分 `Repair`。`src/sim/world/multi_engineer_tests.rs` 92–154 提供原生反例。L0 应区分 `CanInteract`、`MayChangeOwner` 和 `WillCaptureInOneUnderKnownRules`。S 能表达占领命令，缺少同等强度预判时把次数记作区间或未知。L2 据此决定是否预留后续人员，L3 选择合法接近点，L4 发一次，L2 读取归属验证。即使工程师已消耗，目标护甲或占领阈值有变化也只会触发重评，不会凭动作名称打包。

**对战价值应按情境求。** 假设某单位近距离对甲目标有效，远距离只能作用于另一类目标。独立取最大输出和最大范围会虚构一项不存在的能力。按 `(实际模式, 可用槽, 对手状态, 位置, 时间窗)` 对同一个方法求值，保留进入合法位置所需时间、可作用时长、损失、任务收益、共享通道和机会成本。区域控制与运送工程师需要不同的效用函数。可以把 `预期目标收益 − 预期损失 − 被占用资源的替代收益` 作为显式政策。L2 只能汇总同一时间内确实可同时提供的贡献。

**校准办法。** 在旧原生夹具固定双方类型、护甲、地面或空中、距离边缘、临时不可用、乘员、形态与地形，一次改变一个因素。记录原生合法结果、首个效果帧、固定模拟窗口内有效结果、最终代价，与 L0 判定对比。先查硬条件的假阳性，再看估算误差、区间覆盖率和候选排序反转。用新类型名、替换引用、失效引用、同机制不同系数和从未参与调参的 MOD 留出集测试。记录未知率，避免靠全部返回未知获得表面安全。

### 6.4　飞行兼钻地的载具为何会击穿标签模型

**假设 MOD。** 一辆载具可经地表切换到飞行或地下。只能在地表登载，钻地时禁止携带当前乘客，起降需可用区域，切换消耗时间和同一移动通道。下面是该假设的机制模型，未声称 VERA20K 本身支持这些键。

```mermaid
stateDiagram-v2
  Ground --> Airborne : Take off
  Airborne --> Ground : Land
  Ground --> Burrowed : Burrow empty
  Burrowed --> Ground : Surface
  Ground --> Loaded : Board
  Loaded --> Ground : Unload
  Loaded --> AirWithCargo : Take off
  AirWithCargo --> Loaded : Land
```

L0 提供带守卫、代价、互斥通道和可观察后继的转移。L2 在状态 `(位置, 模式, 载荷, 可用时刻)` 上有界搜索。若起点和落点合法，选地面登载、载客飞行、落地卸载。若必须穿过禁飞区且唯一后段需要钻地，乘客不满足后段前置，就拒绝一车直达，另找交接点和真实第二执行者。L3 可以改落点，但超出时间或交接区域须上报。L4 每次确认当前模式再做下一步。任何时候都不能让另一辆坦克因为与它同组而飞行。

| 变化 | 自动复用程度 | 所需工作 |
|---|---|---|
| 改名、改数值、已知机制的新组合 | 原方法在已覆盖的前置与后置条件下自动重排 | 重建引用和缓存，验证互斥与资源 |
| 已有效果的新触发方式，如远程占领 | 可复用改变归属和回收模板 | 新解释器或方法、对应的 SDK 表达和 Skill，确认成功证据 |
| 新效果、新资源或跨实体协议 | 旧任务未必理解，现有比较可能无意义 | 新增领域条件、资源冲突和任务验收。先证明宿主可观察、可行动 |
| 脚本黑箱、未公开触发或反馈 | 不能可靠自动推导 | 显式不支持，或由 MOD 发布可验证的机制说明。不得从名字或 LLM 猜测权限 |

最小公共语义只需主体、条件、作用、消耗与占用、时间、证据和未知。护甲分类、部署、乘客、配方、救援等全部留给游戏领域。用数据自动适配新组合的边界，就是可观测、已解释、可执行、可验收四者的交集。

## 7　跨游戏反证

以下是约束推演，未接入第二款游戏。CS 仅考虑离线 Bot 或明确授权的测试环境，L4D2 只考虑可合法委托的本地或合作控制。具体可用读写面仍需各适配器单独立项核实。

| 游戏 | Actor 与通道 | 世界、时间、反馈 | 目标与权限 | 击穿的假设 |
|---|---|---|---|---|
| RA2 / YR | 数百单元和部分建筑，独立命令与共享厂线、阵营额度并存 | 离散空间，模拟帧与渲染不同步，原生命令排队，身份转换 | 发展、保全、占领。玩家领域和编队限制，雾与伪装 | 所有者相同不代表可用，提交也不保证执行或效果 |
| Minecraft | 一个玩家有移动、朝向、选中槽、交互、UI 等通道。库存是资源，方块只记录状态 | 方块世界随操作改变，配方和库存约束，服务器可能拒绝或纠正 | 开放式建造和采集。只能使用宿主允许的输入与已知区域 | 单 Actor 内也有跨任务互斥。整角色一把锁会不必要地阻断并行 |
| CS | 通常仅一个获授权角色。视角是连续独占通道，移动、交互存在相容与互斥关系 | 连续位置、有限感知、高频更新，回合结束重置实体，确认可能延迟 | 回合任务或辅助导航，严格受本地授权与感知边界约束 | 一次 Move 后等待回执不能稳定控制连续输入。只观察不等于可代为输入 |
| L4D2 | 少数角色，队友可能是人类、宿主 Bot 或己方可控实体，倒地者仍是同一对象 | 救援持续占用，移动、受扰、队友先完成均改变结果 | 团队生存和救援，合作意愿不能换成控制权 | 中央协调者没有完整队伍支配权。外部队友只能作有时效的条件 |

### 案例一　Minecraft 单角色建桥与保留视角

1. 玩家把补齐小段通路交给系统，保留视角控制与最后一组指定材料。L0 从可见方块、可触面、库存和当前姿态得出若干候选放置点。L1 明确“材料不足时停止，禁止越过未经证实的支撑面”。
2. L2 将安全站位、取材和放置分开。移动与盘点有机会并行，放置和另一任务所需的选槽、交互可能冲突。玩家保留视角时，仅当现有朝向已满足条件才继续。若 SDK 没有合法动作通道则退成提示或不支持，任务不得假装成功。
3. L3 在可用范围内选择下一个点。L4 只做一次授权交互。服务端撤销放置、方块被同伴替换、材料变化，都要重新对账。[Bedrock 的 ItemUseBeforeEvent 文档](https://learn.microsoft.com/en-us/minecraft/creator/scriptapi/minecraft/server/itemusebeforeevent) 明确该事件可以取消使用，可用来反驳“收到使用事件即有效果”。它本身没有证明可模拟完整玩家控制。
4. 观察目标块和支撑成立后才前移。若队友完成目标而库存未变，任务可标外部满足，不能扣减自己的预算。若玩家开启背包，冲突通道暂停，超时释放。测试保留材料零消耗、未授权转视角零次、未确认支撑前零前移。

### 案例二　L4D2 多主体救援

可控角色 A 接近并持续救援，B 负责维持通行和周边安全条件，玩家 C 保留角色控制，D 为需要帮助的队友。角色异构来自位置、可用资源、权限和当前状态，无须设定职业。L0 估算接近时间、救援持续时间、可见风险和退出窗。L1 设“可行时救援，禁止让全队失去撤离能力”。L2 只锁 A 的移动和交互、B 的获准通道。C 的帮助只作外部事实，不列为硬保证。

A 到位且维持条件有效后开始。B 退出或 A 受扰则检查进度是否重置，按剩余时间重新分配，禁止两个控制器反复争同一通道。若 C 已经完成救援，观察到 D 恢复即停止后续交互并归还资源。若 D 状态已经不可恢复则终止，不能等到全局回合结束。没有可控 B 时只允许评估单人方法。游戏合作背景见 [Valve 的 L4D2 产品页](https://store.steampowered.com/app/550/Left_4_Dead_2/)。上面的控制协议为设计假设。

**CS 的额外反证。** 对“玩家保留观察方向，只辅助移动至授权区域”做离线测试。若移动坐标系依赖当前视角，L4 必须每次输入前重新投影，无法同时满足目标和玩家保留时就停止。回合重置立刻割断旧按键与回执。若宿主仅提供高层导航则交还原生。不要为了统一接口把持续输入伪装成一帧一次的订单。

**可移植的最小边界。** 值得先复用的是实体代次、授权子集、效果与维持判定、独占或有容量资源、截止与进展、尝试和观测的分离、确定性仲裁与故障注入。通道兼容表、具体谓词、感知投影、时钟采样、成本估计、导航、输入和任务模板由游戏提供。建议第二验证选 Minecraft，先做离线模拟器的“站位、放置、抢占、撤销”四步，再在合法测试世界验证一个真实交互。若必须改写 Task 核心才能表达保留视角或服务器撤回，就先改契约。若仅需要新增领域谓词和通道，才有复用证据。

## 8　无障碍、授权与高层决策

### 8.1　保留三类玩家开关，显式映射原生语义

| 玩家看到的权限 | O 的命令分类 | E 中容易混淆的部分 | 网关处理 |
|---|---|---|---|
| 生产 | 生产、取消、放置、维修、卖场、集结、主厂、MCV 部署和建筑打包等 | R 的 Production 还涉及部分原生经济行为 | 分别核验预算、厂线与受影响实体，不能用生产权限调动任意护卫 |
| 战斗 | 其余部队操作，包括工程师占领与运输 | E Bot 将部分操作放在 Abilities，原生 Forces 又控制若干自主 AI 分支 | 逐命令映射，保持玩家原有心智模型。请求占领并打包必须具备两阶段所需的权利 |
| 能力 | O 的 Launch / BeginPaid / CompletePaid / CancelPaid 超级能力 | E Bot 是 SuperWeapons，Abilities 指许多单位能力 | 不按同名直连，验证收费与取消通道。未映射命令默认不提交 |
| 编队内或外 | `grouped_only=true` 只处理玩家 0–9 组内，false 只处理组外 | E 的 ControlGroup 属客户端本地数据。Bot 自有席位没有相同玩家界面语义 | 对每个受控或受影响实体复核。阵营级无实体命令按领域与资源规则，不捏造编队 |

**重要限制。** E 的 `ControlDomains` 主要管理谁接手原生 AI 工作，不能作为玩家侧逐条授权的替代品。Bot 部分归还时还要实测原生 AI 与剩余命令是否争抢，首版 Bot 使用完整席位并关闭未验证行为。全自动指所有允许领域由本地策略处理。若沿用“编队外”且玩家确实有编队，就仍有保留对象。无需增加任意层级接管。

**开关语义的回归锚点。** O `C/board.rs` 59–111 中的 ALL 含三个开启的领域和 `grouped_only=false`。总开关恢复三域时保留范围。`C/player_authority.rs` 38–50 对混合选区采取整体保留，只有全部已保留时才释放。映射到新 UI 时保留这两个可预测的动作。玩家不必反复重新选择和修正范围。

**两次检查，只有一份权限事实。** 分配前构造可用集，立即提交前按最新版本检查宿主允许、所有权、领域、编队、明确保留、间接受影响对象、资产保护和资源额度。只要有一个关键读数未知就不能扩大权限。混合批次按完整条件重组或取消，绝不依赖宿主吞掉越权成员。O `C/board.rs` 1253–1261 特别检查卸下乘员与手动保留冲突，迁移还需核编队、未知乘员与控制载具带来的间接移动。不能确定乘客集合时，保守停用该项自动处理。

S AC 918–924 的 `ControlGroup.unwrap_or(-1)` 会把读取错误归入无组。1024–1031 的维修候选与 1043、1094 附近的实体筛选并不同形，1102 提交维修。应补“未知编队、手动保留建筑、编队内外、读档和切换当帧”测试，不能仅用示例 UI 存在来证明与 O 等价。AC 32–55 的人工保留时长与动作配额也属于示例政策，不要当宿主硬约束。

**资金与共享资源。** 计划可用额按 `max(0, 观测余额 − 玩家明确保留 − 尚未计入余额的已承诺开支 − 可预见持续负担)` 计算，实扣后冲销承诺，避免双扣。资源冻结属于内部账本，不会冻结原生玩家。外部花费、被动维修或别的模块可能在提交后同帧发生，当前接口不能保证绝对余额下限。若产品要求硬保证，就对不支持原子校验的资源禁用自动支出，或申请通用宿主条件扣款。当前三个开关也不能表达任意资金预留。新增额度控件是可选项，不能默认已经存在。

全自动内核只见有效资源和个别失效事件，不在每个 Task 中判断玩家干预。部分托管由外部控制器维护保留。用户停用后须立即停止**新提交**，面板明确在途动作可能继续。仅凭尽力匹配的来源无法保证零帧内识别所有手动意图。对于高风险操作，优先显式保留、只读或关停。

### 8.2　可选 LLM 只能影响目标取舍

| 输入来源 | 到 L1 的形式 | 失效或缺失时 |
|---|---|---|
| 完整本地策略 | 基于同一版候选的确定性选择、预算和退路 | 必须能独立完成可支持的功能。无模型、无网络、无训练依赖 |
| 玩家 | 当前领域与编队先进入授权。可选明确目标进入 L1 | 玩家未提供目标时继续本地政策。操作保留始终优先 |
| 异步 LLM | 受限候选选择、优先级建议和资源上限，不直接输出具体操作 | 迟到、格式错误、越权、编造候选或不可行时丢弃，本地循环不停 |

R 304、393 的普通 guest 没有常规网络、宿主文件系统或墙钟。Player 来源的消息能力也有限（R 766–776）。**在未改上游的首次发布中关闭实时外部 LLM**。保留结构化入口，可先离线用预制建议或人工选择测试。未来只在明确允许的外部宿主桥接下启用，传出内容限经同意的合法摘要，隐藏情报、凭证和个人信息不进入摘要。没有必要在本轮实现通用聊天或事后讲解。

示例输入给出 `session=s3, revision=17, grant=8, based_on=2400, expires=2520`，仅含可选目标 ID、约束、成本和成功区间、风险、关键未知、已锁资源及放弃代价。返回结构可小至如下形式，字段值仅为测试样本。

```json
{
  "session": "s3",
  "revision": 17,
  "grant": 8,
  "candidate": "hold_site_2",
  "max_cost": 800,
  "valid_until": 2480
}
```

入口按请求 ID 去重与排序，校验会话、授权、目标版本、请求截止、候选仍存在、当前事实与可用预算。模型不能延长原期限或扩大额度。只允许在安全交接点替换目标，不中断已进入不可撤销阶段的责任。没有回复就沿用可行旧目标或本地重选。确定性 Bot 禁用外部异步输入，除非未来宿主把经批准的选择变为各端同帧可重放输入。客户端 Replay 记录已进入原生命令流的行动，额外仅保留工程所需的版本、故障原因和证据摘要。

### 8.3　怎样证明它真的帮助了玩家

参照 [Xbox Accessibility Guideline 107](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/107)，先把高频重复、长按、组合操作与精确定位负担纳入测试。让目标用户自主选择保留的操作与输入设备，比较相同目标下手动、部分托管和完整本地托管，场景顺序交叉平衡。允许随时停止，不强制完成无法操作的对照。分别报告未完成和退出，不能只分析成功局。

| 指标 | 观测和解释 |
|---|---|
| 输入负担 | 每完成一项指定目标的主动输入数、峰值短窗操作数、最长持续输入、同时操作数、纠错次数。另报单位时间频率，防止拖长流程掩盖负担 |
| 目标达成 | 指定目标完成率、到首次可用结果的时间、超时与误操作比例。区分主动放弃、宿主拒绝和系统误判 |
| 玩家保留参与 | 玩家希望保留的决策中亲自完成的比例、被打断次数、代理冲突和自评掌控感。参与度按本人意愿衡量，越少操作未必越好 |
| 停止与恢复 | 从授权变化被适配器观察到至停止新提交的帧数、在途残余、恢复所需操作与错误重启次数 |
| 可达性 | 单输入设备完成委托、暂停和恢复的步骤，触摸误触、焦点可达、非颜色状态辨识、玩家自评疲劳和可预测性 |

硬门槛为已观测撤权后新越权提交为零、保留对象误控为零、不能证明的成功为零。收益大小、可接受等待与主观阈值应由目标人群的基线试验确定。按设备与用户报告配对差异和不确定度，不能只看胜率或平均 APM。

## 9　已有技术、可检验贡献和反证

**项目定位。** AutoPlay 是面向玩家委托的本地游戏行动系统。它将可观察的规则和实时状态解释为带条件的行动能力，在玩家给定的权限与资源范围内协调单个实体，以可复核的世界变化判断高层意图是否实现。

| 已有工作及原始资料 | 能直接借鉴 | 在本项目中的边界 |
|---|---|---|
| Orkin 的 [F.E.A.R. 规划实践](https://gdcvault.com/play/1013459/Three-States-and-a-Plan) 与 Nau 等的 [SHOP2](https://www.cs.umd.edu/~nau/papers/nau2003shop2.pdf) | 从目标效果选择行动，用领域方法缩小搜索 | 机制不透明、通信有损、操作有限频时，模型给不出真实执行成功。优先手写少量方法，后加局部搜索 |
| Colledanchise 与 Ögren 的 [Behavior Trees](https://arxiv.org/abs/1709.00084)，[Utility Theory 的 GDC 实践](https://www.gdcvault.com/play/1012747/Improving-AI-Decision-Modeling-Through)，[AAAI 黑板控制研究](https://cdn.aaai.org/AAAI/1986/AAAI86-010.pdf) | 反应式局部行为、软目标取舍、共享知识及增量控制 | 无法靠评分解决独占和授权。黑板应按事实分写者，禁止解释器自行派单 |
| Fox 与 Long 的 [PDDL2.1](https://arxiv.org/abs/1106.4561) | 持续时间、并发、数值资源，区分开始、期间、结束条件 | 可移植的是语义。实时部分可见环境还要做证据过期和失败检测，首版无须完整求解器 |
| Gerkey 与 Matarić 的 [多机器人任务分配分类](https://ai.stanford.edu/~gerkey/research/final_papers/mrta-taxonomy.pdf) | 区分单主体与多主体任务、即时与跨期分配 | 角色组合与时间窗会使简单评分失效，在此单席位环境无需分布式谈判。先用中心分配与有限修复 |
| Sutton、Precup、Singh 的 [Options](https://www.sciencedirect.com/science/article/pii/S0004370299000521) | 可启动条件、内部策略、终止条件，慢决策和快控制分离 | 终止和任务成功不同。借用时间抽象无需训练奖励模型，也不意味着采用强化学习 |
| Horvitz 的 [Mixed-Initiative](https://www.microsoft.com/en-us/research/publication/principles-mixed-initiative-user-interfaces/) 与 Javdani 等的 [Shared Autonomy](https://arxiv.org/abs/1503.07619) | 把协助时机、偏好与干预代价放进设计 | 本项目已有明确委托，不能凭猜到意图就扩大授权。模式选择和效果测量需真实用户参与 |
| Genesereth、Love 与 Pell 的 [General Game Playing](https://logic.stanford.edu/publications/genesereth/aaai.pdf) | 从给定规则推导行动与可达效果 | 这里收到的是部分配置与受限交互，许多语义存在引擎和脚本里。不能据此承诺理解任意 MOD |

**成熟部分**包括分层、Actor、Task、许可检查、按效果计划、事件和状态机。把 Operation 改名、重排 L0–L4 编号、增加可插拔接口、引入大模型都不构成独立贡献。**有辨识度的组合**是把动态能力的证据强度、玩家保留的操作范围、跨实体资源和最终效果放在同一个可验收的行动契约里，并能在两种信息和时序不同的宿主上明确报告能力损失。这是可验证的工程主张，尚无首创性或跨游戏普适性的证据。

### 最小实验与失败判据

| 主张 | 控制变量与对照 | 记录什么以及何时推翻 |
|---|---|---|
| H1 可靠性收益来自跨阶段承诺 | 固定地图、种子、观测和技能，比较独立任务、手写链、混合模板，再分别移除交接保护和就绪屏障 | 分母为全部具备前置条件的请求，另报拒绝率。看回收成功、失败提前量、无效暴露帧、误接管、悬挂资源和行动代价。若只靠拒绝更多任务获益，主张不成立 |
| H2 动态解释比静态角色更能适应新组合 | 保持 L1/L2 和执行链不变，比较原角色表、条件机制、额外加入实时投影。在未调参的改名、换型、互斥和脚本变体上测 | 报错误可行率、未知率、候选召回、原生效果误差、每个新机制需改多少处。若改名以外都要手写同等分支，就应收窄泛化范围 |
| H3 单实体自治带来恢复能力 | 固定总预算，对比集中逐步派单和带边界的局部恢复，注入小范围堵塞、时序扰动和权限变化 | 记录恢复时间、全局重规划数、冲突和越权。无量化收益则合并 L3/L4 的实现，继续保留责任界线 |
| H4 双宿主能遵守同一玩家信息语义 | 固定可见历史，改变隐藏单位、伪装真身、资源或事件密度。分别比较两宿主内部的配对世界，再比较规范化输入 | 任何因不可见事实改变的策略输出均需解释和修复。无法消除就不认证同等公平。禁止要求不同时间约束下逐帧相同 |
| H5 无障碍价值来自可选择性 | 按 §8.3 做受试者内对照，额外比较“只开总开关”与“保留领域和编队” | 同时报操作负担、保留参与、主观可控性和目标达成。胜率上升但玩家无法保留想做的事情，产品假设仍失败 |
| H6 LLM 只是可选增益 | 离线注入准时、迟到、无效和矛盾建议，与完全无模型对比 | 无效建议须零越权、零等待阻塞和零过期接纳。若有效建议没有提高用户目标匹配或特定任务效果，继续保持关闭 |

采用同一场景的配对差值，报告成功率与置信区间、等待和成本分位数，按地图族或玩家聚类。先用开发集估计方差与有意义的差值，再决定样本量与预注册门槛。预留独立变体和不同机制族，失败与不确定也要进入结果表。不要对同一场景重复换政策后把样本量乘倍。

## 10　渐进迁移、验收与发行

### 10.1　本轮实际检查与应冻结的资产

| 检查 | 结果 | 能证明的范围 |
|---|---|---|
| 源码快照 | O 的 HEAD 和 ZIP 摘要见 §1。解压后按行尾与文件模式正规化检查 tracked 内容，无差异 | 可复查旧基线。本轮未改动附件工程 |
| Python 工具测试 | Python 3.12.16，`PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tools/tests -p 'test_autoplay*.py'`，**341 项，98.091 秒，OK，退出码 0** | 覆盖工具与协议。负向 CLI 用例会打印报错用法。`tools/tests/test_autoplay_p3_asset.py` 1–65 即合成回执测试，不能证明真实引擎执行 |
| Rust 测试静态定位 | 读取 `tools/autoplay_test_plan.json`，对 `src/**/*.rs` 的具名函数做词法比对，173 个预期名、10 个客户端名、6 个架构名分别都恰有一处匹配 | 名字存在。不能证明 cfg 启用、已编译、已运行或通过 |
| 基准清单审计 | 8 份 JSON。`campaigns.json` 14 条，`v41.json` 1,102 条，六份 `p3-*.json` 各 15 条 | 六份按地图、双方阵营和 seed 去重仅 15 组，全部在 V41 dev 中。P3 的 holdout 标签不能自动当成 V41 外推留出 |
| 未执行 | 当前环境找不到 `cargo`、`rustc`、`rustup`、`wasm-tools`。附件中未取得配套零售游戏数据与历史 `replay_tick*.json` 复现包 | 未编译 O/E/S，未加载 WASM，未跑真实回放、GUI、遭遇战、MCV 注入或用户实验。无帧耗时、胜率等效或线上兼容结论 |

**历史数字的正确用法。** `v41.json` 标注旧基线 `ff55d1105`，资金 10,000、一个 hard 对手、上限 200,000 tick、per_frame 512、墙钟 3,600 秒。全表记录为 293 won、709 lost、97 wallclock、3 timeout。dev 120 中 30 won、60 lost、27 wallclock、3 timeout。smoke 24 全部属于 dev，另有 holdout 982。原始二进制、零售输入摘要和实际默认值在 provenance 中标为不可用。`autoplay/docs/autoplay-configuration.md` 32–60 的 90/120 运行和两项未验收实验有不同语境。以上数字都不能作为 O 当前胜率，更不能移作 E 的达标线。政策和 CLI 的 `unset`、显式 0、1 应分别保留。

**冻结清单。** 以校验值保存 O、工具版本、编译器、锁文件、测试名、地图与资产身份、局内选项、策略开关、玩家视角、执行器、随机种子、单局日志与退出原因。原生可用时重新生成最小成功、拒绝、转换失败、混合编队、装运回滚各一份回放与诊断。列入 `tools/autoplay_candidate_check.py` 20–60、102–172、228–264 所做的候选身份与测试清单检查，保留 `.github/workflows/autoplay-release.yml` 36–59 的收据与成品校验。`tools/autoplay_benchmark.py` 641–753 的可比性要求继续适用。

- 原生回归可从干净 O 副本运行 `python3 -m tools.autoplay_candidate_check --require-clean --build-release`，按原工程支持的系统与依赖准备。它是构建与测试入口，需要配套资产的测试另跑。要比两种旧策略时明确选择 `vera20k-autoplay` 的 `retail-fixture` runner。
- `src/bin/autoplay-match.rs` 221–227 拒绝若干不可复现组合，确定性收据与回放采集分开跑。`autoplay/src/bin/replay.rs` 72–107 提供 `--verify-only` 与报告。`tools/autoplay_field_replay_report.py` 只统计接纳命令，无法从次数证明占领或抵达。
- O 录制文件能否由 E 读取必须单测。保留原引擎做原生哈希复核。另导出合法观察、授权变化、尝试和效果的版本化夹具做跨版本策略回归。固定轨迹只能测给定事实下的选择。策略一旦改变世界，后续成绩须靠重新跑局确认。

### 10.2　未改上游的首个验证闭环

**先跑薄切片，再抽共享内核。** 先抽象全部 Observation 会把原生特权、同步反馈与旧生命周期冻进新接口。只改 SDK 示例又会把演示策略当成完整实现。第一步只验证读一个实体、授权、一个移动、一次可观测拒绝、一个目标效果。第二步再从 Copilot 和 Bot 两条记录提取共同契约。

以下为**待运行命令**。使用能访问公开仓库与依赖源的环境，安装对应 Rust 工具链、Python 和引擎平台依赖。在独立工作目录执行，已有 checkout 可直接定位固定提交。宿主加载测试沿用 E release 工作流的测试名，采用项目 Cargo 包装入口。两个示例须从各自目录构建，使 `.cargo/config.toml` 生效。显式目标目录避免 Cargo 工作区默认路径差异。

```bash
set -eu
ROOT="$(pwd)"
git clone https://github.com/YuriPlanet/vera20k.git engine
git clone https://github.com/YuriPlanet/wasm-sdk.git sdk
git -C engine checkout --detach 35750c844befec0d82f1c53de1a91a4eca331eab
git -C sdk checkout --detach 83628381d659f7b490ebba450504f7770864b642
(
  cd sdk/examples/rust/autoplay-copilot
  rustup target add wasm32-unknown-unknown
  cargo build --release --locked --target wasm32-unknown-unknown --target-dir "$ROOT/out/player"
)
(
  cd sdk/examples/rust/autoplay-bot
  rustup target add wasm32-unknown-unknown
  cargo build --release --locked --target wasm32-unknown-unknown --target-dir "$ROOT/out/bot"
)
PLAYER="$ROOT/out/player/wasm32-unknown-unknown/release/autoplay_copilot.wasm"
test -s "$PLAYER"
find "$ROOT/out" -path '*/release/*.wasm' -type f -print
(
  cd engine
  VERA20K_VALIDATE_CLIENT_WASM="$PLAYER" python3 -m tools.cargo_run -- test --locked --lib -p vera20k-wasm-ext -- client_tests::validate_client_module_from_env --exact
)
```

**检查输出。** 验证测试名确实命中且环境变量传到测试进程，拒绝零测试或被跳过。若包装器未透传，按 E 工作流在对应构建环境使用同参数的 `cargo test`。上游发布固定的 SDK 提交另建干净副本重复 Copilot 构建和加载。若某版 Bot 示例缺少锁文件，先在独立副本生成并记录锁文件摘要，再以 locked 重跑，单列与官方发布差异。不能把客户端加载测试用在模拟模块上。示例配置采用 `target-cpu=mvp` 和 `+mutable-globals,+sign-ext,+nontrapping-fptoint,+bulk-memory,+multivalue`，还要检查成品实际导入、导出与宿主允许特性。WASI 目标不能替代。

**从示例到探针。** 原样示例用于加载冒烟。另在独立 SDK 工作副本暂时替换示例的自动决策循环，保留各自启动与事件注册，不同时运行原策略。探针只需以下逻辑，无须改 E。未把这份伪代码计为已运行原型。

```text
on_callback(events):
    apply_grants_and_collect_results(events)
    if simulation_frame_changed:
        read_own_actor_health_group_and_cell()
        if waiting:
            reconcile_rejection_or_destination_and_deadline()
        if armed_once and permitted and fresh and reachable_fixture_cell:
            record_attempt_and_send_one_move()
            clear_armed_flag()
    expose_minimal_counters()
```

1. 选固定 E 构建、合法零售数据与离线小地图。复制模块到引擎识别的配置目录下 `Copilots/` 和 `Bots/`，两者使用各自唯一文件名。检查有效路径、大小和 SHA-256，避免用户文件与随包文件同名遮蔽。Copilot 在离线遭遇战选择器启用并核对自动化状态。Bot 选独立电脑席位，核实 SeatHouse 和实际启动的是该摘要。
2. 使用单一可移动己方对象和已知空地，初始格与目标格不同。Player 用 K/client 的帧、读取、`find_page` 和 `Client::order`，Bot 用本席观察和 `House::order`，共同构造 `Order::move_to`。记录提交时刻、即时状态、可能的 Commanded 或拒绝、首次位移和最终位置。先运行无玩家输入的正例，再运行目标已满足、同模拟帧再次渲染和超时。
3. 负例分层。撤销授权与保留组对象应在网关前拦截，提交数为零。另用专用离线测试探针在授权有效时对同一单位自动发第二次窗口内请求，预期宿主拒绝，不能将其登记为执行成功。Bot 用可控场景制造排队后目标失效。验证 `Submitted` 和实际执行可以不同。
4. 单独运行 §3.3 的三个反例。用已拥有 Y 的空地夹具先隔离打包，再加占领、拥堵、归属变化和另一辆同型车。不能证明身份时该宿主保持禁用严格回收。分别测暂停、读档、丢事件、低渲染率与 Bot 故障回退。
5. 通过条件包括每个有条件成功的夹具均得到对应效果、重复帧零重复提交、禁用与保留零越权、缺证据零误报、未知在截止内终结、Bot 同输入重跑哈希一致。任何一项失败只阻断依赖它的功能。

**表现层也要验收。** O `M/autoplay_session.rs` 1–14、92–129 特意把生产命令和侧栏图标反馈配对。使用 E 原生入口不保证旧面板时序完全相同。已接纳生产要观察厂线与界面是否一致，停用或读档后不能留下幽灵进度，拒绝不能显示为已生产。若 E 已完成反馈，插件只显示授权与当前工作状态，避免重复写 UI。

**配置与持久化。** S AC 217–222 附近有偏好读写，#11 使用两字节 v3 并迁移旧长度。E U/storage 38–46 将键限制在 64 字节、单值 16 KiB、256 键、总量 256 KiB，U/mod 786、925 起按文件 stem 分区。选择独立稳定名称，版本字段、边界检查、坏值回到安全默认。只保存用户偏好，读档不恢复客户端旧任务和旧租约。Bot 保留与模拟存档兼容的有界状态，按模块摘要锁定恢复。离线报告可用带版本的 JSON，热路径使用 SDK 强类型与有界缓冲，禁止按 Rust 内存布局随意跨版本转储。日志不含全部环境、个人数据或隐藏情报。

### 10.3　职责链切换与退路

| 优先级和阶段 | 旧所有者 → 新所有者 | 切换门槛 | 失败时怎么退 |
|---|---|---|---|
| P0 冻结与观测 | 旧 runner、Board、测试工具 → 离线基准和合法视图夹具 | 版本、用例、输入、结果都有身份，缺项标记不可比 | 保持 O 原样可运行，停止横向比较 |
| P0 移动与授权 | app / Board → 两个入口、共同网关 | §10.2，含敌方筛选、命令窗口、生命周期 | 当前功能关闭，换回前一个已验证模块。Bot 故障计故障，不把原生接手成绩归给 Bot |
| P0 打包可行域 | 原生私有预检与近邻匹配 → 宿主能力表、强关联核验 | 按 Player 与 Bot 分别证明准入和身份 | 关闭该端回收。仍保留可独立验收的占领功能 |
| P1 经济首链 | plan、build、mining、factory_handoff → L0 生产观测、L2 额度与厂线、L4 原生动作 | 采集、生产、完成、放置、实体交付、取消或退款逐步核验 | 整链退回只读建议或关闭，不能把旧账本并开 |
| P1 局部行动 | navigation、safety、managed、tracked → 单实体执行器和原生例程适配 | 已附着、已在执行、遭拒、停滞、撤权和退出场景通过 | 禁用不可靠技能，回到已验证的原生基本命令 |
| P1 运输与回收 | tasks、joint_ops、asset_ops、asset_recovery → L2 领域模板及共享 Task 生命周期 | S0、F1–F13，另测无运输与禁止打包变体 | 关闭整个领域模板，保留无依赖的单项技能 |
| P1 完整本地托管 | strategy、composition、情报与后备逻辑 → L1 本地策略及 L0/L2 服务 | 冷启动、经济中断、基地丢失、终局、无模型、长局、无障碍试验 | 仅发布已验收的委托范围，移除失败迁移路径的写权限 |
| P2 机制和第二游戏 | MOD 示例、实验开关 → 领域扩展与 Minecraft 小原型 | 在新变体上复用契约有可测收益 | 把特殊约束留在领域内，不扩公共类型 |
| P2 外部高层 | 无此运行依赖 → 可选结构化输入 | 授权桥接、迟到和断连测试、目标匹配收益 | 完全关停，保留完整本地执行 |

**一个时期只能有一个写者。** O 与 E 是不同构建，适合独立跑相同夹具或离线影子比较。禁止让两份策略在同一席位各自以为自己有任务权。迁移期间影子端只收净化后的输入，使用无写能力的 sink。切换时停止新请求、隔离旧在途、失效代次、重建事实，然后新所有者接管。第一版优先在新局切换。每条链通过后移除对应的兼容写入口，保留版本标签和回归夹具。回滚模块版本不得破坏旧存档需要的模块摘要。

### 10.4　最小工程形态

建议先做一个 Rust package，构建两个互斥 feature 的 `cdylib` 产物，分开输出目录，测试复用普通库逻辑。若 SDK 宏、导出、依赖特性或打包要求使两端无法可靠隔离，立即改为一份共享库加两个小入口 crate。**不按层拆五个 crate。**

| 目录建议 | 职责与可依赖关系 |
|---|---|
| `src/core/` | 版本、资源、任务协调、结果语义、时钟与接口。禁止依赖 SDK、引擎、RA2 类型、文件和环境 |
| `src/ra2/` | 机制解释、局势、局部方法和领域模板，依赖 core。使用游戏自身的读模型，不引用 Simulation |
| `src/host/` | player、bot 读写适配与装配，依赖 SDK、core 和 ra2 边界。原始写句柄私有，仅 command gateway 可持有 |
| `tests/fixtures/`、`tools/` | 事实轨迹、故障注入、版本清单、基准和发布校验。工具可以读文件，guest 不依赖工具 |

CI 做依赖和导入名单检查。Player 成品不得导入 sim 写接口，Bot 成品不得带 UI、外部网络或超权操作入口。运行时通过假宿主记录每次提交并校验出处，补足静态依赖测试看不到的行为。只有出现第二游戏真实共用、构建隔离或独立版本发布需求再抽 crate。

### 10.5　测试矩阵与发行标准

| 层次 | 应保留或新增的测试 | 本阶段如何判定 |
|---|---|---|
| 规则和估计 | O `unit_role.rs` 595 起、`combat_capability.rs` 377 起，原生工程师、变体、换型、失效引用 | 已支持的硬机制正反例全部正确。另报未知、估计误差和覆盖率 |
| 任务与 Actor | `A/tasks.rs` 971–1162、`A/asset_recovery.rs` 286 起、`joint_ops.rs` 1151 起，生成乱序回执、撤权与重复状态 | 旧代次复活、错误释放、多写者、假成功、无限等待均为零 |
| 准入、权限和领域 | `C/board.rs` 1597–1672、2075–2182，E U/local 1572 起，逐域切换、无组、混合批次和乘员 | 保留对象零新提交，等待不冒充拒绝，批次逐个结算 |
| 宿主和闭环 | §3.3、§5.5、§10.2，成功、无反馈、延迟、读档、原生回退 | 按宿主列出支持、退化与禁用，零漏报崩溃与故障切换 |
| 确定性、回放与公平 | 同场景多次运行、保存恢复、配对隐藏世界、不同渲染频率 | Bot 同版本相同输入核对逐帧哈希和首分歧。Player 核实已录命令的重放与授权不变量，另测渲染变化下的效果 |
| 预算与规模 | 单位数、地图面积、可见比例、事件突发、规则数、席位数分档。开关缓存复跑 | 记录宿主扣费、页数、字节、内存峰值、积压最久年龄、p50/p95/p99 耗时和逾期比例。支持范围内预算陷阱为零，按最坏必要收尾成本留余量 |
| 全局和产品 | 经济、资产、运输、战局恢复、完整遭遇战、MOD 族和 §8.3 用户任务 | 同时报告有效请求覆盖、目标达成、故障与超时、输入负荷、保留参与和胜负。性能与体验阈值基于参考机和用户基线后冻结 |

分开建立 **O 原生复测、E+S Copilot、E+S 自限 Bot** 三条基线。对手 AI、控制方、席位经济、可见性、地图与规则摘要、帧率条件、启动参数不匹配时只报告分组结果。先在开发集跑按单因素可逆的 A/B，再做锁定留出测试。P3 适合找回归，无法独立支持泛化主张。新留出集最好另取未被历史调参使用的地图和 MOD 族。

**发布与许可核对。** 发行清单至少包含引擎与 SDK SHA、工具链、锁文件、输入 ABI、WASM SHA-256、宿主类型、授权默认值、适用版本、功能缺口与回滚方式。分别发布 Player 和 Bot，使用独立名称、版本化归档和可验证源码。上游选择器已有安装入口，首版无需引擎 fork，也无需把第三方模块直接塞进官方整包。

O 的 `Cargo.toml` 约 120 行标明 GPL-3.0-only，`LEGAL.md` 5–12、20–43、46–94 区分代码、来源标识、商标与品牌，并明确非商业使用属于项目请求。复用 O 代码的版本建议保留许可、版权、来源、变更声明及适用附加条款，按 [GPLv3 正文第 5–7 节](https://opensource.org/license/gpl-3.0) 准备对应源码和构建资料。S 示例的 MIT 来源单列保留，不能据 SDK 许可重标已搬用的旧代码。不要打包零售素材、未经授权的地图或官方独立品牌图。若希望用其他许可发行，先建立逐文件来源及权属清单，区分自行拥有的代码、获许可部分和独立实现。此处是基于仓库声明的工程发行建议，未对具体权属作法律认定。

## 11　仍需产品选择的问题

| 需要决定的取舍 | 建议默认值 | 什么证据会改变选择 |
|---|---|---|
| 严格回收不可用时，是否接受“就地占领” | 作为独立、可选的次优目标。默认不把它计入回收成功 | 用户目标和同场景价值对照证明就地持有本身有用 |
| 资金保留要做到尽力控制还是硬下限 | 先保留当前三领域与编队交互。未提供原子保障时，不对共享余额作硬承诺 | 若目标用户依赖硬下限，限制支出自动化或争取宿主原子校验 |
| 对外如何描述 Bot 公平性 | 明示“自限模拟席位”，与 Copilot 分榜 | 宿主提供强制玩家投影且配对隐藏世界、伪装和预算测试通过 |
| 项目是否需要在旧代码许可之外另行发行 | 优先沿用能保留现有代码与贡献记录的兼容路线 | 只有明确的再许可目标和完整权属证据才值得承担独立重写成本 |

以下无需等产品决策即可开始。冻结 O，构建固定 E/S 组合，完成移动与撤权闭环，并跑可见性、打包授权和身份交接三项反例。**第一轮交付物应是按宿主分开的实测能力表、可重放夹具和一个受控命令出口。** 这些证据将决定能迁哪些旧能力、哪些需要上游修正，也决定后续抽象的真实边界。

