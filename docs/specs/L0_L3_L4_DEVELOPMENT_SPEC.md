# SkyLyn / VERA20K：L0 领域解释与顾问、L3 实体自治、L4 原生行动开发规范

**版本：研究汇总 v1.0（拟议开发基线）**  
**适用范围：SkyLyn Alpha 01 后续开发；RA2 / Yuri's Revenge / VERA20K**  
**设计原则：Independent minds, shared purpose. 各自思考，共同行动。**

> 本文汇总六轮研究，可用于拆分开发任务、设计接口和编写测试。它不是已实现功能清单。规则与源码证据来自用户提供的 `skylyn.zip`、`ini.zip`；未运行 VERA20K、未编译 Rust、未重新验证上游 SDK。所有新增类型、函数、算法和优先级均为拟议设计，具体命名服从项目现有约定。原生语义未验证的能力不得直接开放自动执行。

## 0. 开发结论与范围

L0 的目标不是维护一个兵种克制表，也不是建立一组各自拥有策略的专家 Agent，而是构建一个基于有效规则、合法观察和可验证机制的 RA2 领域计算内核。它能够回答“是什么、能不能、会怎样、哪里更好、未来可能发生什么”，并提供可供 L1/L2/L3 组合使用的顾问查询。

L3 应能够自主使用这些知识选择局部行动，包括保持现状、改变目标、调整位置、等待、撤退、部署、请求支援。L4 是唯一命令出口，负责将局部意图转换为原生行动并提供可信反馈。

优先完成三个纵向用例：

1.  **防御塔选址**：输入建筑类型、保护资产、敌情、候选区域和约束；输出合法候选、增量保护、盲区、协同、友伤、交通影响。
2.  **间谍渗透**：输入间谍、目标建筑、合法情报和时限；输出伪装前置条件、候选路径、等待窗口、暴露风险及进入条件。
3.  **小队区域交战**：输入参战单位、中心格 B、半径 C、目标、时域和损失限制；输出可行性、候选战术、损失和完成时间区间；有校准依据时才输出条件化成功概率。

这三个用例贯穿能力、空间、情报、时间、特殊效果、跨实体协作和原生执行，可作为架构正确性的验收主线。

## 1. 五层权责与不可破坏的约束

| 层            | 职责                                                     | 禁止越界                                                     |
|---------------|----------------------------------------------------------|--------------------------------------------------------------|
| L0 Interpret  | 解释规则与合法观察；计算能力、风险、效果、候选、预测     | 不持有任务、资源或战略意图；不下令；不以 unit tag 伪造战斗力 |
| L1 Intent     | 选择目标、优先级、战略偏好；本地 AI 为基础，LLM 可选     | 不替代单实体局部方法；不绕过 L2/L4                           |
| L2 Coordinate | Task、跨实体承诺、资源分配的唯一所有者                   | 不规定每个 Actor 的具体路线与微操；Group 不是聚合 Actor      |
| L3 Actor      | 单实体自主决策，在任务范围内进行局部规划；提出资源需求   | 不私自分配其他 Actor；空闲 Actor 不主动制造战略任务          |
| L4 Gateway    | 检查授权、生命周期、行动窗口；唯一原生命令出口；收集反馈 | 不绕过宿主权限；不把提交成功当作任务成功                     |

数据流：Host 合法只读快照 → L0 解释/查询 → L1/L2/L3 使用结果 → L3 提案 → L4 检查与提交 → 原生运行 → 合法观察 → L2 效果判定。

保持现有 `src/core/` 与 `src/ra2/` 分离。通用核心只保存跨游戏必要的任务、授权、身份、资源、提案、回执抽象；RA2 的武器、地形、伪装、辐射、经济等留在领域模块。独立 host crate 是构建隔离，不按五层机械拆 crate。不要求单层独立运行，不引入事后自然语言解释系统，不把训练或 LLM 作为必要条件。

### 1.1 当前实现与目标的差距

附件中的 `docs/design/FIVE_LAYERS.md`、`docs/design/ARCHITECTURE.md` 明确 Alpha 01 仅是第一切片：

- `src/ra2/world.rs` 的 Goal 为 Reach，Action 仅 Move；Native/Ground/Flight/Burrow 枚举不等于宿主已支持模式切换。LocalGraph 是测试夹具，当前 adapter 不填充。
- `src/ra2/l0/combat.rs` 有直接火力估算和互斥特殊效果分类；特殊效果不应按普通 DPS 计算。
- `src/core/gateway.rs` 的 `CommandSink::submit` 返回 bool，只代表即时尝试。当前同任务同动作去重也会覆盖拒绝的尝试，需要在扩展行动时修正。
- `src/core/coordination.rs` 当前主要是排他资源、单 Actor Task、总期限和无进展期限；容量资源、跨阶段保护和持续条件尚待扩展。
- `adapters/vera20k-copilot/src/lib.rs` 仅实现显式委托的 Native Move，重新检查 `AutomationAllowed`、归属、session、预算等。
- `legacy/` 是迁移语料，不参与 active Cargo 构建；旧能力或旧测试存在不代表新项目已实现或通过。

## 2. 证据与有效规则体系

### 2.1 证据分级

每项能力、规则解释和顾问结论至少保留以下来源之一，并明确版本：

| 标识     | 证据                                        |
|----------|---------------------------------------------|
| INI      | 原始规则文件的显式字段或注释                |
| RESOLVED | 宿主有效规则、已确认默认值、规则层合并结果  |
| SOURCE   | 当前或旧源码的实现/静态审计，注明版本与路径 |
| OBSERVED | 合法实时观察；保留时间、viewer 和可读性     |
| NATIVE   | 固定宿主版本的原生实验结果                  |
| MODEL    | 有明确假设的推演、近似公式或启发式          |
| UNKNOWN  | 缺少证据、字段不可读、语义尚未支持          |

不得把 INI 声明、旧源码启发式、原生行为和模型预测混为一谈。规则缺失不自动等于 false/0；显式禁用、未提供、读取失败、未实现语义应可区分。

### 2.2 能力解释链

`Declared → Resolved → Potential → Effective → Applicable`

- Declared：INI 声明。
- Resolved：实际生效规则、默认值、引用、覆盖层、模式。
- Potential：类型可能具备的能力。
- Effective：根据乘员、部署、等级、弹药、控制、供电等得到当前能力。
- Applicable：针对具体目标、位置、时间和环境的适用性。

另设正交的 HostCapability：原生动作能否表达、能否预判、能否观察效果，以及当前是否获授权。理论可行不等于可执行。

### 2.3 规则加载要求

解析单位、建筑、武器、弹体、弹头、超级武器、地形、建筑占地、全局参数和 MOD 扩展。处理 Primary/Secondary、ElitePrimary/EliteSecondary、WeaponCount/WeaponN/EliteWeaponN、盖特阶段、乘员武器、部署武器、子单位和死亡武器。引用缺失、重复、循环、非法值应产生诊断。

旧 `capabilities.rs` 的 `0..8` 固定武器槽扫描不可直接迁移：原版 IFV 已有 17 槽。光棱坦克 SREF 使用 `Weapon1=Comet`、`EliteWeapon1=SuperComet`，不能仅依赖 Primary。

优先读取宿主有效规则；离线 INI 用于测试夹具和明确标注的回退。不得把 Ares/Phobos 扩展规则当作原版默认机制。

## 3. L0 十二个逻辑模型

| ID  | 模型         | 输出/职责                                             |
|-----|--------------|-------------------------------------------------------|
| M01 | Rule         | 有效规则、引用图、默认值、来源、版本                  |
| M02 | Capability   | 动态武器、乘员、等级、部署、免疫、状态转换            |
| M03 | Effect       | 直接/范围伤害、控制、维修、寄生、生成、资源、死亡效果 |
| M04 | Spatial      | 原生坐标、格子、射程、效果区域、建筑占地              |
| M05 | Mobility     | 通行、移动模式、桥梁、墙、可达区域、路径成本          |
| M06 | Intelligence | 合法观察、记忆、预测、情报新鲜度                      |
| M07 | Threat       | 火力、探测、控制、区域伤害、移动阻断                  |
| M08 | Temporal     | 冷却、弹道、部署、行动窗口、持续时间                  |
| M09 | Dependency   | 电力、支援、设施、运输、容量、条件图                  |
| M10 | Economy      | 资金、采矿周期、生产、科技、资源转换                  |
| M11 | Engagement   | 局部反事实、交战推演、损失与完成条件                  |
| M12 | Uncertainty  | 未知项、区间、假设、场景分布、模型误差                |

这些是逻辑边界，不是十二个 Agent，也不要求立即拆成十二个独立模块。建议 `src/ra2/l0/` 下逐步形成 rules、capability、model、advisory、query 子模块；保持现有 API 可渐进迁移。

## 4. 统一顾问数据契约

### 4.1 五种查询语义

Describe（当前是什么）、Check（是否可行）、Estimate（效果与代价）、Search（候选排序）、Forecast（未来条件化推演）。领域函数应复用同一组模型，不为每个问题另写独立规则解释器。

下列 Rust 为接口草案，非可直接编译的现有代码；占位类型需映射到项目类型系统。

``` rust
pub struct QueryContext<'a> {
    pub snapshot: &'a LegalSnapshot,
    pub rules: &'a EffectiveRules,
    pub host: &'a HostCapabilities,
    pub budget: QueryBudget,
}

pub enum Feasibility {
    Feasible,
    Conditional(Vec<Requirement>),
    Infeasible(Vec<Reason>),
    Unknown(Vec<MissingFact>),
}

pub enum Estimate<T> {
    Exact(T), // 仅用于确有精确依据的值
    Bounds { lower: T, upper: T },
    Approx { value: T, model: ModelId },
    Unknown(Vec<MissingFact>),
}

pub struct Candidate<T> {
    pub value: T,
    pub feasibility: Feasibility,
    pub effects: EffectForecast,
    pub costs: CostVector,
    pub risks: RiskVector,
    pub requirements: Vec<Requirement>,
    pub evidence: Vec<EvidenceRef>,
}

pub struct Advice<T> {
    pub candidates: Vec<Candidate<T>>,
    pub evaluated_at: Tick,
    pub dependencies: DependencySet,
    pub assumptions: Vec<Assumption>,
    pub completeness: Completeness,
    pub model_revision: ModelRevision,
}
```

硬约束（权限、可通行、友伤上限、资源、期限）先于软偏好。成本与风险保留多维数据；由调用者提供目标与权重，L0 可以返回 Pareto 候选及有依据的排序，不内置战略偏好。没有合法候选、情报不足、预算耗尽、机制不支持、宿主不支持必须分别表达。空候选不能自动解释为任务不可能。

建议复用 core 已有 Fact 的 Known/Unknown/Stale 语义。概率另设专门类型，附带目标定义、场景分布、样本量、区间和校准状态，不使用普通评分冒充概率。

### 4.2 查询目录（优先实现的代表性接口）

| 顾问域   | 建议接口                                                                                                              | 关键输出                        |
|----------|-----------------------------------------------------------------------------------------------------------------------|---------------------------------|
| 能力     | `describe_capabilities`, `resolve_effective_weapons`, `check_action`, `weapon_match`                                  | 当前能力、目标适配、缺失条件    |
| 组合     | `evaluate_combination`, `recommend_passengers`, `evaluate_support_network`                                            | 动态武器、协同增益、容量与依赖  |
| 空间     | `weapon_distance`, `effect_footprint`, `find_firing_positions`, `evaluate_line_of_fire`                               | 射程、盲区、射击位置、几何依据  |
| 导航     | `recommend_routes`, `estimate_travel_time`, `evaluate_route_risk`, `find_alternative_crossings`                       | 路径、耗时、风险、模式转换      |
| 情报     | `describe_contact`, `estimate_contact_reach`, `evaluate_intel_freshness`, `recommend_recon_sites`                     | 情报时效、可能位置、侦察收益    |
| 防御     | `recommend_defense_sites`, `evaluate_defense_network`, `find_defense_blind_zones`, `evaluate_base_accessibility`      | 合法选址、增量保护、出口连通    |
| 渗透     | `recommend_infiltration`, `evaluate_infiltration_target`, `evaluate_capture_access`                                   | 伪装、进入路线、收益、暴露风险  |
| 战斗     | `forecast_engagement`, `estimate_time_to_kill`, `rank_targets`, `rank_indirect_damage_targets`                        | 输出、损失、击毁时间、目标排序  |
| 微操     | `evaluate_local_alternatives`, `evaluate_fire_and_move`, `allocate_fire`, `recommend_retreat`                         | 保持/攻击/移动/撤退的短时反事实 |
| 阵型     | `estimate_frontage_capacity`, `recommend_formation_slots`, `evaluate_screening_positions`, `evaluate_intercept_route` | 有效参战容量、掩护、拦截        |
| 区域效果 | `evaluate_effect_at`, `rank_effect_centers`, `estimate_collateral_damage`                                             | 范围效果、友伤、有效目标        |
| 支援     | `evaluate_repair`, `evaluate_support_overlap`, `evaluate_asset_preservation`, `evaluate_action_window`                | 服务收益、时间窗口、资产风险    |
| 运输     | `check_boarding`, `recommend_transport`, `evaluate_unload_sites`, `forecast_transport_cycle`                          | 尺寸、容量、装卸、后续任务      |
| 特殊能力 | `evaluate_deployment`, `forecast_control_effect`, `evaluate_parasite_entry`, `recommend_parasite_removal`             | 状态转换、控制与解除            |
| 海空     | `evaluate_anti_submarine_coverage`, `recommend_naval_escort`, `estimate_sortie_cycle`, `evaluate_return_to_base`      | 反潜、防空、弹药、停机位        |
| 地形     | `find_critical_crossings`, `evaluate_bridge_destruction`, `evaluate_bridge_repair`, `evaluate_wall_breach`            | 拓扑变化与双方影响              |
| 经济     | `estimate_income`, `forecast_cashflow`, `evaluate_factory_expansion`, `recommend_expansion_sites`                     | 收入、资金缺口、产能、矿区价值  |
| 超级武器 | `rank_superweapon_targets`, `evaluate_power_dependency`, `forecast_effect_window`                                     | 目标收益、时序、禁用区、依赖    |

名称可调整。首期只实现能够被纵向用例调用并验证的子集，不创建大量空壳函数。

## 5. RA2 机制与实用组合登记表

以下参数来自附件 `ini.zip/rulesmd.ini` 的显式配置，除非另有说明。伤害、ROF、Range 均为规则名义值，不等同实际 DPS、命中率或精确效果。跨阵营组合须以实际可获得单位、合法装载与授权为前提。

### 5.1 IFV：动态武器替换

`[FV] Gunner=yes; Passengers=1; SizeLimit=1; WeaponCount=17; Cost=600`。原版模式索引从 0 开始，对应 `Weapon{IFVMode+1}`。空载使用 HoverMissile；不得累加全部武器槽。

| Mode | 乘员示例             | 武器              | L0 解释                                          |
|-----:|----------------------|-------------------|--------------------------------------------------|
|    0 | 空载/默认            | HoverMissile      | 通用导弹，按实际弹体判断对空/地                  |
|    1 | 工程师               | RepairBullet      | 机械维修；不等于工程师占领能力                   |
|    2 | GI、动员兵、间谍     | CRM60             | 机枪；间谍渗透能力不转移给载具                   |
|    3 | 防空步兵             | CRFlakGuyGun      | 本配置 FlakTProj AA=no、AG=yes，不按名称推断防空 |
|    4 | 海豹、谭雅、鲍里斯等 | CRMP5             | 反步兵，实际装甲修正                             |
|    5 | 狙击手               | AWPE              | 远程反步兵；ROF 60、Range 14                     |
|    6 | 磁暴步兵             | CRElectricBolt    | 电击；不自动继承线圈充能 AssaultBolt             |
|    7 | 疯狂伊文/超时空伊文  | CRNuke            | 自爆、范围伤害、辐射                             |
|    8 | 尤里复制人           | CRMindControl     | 按 PsiPulse 等实际效果解释，不按名称推断心控     |
|    9 | 辐射工兵             | CRRadBeamWeapon   | 辐射束；不自动继承部署辐射区                     |
|   10 | 超时空军团兵         | CRNeutronRifle    | Temporal 消除，非普通 DPS                        |
|   11 | 恐怖分子             | CRTerrorBomb      | 自爆，Damage 250、Range 1.5                      |
|   12 | 动物类               | CowShot           | 特殊槽，按实际合法乘员及武器解释                 |
|   13 | 尤里新兵             | CRPsychicJab      | 心灵攻击                                         |
|   14 | 病毒狙击手           | CRVirusGun        | 远程反步兵及对应特殊效果                         |
|   15 | 尤里 X               | CRSuperMindBlast  | 范围特殊攻击，非普通心控                         |
|   16 | 重装大兵 GGI         | CRMissileLauncher | 对空/地，Range 8、Burst 2                        |

实用组合：工程师 IFV 伴随装甲部队；狙击 IFV 反步兵；重装大兵 IFV 机动导弹；恐怖分子 IFV（名义总造价 800）近距离自爆；伊文 IFV（Damage 200、Range 1、CellSpread 5、RadLevel 500）大范围自爆。恐怖分子模式 CellSpread 2、PercentAtMax .5；伊文模式 CellSpread 5、PercentAtMax .25。

`FV.DeathWeapon=CRNuke` 的原始注释明确是伊文乘员特殊情况。必须按实际乘员验证死亡触发，不能给所有 IFV 添加核爆，也不能重复计入自爆与死亡效果。

### 5.2 战斗要塞：乘员并行能力

`BFRT`：Cost 2000、Strength 600、Passengers 5、SizeLimit 2、OpenTopped=yes、OmniCrusher=yes。不同于 Gunner：乘员可能通过自己的有效武器攻击，而非替换载具唯一武器。

候选组合：5 GGI（名义总造价 4000）；4 GGI + 海豹（混合目标）；加入狙击、病毒或超时空单位以提供特殊效果；外部维修 IFV 支援。具体 OpenTransportWeapon、目标选择、射程、FireInTransport、容量占用、特殊能力可用性必须验证。不能将恐怖分子、伊文或恐怖机器人原生特殊武器无条件计入车内火力。

### 5.3 其余机制登记

| ID   | 机制与组合               | 规则锚点                                                                          | L0/L4 重点                                         |
|------|--------------------------|-----------------------------------------------------------------------------------|----------------------------------------------------|
| C003 | 巨炮 + 近程防御          | GTGCAN/GrandCannonWeapon：150/120/15，最小射程3；CellSpread 2                     | 盲区、友伤、弹道、保护入口；L4 验证攻击与放置      |
| C004 | 光棱塔网络               | ATESLA/PrismShot 120/45/8；PrismSupport Range 8；PrismSupportModifier 150%、Max 8 | 支援图、冷却、供电、支援公式；区分原版与 Ares 转发 |
| C005 | 磁暴线圈 + 磁暴步兵      | TESLA Overpowerable；CoilBolt 200/80/7；OPCoilBolt 300/80/8；SHK AssaultBolt      | 充能条件、断电阈值、有效武器切换；验证充能目标命令 |
| C006 | 武装直升机部署火炮       | SCHP IsSimpleDeployer、DeployToLand、DeployFire；160mm 90/100/12                  | 飞行/落地/部署转换、精英 Burst 2、解除部署         |
| C007 | 磁电坦克 + 控制/火力支援 | TELE MagneticBeam Range 12、Min 3、LocomotorBeam                                  | 牵引与落点风险；Damage 5000 不能视为直接伤害       |
| C008 | 遥控坦克 + 远程火力      | ROBO 心控/辐射免疫、PoweredUnit、AmphibiousDestroyer                              | 机器人控制中心依赖、跨地形路径                     |
| C009 | 驱逐舰/海豚/神盾护航     | DEST Spawns=ASW；DLPH Sensors/IsSonic；AEGIS NavalTargeting                       | 水面/水下/空中适配、声波、反潜、护航               |
| C010 | 生化反应炉 + 合法步兵    | YAPOWR Power 150、ExtraPower 100、Passengers 5、InfantryAbsorb                    | 资源转换、乘员机会成本、断电风险                   |
| C011 | 机场 + 战机              | ORCA Ammo 1、AirportBound；GAAIRC NumberOfDocks 4                                 | 出击/返航/装填、停机位、机场损失                   |
| C012 | 铁幕/超时空/力场护盾组合 | 超级武器规则、ForceShieldDuration 500、BlackoutDuration 1000                      | 区域中心搜索、两阶段目标、保护与断电窗口           |
| C013 | 光棱坦克 + 前排          | SREF Weapon1=Comet、EliteWeapon1=SuperComet；弹体 Shrapnel                        | 散射目标收益、递归事件、前排保护                   |
| C014 | 磁暴散射                 | Electricbounce ShrapnelWeapon=TeslaFragment、Count 2                              | 通用散射机制，不按单位名硬编码                     |
| C015 | 辐射工兵 + 免疫单位      | DESO RadEruptionWeapon RadLevel 500；DRON/ROBO 等免疫                             | 持续区域、空间衰减、不同单位专属通行风险           |
| C016 | 恐怖机器人寄生/维修反制  | DRON DroneJump；Parasite、LimboLaunch、FireInTransport=no                         | 附着、周期效果、脱离；分别验证维修方式             |
| C017 | IFV 自爆差异             | CRNuke / CRTerrorBomb                                                             | 自毁、死亡触发、辐射、友伤、不可逆命令             |
| C018 | 两栖运输 + 工程师/间谍   | LCRF/SAPC Passengers 12、SizeLimit 6                                              | 装载容量、登陆、卸载后可达性、回收                 |
| C019 | 工程师多用途             | ENGINEER/SENGINEER/YENGINEER Engineer=yes、DefuseKit                              | 占领、维修、拆弹、桥梁维修等分别验证               |
| C020 | 桥梁与墙体改造           | BridgeStrength、BridgeDestruction、CABHUT BridgeRepairHut                         | 图连通性、敌我影响、Overlay 目标                   |
| C021 | 浮游碟压制设施           | DISK DiskDrain、DrainWeapon                                                       | 电力/资金/设施压制语义按原生验证                   |
| C022 | 心灵控制与混乱           | MIND MultipleMindControlTank；CAOS ChaosAttack                                    | 控制容量、超载、阵营/目标变化、免疫                |
| C023 | V3/无畏/航母子单位       | Spawns、SpawnsNumber、再生规则                                                    | 飞行、拦截、弹药、返回与再生；非即时 DPS           |
| C024 | 驻军与坦克碉堡           | Occupier、CanBeOccupied、MaxNumberOccupants、Bunker                               | 驻军武器、占用、卸载、保护                         |
| C025 | 间谍渗透                 | SPY Agent/Infiltrate/CanDisguise；建筑 Spyable                                    | 反伪装、进入、具体建筑效果、合法观察               |
| C026 | 伊文炸弹、C4、鲍里斯召唤 | IvanBomb、Sapper、Flare 等                                                        | 延迟、目标类别、拆除、空袭子单位                   |
| C027 | MCV/建造场转换           | AMCV/SMCV/PCV DeploysInto；建筑 UndeploysInto                                     | 权限、占地、后继身份、资产保护                     |
| C028 | 碾压与防碾压             | Crusher、OmniCrusher、OmniCrushResistant                                          | 通行与碰撞语义、有效目标、原生行为                 |

C001/C002 对应 IFV 与战斗要塞。C021–C028 是本汇总的登记编号，不代表已完成实验。每个机制在实现时建立记录：规则锚点、有效能力、触发/条件、L0 查询、L4 动作与观察、原生实验、MOD 变体、未支持情况。不要将整张表变成固定兵种配方；它是机制覆盖和测试索引。

## 6. 武器与效果计算规范

### 6.1 组合效果

互斥 `WeaponEffect` 可保留作快速分类，但最终武器描述应支持多个带触发条件的效果。

``` rust
pub struct WeaponDescriptor {
    pub id: WeaponId,
    pub targeting: TargetingRules,
    pub timing: WeaponTiming,
    pub projectile: ProjectileDescriptor,
    pub effects: Vec<EffectDescriptor>,
    pub requirements: Vec<Condition>,
}
pub struct EffectDescriptor {
    pub trigger: EffectTrigger,
    pub selector: TargetSelector,
    pub payload: EffectPayload,
    pub conditions: Vec<Condition>,
}
```

触发：发射、命中、周期更新、死亡、状态进入/退出。效果：直接伤害、范围伤害、状态、持续区域、子单位/散射、自身消耗、所有权、资源转换、形态转换。

处理依赖链：目标适配 → 发射条件/冷却/弹药 → 弹道/命中 → 弹头/距离/装甲/友伤 → 等级与状态修正 → 接收者变化 → 后续事件。该链是计算组织，不声称已验证原生运算顺序。

分开 `CanTarget`、`CanFire`、`CanAcquire`、`CanRetaliate`、`CanDamage`、`CanAffect`、`CanReach`。旧 `armor.rs` 中主动开火、还击、被动索敌区分值得保留。

### 6.2 快速直接火力

仅在直接伤害、已知装甲修正、合法目标、有效武器及适用状态下使用近似 `Damage × Burst × Verses / ROF`。实际射击受弹道、转向、装填、弹药、目标移动、散布、等级等影响。不同可选武器取适用候选，不简单相加；OpenTopped 等并行来源须单独处理。区分伤害/模拟帧与真实秒，不能未经验证换算。

等级只应用单位实际获得的 VeteranAbilities/EliteAbilities，不能对所有老兵施加全部全局加成。精英武器替换、叠加、取整需验证。

### 6.3 范围、持续和特殊效果

- 范围伤害：使用 CellSpread、CellInset、PercentAtMax、AffectsAllies、ProneDamage 等。旧解析器对 AffectsAllies 的默认解释为 true，仍须对目标宿主验证；缺失字段不能直接推断无友伤。可用线性衰减作 MODEL 级估算，不能称为原生公式。
- 散射：弹体引用 ShrapnelWeapon/ShrapnelCount，构建有界效果树；实际目标选择、命中与递归数量待原生校准。防循环引用与事件爆炸。
- 辐射：原始 Radiation 配置 RadLevelMax 500、RadApplicationDelay 16、RadLevelDelay 90、RadLevelFactor .2、RadDurationMultiple 1。`min(level,500) × .2 × Verses` 可作为单次名义估算，不含原生空间衰减、取整和其他修正。免疫、区域叠加、实际持续时间独立处理。
- Temporal、心控、牵引、寄生、混乱、排水/吸收、维修、子单位等使用专用状态和效果模型；Damage 可能是控制容量或占位值，禁止无依据转成 DPS。
- 自爆和死亡爆炸按实际触发、乘员、因果链计算；不可逆动作单独标记。
- 友伤估算包含己方、盟友、需保护资产、在途效果与未来位置不确定性。

## 7. 空间、情报、威胁与时间

### 7.1 空间与导航

显式区分 CellKey、原生坐标、grid_distance、world_distance、weapon_distance、path_cost、effect_footprint、building_footprint。当前切比雪夫距离只适合粗筛，不能作为所有武器和原生寻路的精确度量。

根据 SpeedType、MovementZone、Locomotor、地形系数、桥面、建筑、占用、可见性构建不同通行图。真实多模式搜索状态为 `(cell, mode, state[, time])`；只有实际支持的转换才建边。对 Native Move 的路径预测必须标记近似，并根据实际进度纠正。不能声称 SDK 已提供完整原生路径。

局部 A\*/Dijkstra：邻接索引、有界节点扩展、确定性排序、必要时分层搜索；若等待影响风险，使用时间扩展图或有界安全时间窗。拓扑变化按受影响区域失效，墙体 Overlay 与普通实体目标分开。

### 7.2 情报与公平

实时 Observed、历史 Remembered、推演 Predicted、已否定 Disproved、Unknown 分开。保留 last_seen、来源、viewer、位置范围、可读属性。旧 perception.rs 的 450 帧记忆仅是旧策略参数；不能直接当作通用情报寿命。失去视野不等于死亡，重新观察到空地只否定相应位置假设。

移动敌军的可能位置由最后观察位置、经过时间、速度和已知通行图估计。可能范围不是概率分布。历史建筑可以作为侦察目标，但记忆标识不能直接作为实时原生句柄。

Copilot 与 Bot 都必须遵守项目合法观察边界；Bot 可读更广不意味着策略可用全知信息。禁止继承旧 `AUTOPLAY_HONEST` 的全知回退。派生统计、事件、缓存、诊断也不能泄露隐藏敌情。用不可见世界变化而合法输入不变的成对测试验证非干扰。

### 7.3 多通道威胁

ThreatVector 至少包含直接/范围伤害、控制、探测、移动阻断、持续区域、情报不确定性。根据目标装甲、免疫、移动方式、伪装、任务、时间进行投影。间谍、坦克、遥控坦克和部署火炮不共享单一固定风险值。

威胁空间索引按实际武器最大有效范围与时间窗口建立；不继承旧 kite 的固定 24 格威胁搜索上限。区分敌方威胁与己方可能友伤。

### 7.4 行动窗口

使用模拟 Tick 而非渲染帧或墙钟。行动最早可执行时刻受宿主限流、在途命令、预算、状态、原生延迟影响。撤退、支援、部署等必须判断 `最早执行 + 完成耗时` 是否早于危险/截止时刻。

附件的固定版本上游审计记录 Copilot 每实体 15 模拟帧自动命令窗口及阵营级限制；实际开发应重新验证当前版本，不将历史数值硬编码为跨宿主常量。L4 提供只读行动窗口事实，L0 解释其可行性。

## 8. 三个核心顾问的算法规格

### 8.1 防御塔选址

``` rust
recommend_defense_sites(ctx, tower_type, protected_assets, region, constraints)
    -> Advice<DefenseSite>;
```

1.  枚举候选格，按建筑实际占地和当下宿主 Placeable 检查；未来清障后的合法性只能条件化预测。
2.  排除阻塞生产出口、矿车路线、关键连通区域或违反资源/供电/建设限制的位置。
3.  根据合法敌情和地形构建可能进攻流量；分别评估空、地、水下等目标。
4.  计算射程、最小射程、弹道、预计有效停留时间、装甲匹配、支援图和供电依赖。
5.  对比放置前后预计资产损失、增量覆盖、友伤、塔自身风险、交通成本；返回多候选及盲区。
6.  在真正建造前由 L4 重新核验授权、生产状态与摆放合法性。

光棱塔以支援图评估增量邻接和实际可用支援，不能把几何连通分量直接当作伤害倍率。巨炮重点评估近身盲区与友伤。磁暴线圈考虑充能人员及供电。可比较维修、恢复供电、机动防御等替代方案。

验收：覆盖有效敌军入口且不封堵生产出口；加入已占用格后结果失效；改变最小射程、供电、支援规则后结果正确更新。

### 8.2 间谍渗透

``` rust
recommend_infiltration(ctx, spy, target_contact, constraints)
    -> Advice<InfiltrationOption>;
```

1.  检查合法实时身份、伪装状态、目标建筑 Spyable、进入条件、宿主动作支持。
2.  读取合法观察中的反伪装者、移动趋势、可能活动区域；`DetectDisguise=yes` 是能力线索，Sight 不是已验证的探测半径。
3.  建立 `(cell, time, disguise_state)` 有界搜索，边为移动、等待及已验证的伪装转换。
4.  比较直达、绕行、等待巡逻空档、先侦察、运输接近、请求清障/支援等候选。风险分开记录探测、追击、暴露后承伤、友伤、阻塞、情报不足。
5.  输出路线、等待点、预计到达、暴露风险、必要观察与进入条件；执行前再核验目标与探测风险。
6.  渗透效果按建筑实际机制确认，不能以间谍消失为成功。断电、资金、科技、生产等级、雷达、超级武器等分别建模。

验收：合成巡逻场景中可比较等待与绕行；探测者移动使旧路线失效；不可见敌军变化不泄露；宿主缺少伪装观察时返回未知或条件化方案，不宣称安全。

### 8.3 小队区域交战

``` rust
pub enum RegionSpec {
    Square { center: CellKey, radius: u16 },
    Circle { center: CellKey, radius: Distance },
    Rectangle { min: CellKey, max: CellKey },
    Cells(Vec<CellKey>),
}
pub struct EngagementRequest {
    pub participants: Vec<ActorId>,
    pub region: RegionSpec,
    pub objective: CombatObjective,
    pub horizon: TickDelta,
    pub max_loss: Option<LossLimit>,
    pub intel_policy: IntelPolicy,
}
forecast_engagement(ctx, request) -> Advice<EngagementOption>;
```

Square(B,C) 表示中心 B 向四周扩展 C 格的方形，与可玩地图相交，最多 `(2C+1)^2` 格。它不是武器射程。目标应明确：清除已知敌军、摧毁指定对象、控制区域、保护资产、牵制等；区域清空需要额外观察证据。

三级计算：

- Level 1：能力筛选、通行、免疫、目标适配、射程、必要支援。
- Level 2：有界离散事件推演。事件包含 Arrive、WeaponReady、Fire、Impact、ApplyStatus、PeriodicEffect、Recover、Destroy、OwnershipChanged、ReinforcementArrived。处理空间容量、火力分配、冷却、在途攻击、维修和特殊状态。
- Level 3：明确敌军行为、增援、命中与情报假设的场景集合。仅在存在合理概率分布时输出条件化成功率，并报告样本、抽样区间与模型校准状态。

比较直接进攻、侧翼、远程压制、分批进入、等待支援、撤退等候选。输出任务达成、损失、时间、风险、依赖与未知项。多个成功条件的联合概率不能假设独立后相乘。无可靠分布时输出场景结果与上下界，不伪造百分比。

验收：不把不可攻击目标计入有效输出；狭窄通道限制参战容量；未知特殊机制降低完整性；不同任务目标产生不同结果；原生测试校准预测偏差。

## 9. L3 实体自治与高频战术

Actor 循环：读取合法事实与任务约束 → 检查现有方法是否仍有效 → 生成局部候选（包括保持）→ L0 有界比较 → 选择方法或提出 Need → L4 提案 → 根据反馈和实际进展修正。不得让 L0 自动产生原生命令。

| 战术      | 计算要求                                                                         |
|-----------|----------------------------------------------------------------------------------|
| 风筝/拉扯 | 比较保持攻击、冷却后撤、侧移、撤离；考虑射程差、速度、转向、命令窗口、下一次开火 |
| 集火      | 预计在途攻击、实际冷却、目标 HP、维修、威胁削减、伤害溢出；避免重复分配          |
| 阵型      | 有效射击位置、通道容量、碰撞、范围伤害暴露；不假设全队同时开火                   |
| 护卫/拦截 | 以敌军可能到达时间与实际拦截能力评估保护效果，不只按距离跟随                     |
| 维修/轮换 | 比较替换成本、等级、稀缺能力、任务价值、维修服务可达性                           |
| 部署/撤离 | 比较状态转换耗时、当前与未来能力、风险和后续可行动窗口                           |
| 区域控制  | 计算敌我免疫、友伤、通行、持续时间、补给和拓扑影响                               |

保持行动必须是合法候选。新行动需扣除切换成本；用收益阈值、迟滞和实际进度防止来回移动、反复切换目标。阈值属于策略配置而非原生规则。

L0 可以计算联合目标/火力分配，但跨实体份额和承诺由 L2 管理；每个 Actor 仍自主选择其局部实现方法。

## 10. L2 协同与任务可靠性

保持单 Actor Task；多个 Task 通过同一宏观 Operation（建议扩展）及承诺关联。容量资源按真实用例扩展，例如运输座位、机场停机位、生产额度、维修服务、资金。批量本地预留成功不等于原生命令原子执行。

``` rust
pub struct SupportRequirement {
    pub beneficiary: ActorId,
    pub capability: CapabilityRequirement,
    pub region: RegionSpec,
    pub active_from: Tick,
    pub required_until: Tick,
    pub minimum_effect: EffectThreshold,
}
```

L0 解释需求与候选，L2 分配资源和持有承诺，L3 决定具体位置和方法。支援关系必须有有效时间重叠；支援失效时重新评估或暂停受影响动作。

区分 TaskState（生命周期）、ActionGate（具体动作许可）、Barrier（跨实体条件）。Blocked 不应一概允许所有动作，也不应阻止安全准备动作。L4 对关键动作重新检查许可。

进展证据扩展：阶段完成、资源到位、障碍消除、目标状态、局部路线进展。现有 best_remaining 适合单次移动，不适合多阶段任务的唯一指标；局部重规划不能无限重置无进展期限。

公平调度：结合命令窗口、截止余量、等待年龄、紧迫性、预计收益，保证有界公平。现有固定 TaskId 遍历与 max_attempts 未来可能造成饥饿。

### 10.1 综合案例：夺取建造场并回收 MCV

目标可占领且可回收的证据 → 资源预留 → 工程师接近/清障/掩护 → 进入屏障（工程师到位、掩护仍有效、目标合法、命令窗口）→ 确认所有权 → 保持资产保护 → 验证回收许可 → 打包 → 强证据关联后继 MCV → 护送撤离。

占领完成不是回收任务终点；不得被其他策略出售。工程师迟到、掩护失效、目标出售、权限变化、打包拒绝、后继身份不明均有明确暂停/失败/重规划分支。没有验证回收权限前，不为回收目标投入不可逆成本。不能凭距离或类型接管附近陌生 MCV。

## 11. L4 原生行动契约

### 11.1 宿主能力自描述

Copilot 与 Bot 分开登记。每个 ActionKind 至少记录：可表达性、无副作用预判、可观察性、回执强度、命令窗口、授权域、宿主版本、原生探针状态。不能用一个 Supported bool 混淆“有编码”“能提交”“能执行”“能确认”。

``` rust
pub struct HostCapability {
    pub action: ActionKind,
    pub availability: Availability,
    pub preflight: PreflightSupport,
    pub observation: ObservationSupport,
    pub receipt: ReceiptSupport,
    pub timing: TimingConstraints,
}
```

行动生命周期：Proposed → Admitted → Submitted → NativeEvidence → EffectObserved → Reconciled。每步允许拒绝、延迟、取消、超时、未知。尝试标识是本地 AttemptId，不假定 SDK 回显。区分任务目标达成证据与行动因果证据。

### 11.2 行动登记表

下表为目标契约，非已实现 SDK 映射。上游静态依据来自附件 `docs/reference/AutoPlay_Architecture_Review.md`，固定审计 commit `35750c844befec0d82f1c53de1a91a4eca331eab`；需对实际采用版本重验。

| 行动              | 主要前置条件                        | 原生效果确认                | 重试/证据状态                                   |
|-------------------|-------------------------------------|-----------------------------|-------------------------------------------------|
| Move              | 归属、委托、位置、通行、窗口        | 到达或有效进展              | 当前有 Native Move 源码；幂等目标型，按进度重试 |
| Attack/AttackCell | 实时目标/合法格、有效武器、友伤约束 | 原生攻击意图/效果、目标状态 | 持续意图型；不能用目标死亡单独证明因果          |
| Load              | 合法乘员、载具、容量、尺寸、交接    | 乘员关系、载具计数          | 审计记录 Enter 25；状态核验后重试               |
| Unload            | 已装载、合法卸载位置                | 乘员离开、恢复有效状态      | 部分 client 编码无 Commanded；不得盲重发        |
| Deploy/Undeploy   | 当前状态、目标状态、地形            | 目标部署状态/转换关系       | 目标状态型；原生 Toggle 未知结果时禁止重发      |
| Charge/Support    | 适配目标、距离、有效支援能力        | 支援/充能状态或有效武器变化 | 具体命令和状态待探针                            |
| Repair/Defuse     | 合法目标、服务能力、资源            | HP 或寄生/炸弹状态变化      | 不假设各种维修效果等价                          |
| Disguise          | 合法伪装目标、能力                  | 伪装状态改变                | 命令与观察待验证                                |
| Infiltrate        | 目标合法、进入条件                  | 对应渗透效果                | 不以间谍消失为成功                              |
| Capture           | 工程师、目标可占领                  | 所有权/损伤/维修分支        | 审计记录 CaptureBuilding 17；不盲重发           |
| Repack            | 选项、所有者、权限、状态            | 强关联后继 MCV              | UndeployBuilding 7；Bot 权限与身份 P0 阻塞      |
| Build/Train/Place | 生产类别、队列、资金、摆放          | 完成、放置或新实体          | 生产与放置分开；扣款不是完成                    |
| Harvest/Service   | 合法资源/服务目标、状态             | 采集、交付或服务效果        | 依原生周期和进展纠正                            |
| Superweapon       | 充能、资金、合法目标、阶段          | 释放与效果证据              | 多阶段及禁用区待验证；不可逆                    |
| Sell/Sacrifice    | 明确任务授权、资产保护、收益约束    | 资产消耗与对应效果          | 不可逆；未知结果禁止盲重试                      |

### 11.3 Gateway 修正要求

将即时 bool、尝试状态、原生事件、观察效果分离。记录本地 attempt、actor/session/incarnation、task、action、提交 tick、授权版本、admission、native evidence、effect evidence。对无法关联的同类在途尝试串行化；不能伪造因果关联。

重试分四类：幂等目标型、持续意图型、状态切换型、不可逆消耗型。当前 gateway 对拒绝尝试也记录并永久去重同一任务同动作，扩展时需修正；不得为解决重试而绕过宿主限流。结果未知的 Toggle、出售、自爆、超级武器禁止盲目重发。

授权撤销与临时读取失败区分：明确撤权/失去归属立即阻止后续提交；未知或分页未完成暂停相关动作并重读，不扩大授权，也不误判死亡。取消只停止未来命令，不意味着撤销已生效命令。

### 11.4 P0 宿主探针

1.  可见性、伪装、事件和派生信息；Copilot/Bot 分别验证合法观察。
2.  `AutomationAllowed`、归属、委托、玩家接管、session/代次、命令拒绝、时间窗口。
3.  Native Move 实际执行与反馈；建立最小可重复原生测试框架。
4.  原生目标适配、有效武器、冷却、乘员/部署观察；核实 `WeaponReady` 等可读性。
5.  Capture、Repack、后继身份关联；分别测试人类原生、Copilot、普通 Bot。附件审计推断 Bot 自有建造场可能被人类/委托检查拒绝，未运行证实。
6.  部署、卸载、生产、超级武器的回执缺口与不可逆重试。
7.  Placeable 的真实范围；不要将当下可摆放推断为假想清障后可摆放。
8.  原生路径前缀、在途弹体全集缺失时使用合法近似；Bot AttachRoutine/DetachRoutine 不等于 Copilot 支持。

如 SDK 缺失关键能力，记录最小复现与上游需求，按宿主正常接口解决，不利用玩家输入例外、伪造委托或扩大观察权限。

## 12. 经济与生产

收入按完整周期计算：`E[实际交付资金] / E[完整采矿周期]`。区分武装矿车、超时空矿车、奴隶矿车的移动/采集/卸载/排队/中断机制。Storage 不能直接代表收入。

原始 `[General] BuildSpeed=.7, MultipleFactory=.8` 提供名义生产时间模型：`0.7 × Cost/1000 × 0.8^(n-1)` 模拟分钟。需校准阵营、类型、工厂类别、电力、最低步长等修正。名义产能不等于可持续产能。

`evaluate_factory_expansion` 返回新增产能、资金消耗、预计资金缺口、建设成本、持续需求与机会成本；`recommend_expansion_sites` 结合矿石、路线、竞争、矿区枯竭、防御成本与敌方经济影响。旧每 55 矿石成长阶段一矿车、每卸载点三矿车、两分钟储备等为旧启发式，不是原生规则。

资源转换统一解释：采矿→资金、生产→实体、维修→HP、出售→资金、生化反应炉乘员→电力。战略价值、储备政策与资金分配由 L1/L2 决定。

## 13. 实时预算、缓存与失效

| 等级 | 典型查询               | 执行要求                               |
|------|------------------------|----------------------------------------|
| Q0   | 武器/免疫/能力匹配     | 高频、近常数成本                       |
| Q1   | 附近目标、威胁投影     | 空间索引、局部更新                     |
| Q2   | 路径、选址、阵型       | 有界搜索、候选剪枝                     |
| Q3   | 局部交战、反事实       | 有界事件数、时域、递归                 |
| Q4   | 多场景、概率、复杂搜索 | 分批推进、低频、预算耗尽可返回部分结果 |

缓存键含 session、viewer、规则版本、模型版本、输入及依赖版本；授权相关结果还需关联授权 epoch。不要每 tick 清空全部缓存，也不能让旧结果无限有效。共享静态规则图、类型能力、通行索引、威胁索引和中间结果。结果保留 evaluated_at、依赖、完整性、有效性条件。

失效示例：乘员变化→有效武器；供电变化→防御网络；桥梁变化→通行；警犬移动→渗透路线；目标失去视野→目标操作；座位被占→运输；支援撤离→交战；规则变更→受影响模型；撤权→执行许可。关键动作提交前重新核验，不把缓存建议当作授权。

宿主硬预算优先，旧 navigation 的 4096 节点上限仅可作参考；实测后配置。模拟侧算法保持确定性，不依赖墙钟、网络、随机遍历顺序；记录节点/事件/SDK 调用/缓存命中/预算耗尽等指标。性能等效不是初期迁移门槛，但无界搜索与超宿主预算不可接受。

## 14. 旧源码迁移索引

路径相对于 `skylyn/projects/skylyn-vera20k/`。迁移知识和算法，不迁移旧混合权责；旧实现与测试需在新架构重新验收。

| 路径（legacy/vera20k/src/ 下）                                                                              | 提取重点                                                | 注意                                 |
|-------------------------------------------------------------------------------------------------------------|---------------------------------------------------------|--------------------------------------|
| rules/combat_capability.rs                                                                                  | UnitProfile、SeatUse、gunner_weapon、武器适配、海军武器 | 互斥效果和子单位固定折减不是最终模型 |
| rules/capabilities.rs、rules/unit_role.rs、rules/gunner_turrets.rs                                          | 能力发现、替代武器、原版 IFV 映射                       | 移除固定槽扫描；区分原版与 MOD       |
| rules/armor.rs、rules/warhead_type.rs、rules/projectile_type.rs、rules/combat_damage.rs                     | 装甲交互、弹头、弹体、全局修正                          | 默认值及完整公式需原生验证           |
| rules/ares_prism_forwarding.rs、rules/phobos_radiation.rs、rules/ares_infiltration.rs                       | 扩展机制解析                                            | 不混入原版默认语义                   |
| rules/gattling_type.rs、rules/mind_control_rules.rs、rules/missile_spawn.rs、rules/invulnerability_rules.rs | 阶段、控制、子单位、保护                                | 动态状态及实际效果                   |
| rules/building_extra_power.rs、rules/superweapon_targeting.rs、rules/superweapon_influence.rs               | 资源转换、超武目标与效果                                | 区分规则与宿主执行                   |
| sim/strategy/assist/combinations.rs、capability_receipt.rs、composition.rs                                  | 乘员价值、能力覆盖、编成匹配                            | 不把建议/预留当作已到位资源          |
| sim/strategy/assist/navigation.rs、capture_access.rs                                                        | 有界寻路、墙体清障、进入条件                            | 避免固定预算和乐观缺失值             |
| sim/control/placement.rs、spatial_field.rs                                                                  | 合法摆放、出口连通、空间场                              | 分离原生合法性与预测                 |
| sim/control/perception.rs、sim/strategy/assist/recon.rs                                                     | 合法记忆、侦察                                          | 不迁移全知回退；保留 seen_at         |
| sim/behavior/managed/spy_approach.rs                                                                        | 旧间谍等待行为                                          | 仅近邻风险启发式，需真正解释探测     |
| sim/strategy/assist/kite.rs、tactics.rs、escort.rs                                                          | 风筝、威胁、护卫                                        | 固定范围/紧迫度非通用机制            |
| sim/strategy/assist/ore.rs、investment.rs                                                                   | 矿区、资金、持续负载、扩厂                              | 固定比例/储备属于策略                |
| sim/strategy/assist/super_ops.rs                                                                            | 区域效果中心反向投影                                    | 实际效果区域和合法目标需验证         |

同目录列举的简写文件名沿用前一文件的目录。另参考 `docs/archive/autoplay/autoplay/docs/research/experiments.md` 的实验登记，以及 `docs/reference/AutoPlay_Architecture_Review.md` 的上游接口审计、迁移风险与 P0 探针。

## 15. 开发顺序与验收门槛

建议以可运行纵向切片推进，而不是等待所有 L0 模型完成后才接入 L3/L4。G0 与 G1 可并行；每阶段只开放已经验证的原生能力。

| Gate  | 交付物                                     | 通过标准                                                   |
|-------|--------------------------------------------|------------------------------------------------------------|
| G0 P0 | 合法观察、授权、宿主能力登记、原生探针框架 | Native Move 实测；可见性、拒绝、撤权、时间窗口、身份测试   |
| G1 P0 | 有效规则、动态能力、证据、查询基础         | 17 槽 IFV、SREF、未知字段、乘员、等级、MOD 变体测试        |
| G2 P0 | 空间、通行、情报、威胁、时间模型           | 合法局部路径、盲区、拓扑、过期情报、预算测试               |
| G3 P1 | 基础战斗与防御选址                         | 目标适配、直接伤害、友伤、保持/移动、合法选址              |
| G4 P1 | 运输、部署、充能、维修、渗透等特殊能力     | 对应 L4 探针通过后开放；动态能力与效果确认                 |
| G5 P1 | 局部交战推演、火力分配、概率接口           | 有界事件模拟、损失与时间预测、原生校准；未校准不报可靠概率 |
| G6 P1 | 跨实体承诺、容量资源、任务屏障、身份转换   | 运输、掩护、轮换、占领/回收；无权限或身份缺失时正确阻塞    |
| G7 P2 | MOD 泛化、海空、经济、超武扩展与性能       | 参数变更、未知机制、宿主差异、预算、完整场景回归           |

G7 的经济/海空/超武基础探针可提前做；表中顺序是建议，不是强制串行。先证明机制正确，再优化规模和策略表现。

### 15.1 四级测试

T0：规则解析、引用、默认值、规则合并。  
T1：纯模型、性质测试、候选排序、预算与缓存。  
T2：原生命令、观察、权限、状态转换。  
T3：完整任务、跨实体协作、预测误差与性能。

每项机制至少包含合法正例、不适用反例、运行失败、规则修改四类测试。固定宿主/规则版本、地图、种子、初始状态、授权、预算、成功条件；保留原始日志，禁止事后调整通过标准。

### 15.2 最低回归场景

| ID  | 场景                         | 必须通过                                      |
|-----|------------------------------|-----------------------------------------------|
| R01 | IFV 工程师/恐怖分子/伊文/GGI | 当前武器正确，空载不累加，死亡效果条件化      |
| R02 | 战斗要塞装卸                 | 并行乘员能力、容量与 FireInTransport 正确更新 |
| R03 | 光棱坦克散射                 | Weapon1/EliteWeapon1 发现，递归有界           |
| R04 | 巨炮选址                     | 最小射程、友伤、生产出口                      |
| R05 | 光棱塔/磁暴充能              | 支援与供电变化后有效能力失效                  |
| R06 | 武装直升机部署               | 状态与武器转换；未知 Toggle 不重发            |
| R07 | 辐射、心控、寄生             | 免疫正确；特殊效果不伪装成 DPS                |
| R08 | 间谍渗透                     | 等待/绕行/观察，合法探测模型                  |
| R09 | 小队区域进攻                 | 阵型、损失、时间、情报和目标定义              |
| R10 | 风筝与集火                   | 保持有利交战，考虑在途攻击                    |
| R11 | 桥梁与墙                     | 不同移动模式分别更新拓扑                      |
| R12 | 两栖运输/维修/护卫           | 资源承诺、装卸身份、支援持续                  |
| R13 | 工程师占领与 MCV 回收        | 资产保护、权限、后继身份；未确认不得接管      |
| R14 | 矿车/多工厂                  | 实际周期、资金缺口与名义产能区分              |
| R15 | 命令拒绝/超时                | 合法重试、不可逆动作不盲重发                  |
| R16 | 玩家接管/读取失败            | 阻止冲突命令，未知不扩张权限                  |
| R17 | 战争迷雾                     | 合法输入相同则隐藏变化不泄露                  |
| R18 | MOD 修改                     | 已支持参数自动更新，未知机制明确标记          |
| R19 | 预算耗尽/缓存失效            | 有界部分结果、依赖重验                        |
| R20 | 多任务调度                   | 在可用窗口下避免长期饥饿                      |

MOD 变体示例：改变 IFVMode、删除 OpenTopped、调整巨炮最小射程、增加心控免疫、改变充能规则、禁用 MCV 回收、增加未知武器机制。已支持语义应自动响应参数变化；全新语义仍需新增解释器和宿主能力，不能宣称任意 MOD 自动兼容。

概率模型用独立原生测试集校准，报告样本数、任务定义、预测区间、实际成功率、损失/时间误差；可使用可靠性图、Brier score 等指标。抽样置信区间不包含模型偏差或未知敌情。

## 16. 开发任务的完成定义与剩余阻塞

每个新增顾问或机制合入前必须回答：

- 输入事实从何处来？是否合法、有效、可读？
- 哪些是规则事实，哪些是模型假设？缺失如何表示？
- 动态能力、目标适配、依赖、风险、时序是否正确？
- 结果是否包含候选、证据、未知项、失效条件、预算状态？
- L3 如何使用结果，L2 如何持有必要承诺，L4 如何验证行动？
- 是否有正反例、失败恢复、MOD 变体、宿主版本与测试记录？
- 尚未验证的能力是否保持禁用或明确降级？

\*\*当前阻塞：\*\*真实宿主的合法观察/伪装、完整有效规则读取、原生伤害与特殊效果精确公式、充能与支援语义、乘员/部署观察、Bot MCV 回收权限及后继身份、完整回执、路径/弹体可读性、原生交战校准与性能测量。附件的旧审计是静态依据，不能替代当前版本实验。

\*\*可立即开始：\*\*G0 探针、G1 规则与能力解释、G2 基础空间与威胁模型、统一顾问契约、纯模型测试，以及三个纵向用例的夹具和接口设计。

\*\*最终验收目标：\*\*L0 能从真实规则与合法战场事实给出可追溯、条件化、可失效的建议；L3 能自主选择、维持或改变局部方法；L2 能保证共享目标和资源承诺；L4 能在授权与宿主约束内将方法变成真实行动，并以观察到的效果而非命令提交判定任务完成。
