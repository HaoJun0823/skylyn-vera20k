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

## 本轮新增的部分迁移

| 旧路径 | 新位置 | 状态 |
|---|---|---|
| `assist/frontier.rs` | `src/ra2/l0/frontier.rs` | 已迁移多基地远程 Yard 选择、已知矿区验证、本地 Refinery 排序、建设优先级与资金门槛；Continuation 39 增加与 `site_risk` 风险内核的组合入口。`Observation`/`Census` 适配、规则建筑计数、实际生产队列接入仍未迁移。 |
| `assist/site_risk.rs` | `src/ra2/l0/site_risk.rs` | Continuation 39 迁移纯风险几何/压力策略；Continuation 40 增加 footprint margin、线段穿越 mind-control 方框、工程师路线风险评分、固定建筑捕获阻挡者与移动火力阻挡者筛选；Continuation 41 增加可用支援兵力的 Census 字段投影规则，并将直接火力射程与 mind-control 射程拆分；Continuation 42 迁移固定威胁安全线段、仅向外撤离例外、移动火力圆形线段检测，以及按固定/移动/控制威胁拆分的 prospective specialist leg 安全判断；Continuation 43 增加规则归一化武器/弹头事实、有效地面射程、最小射程独立门槛、Spawner 实际弹头替代解析，以及 Gunner 当前驻军武器优先的输入契约；Continuation 44 增加 `YardSurvey::read` 的可见事实纯策略构建、maker 路线危险包络、敌方工程师软压力、断电危险炮台的未来定居约束，以及 Frontier 的 `recommend_with_survey` 接口。原生 `RuleSet`/`Observation` 到归一化事实的适配、实际 Gunner occupant/GetWeapon 读取、`Census::available` 完整计算、完整 `YardSurvey` 构造及 `review_makers` 持续复核尚未迁移。不得标记为完整迁移。 |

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

- 完成 Frontier 的 Observation/Census 与规则建筑计数适配，接入远程基地生产队列；继续迁移 Site Risk 剩余的武器能力解释、footprint、捕获阻挡者、工程师路线风险与 maker 持续复核。

1. 本地先编译 alpha01 原生 Rust 测试，修复任何类型/语法问题。固定 SDK 与引擎，构建/加载 Copilot，验证选择、组范围、重复 render、移动到达、取消、拒绝、失去权限。
2. 补合法观察适配器与 typed rule facts，移植更多旧 L0 的纯计算；使用真实规则对比旧 `WeaponMatch`、动态角色权重、特殊机制。不创建第二套完整 INI 引擎。
3. 逐条迁经济/生产和基础战斗，不要求与旧版本同等性能；保留原机制与测试。逐步替换当前 `Goal::Reach` 之外的领域 Task，不能让 L2 吞掉 Actor 的具体局部规划。
4. 迁运输与 MCV 场景：同一根承诺跨占领、打包、返回，比较使用原有 Operation/AssetRecovery 与新统一契约。需要先完成宿主打包、前驱身份、可见性和命令窗口的 P0 验证。
5. 验证 Bot 宿主与确定性/公平投影，最后恢复完整自主托管；然后再以 Minecraft 反证通用核心。

`docs/legacy/vera20k-autoplay/design/AutoPlay_Architecture_Review.md` 是 Astra 的详细审查报告，保留作为验证依据。其中已知 WASM 静态反例、未实测项目、原生基准限制仍适用。Alpha 01 没有修复或重新验证这些上游问题。

## 不按文件数伪造迁移百分比

472 个原始文件的迁出表示迁移资料已在独立工程旁集中保存，**不表示 472 个文件已脱离引擎依赖**。当前只有 `src/` 的新代码和被移植的纯算法参与独立 crate；可选 guest 另行编译。完整的 7 万余行 AssistBrain 尚未完成移植。

- Continuation 45 adds a pure `maker_review` decision kernel for the legacy `review_makers` lifecycle: unsafe appointment invalidation, 600-tick blocked-site memory, tracked-task/order/attachment cancellation decisions, 60-tick diagnostic retry, safe-next/native destination preservation, and deterministic outward escape candidate selection. The host-side AssistBrain state mutation and Outbox application are still pending.

- Continuation 46 connects `maker_review` to the RA2 Controller: controller-owned 600-tick blocked expansion-site memory and per-maker retry deadlines, review snapshot/authority gates, cancellation and pausing of active deployment tasks, and blocked-site filtering in expansion candidate selection. Native destination/order replacement and Outbox attachment cleanup remain host-adapter work.

- Continuation 47 extends MCV review into task ownership: cancelling all open Forces `Goal::Reach` tasks for the reviewed maker (plus its Deployment record) and applying a policy-selected safe escape as a fresh L1 `Goal::Reach` task only through an adapter-supplied native cell map. Stop/native order replacement remains host-adapter work.

- Continuation 48 fixes MCV review during an unresolved native Deploy attempt: the Controller now retains the Deployment and its source task lease until a matching receipt settles. A confirmed conversion is still accepted and committed; a confirmed NoEffect pauses and retires the invalidated deployment rather than restarting travel. This avoids discarding an in-flight side effect merely because a safety review invalidated the travel appointment.

- Continuation 49 closes the reviewed-deployment cleanup path: `Deployment::retire_after_review` now permits removal only after a terminal receipt state (`Paused` after NoEffect or `Completed` after a confirmed conversion). Controller retires the record after preserving the successor yard commitment, preventing a completed-but-stale Deployment entry from lingering.

- Continuation 50 adds a frame-bound `YardObservationFrame` and `YardSurvey::read_current`: stale snapshots and invalid footprints fail closed; the maker's own identity and duplicate enemy identities are excluded before building the pure survey. This is an adapter contract, not a native SDK implementation—the host must still populate the frame from current visible enemies, rule-derived reach and current Census eligibility.

- Continuation 51 strengthens Census support projection with native entity identity. `YardSurvey::read_current` now excludes the maker from support candidates and deduplicates support units by identity as well as deduplicating visible enemies. This prevents duplicate Census entries from artificially satisfying the local escort quota; the adapter must still compute `available`, health, slot and aircraft facts from the real Census.

- Continuation 52 hardens the Site Risk observation boundary: support health is constrained to the physical 0–1000 permille range (and eligibility remains >=600), and `read_current` rejects negative rule-derived fire/control reach or impossible support health instead of allowing malformed adapter facts to silently alter safety decisions.

- Continuation 53 hardens same-frame Site Risk identity normalization: exact repeated records for one native enemy/support identity collapse once, while conflicting records for the same identity (different position or facts) reject the entire snapshot. This avoids first-record-wins behavior masking a threat or inflating defender counts.

- Continuation 54 migrates the pure core of Legacy `siege_counter`: ceil-rounded maximum range, target-specific warhead eligibility, spawner-to-missile-family resolution, minimum-range viability, anti-ground projectile gating and Gunner exclusion. Native RuleSet/Warhead/Projectile/Spawns lookup remains an adapter responsibility; no retail weapon names are hard-coded.

- Continuation 55 connects the migrated `siege_counter::valid_ground_reach` kernel to `site_risk::FireEnvelope`: the adapter can now resolve target-specific weapon projections into the exact ground-fire reach consumed by `YardSurvey`, including settlement-gun envelopes. This is still a projection bridge; native RuleSet/armor/weapon lookup must populate the projections from the live rules.

- Continuation 56 restores the Legacy Gunner exception as an explicit path: type-level weapon slots remain excluded, while `occupant_ground_reach` evaluates only the currently observed occupant weapon through the same AG/warhead/damage/minimum-range gates. `FireEnvelope::resolve_gunner_occupant_weapon` connects that result to Site Risk; absent occupant evidence yields zero reach.

- Continuation 57 migrates Legacy `dangerous_battery` / `battery_reach` as separate semantics: a building is dangerous when `IsBaseDefense` is set OR a Mind Control reach is present; its future-settlement envelope is `max(generic AG ground reach, mind-control reach)`. This envelope is kept distinct from target-armour-specific immediate fire reach and is retained for temporarily unpowered buildings.

- Continuation 58 adds Mind Control reach as a separate rule projection and an explicit Site Risk control-envelope resolver, preserving Legacy `Option` semantics including `Some(0)`. Adds a source-tree triage of all 56 Legacy Assist module declarations; triage is not a completion claim.

- Continuation 59 removes a manual wiring gap in battery assessment: `BatteryRulesProjection::from_weapons` derives the Legacy `Option`-valued Mind Control reach from the same object weapon slots, and `YardEnemyFacts::resolve_battery_weapons` consumes that projection to populate both dangerous-battery classification and long-term settlement reach. This keeps zero-range Mind Control presence distinct from no Mind Control weapon.

- Continuation 60 adds `l0/defense.rs`, migrating the rule-driven `armament`, armed defensive-ring inventory, and the urgent anti-air selection branch from Legacy `assist/build.rs`. It reads AA/AG from projectile facts (including the Legacy no-projectile AG default), excludes `NeverUse`, excludes construction yards from the ring, applies the one-in-three AA mix, the two-refinery preventive cover rule, and dual-purpose/cost candidate ordering. Native candidate legality, ownership, enemy-air census and producer resolution remain host-adapter inputs.

- Continuation 61 adds `l0/special_buildings.rs`, migrating the Legacy `build.rs` rule-flag selectors for repair depots, ore purifiers, industrial plants, cloning vats, robot-control centres, SpySat uplinks, their standing-plus-ready counts, and the preferred/fallback harvester selector. It preserves `class_types` ownership/CanBuild!=No gates for ordinary selectors, the first-match order for repair buildings, cheapest-cost/type-ID tie breaks for purifier/plant/cloning/robot centre, `PowersUnit` powered-unit ownership validation, SpySat's distinct all-building-array + exact CanBuild::Yes + producer gate, and Legacy's harvester preference fallback.

- Continuation 62 extends `l0/defense.rs` from the isolated anti-air branch to the ordered Legacy `defense_building` policy: urgent/preventive AA, country-exclusive fortification outside the side-wide `BaseDefenses` list, then general ground-capable ring defense. The API deliberately accepts separate side-list and owned class-type candidate slices to preserve the Legacy enumeration distinction. It also moves `foundation_reserve` and `harvester_reserve` into `l0/economy.rs`, preserving urgent/normal reserve multipliers, saturation, first eligible gatherer/producer selection, and the served-demand zero reserve.

- Continuation 63 adds `l0/build_policy.rs`: pure admission for the independent Building/Defense queues (including in-progress, queued, ready and already-proposed work), the operational-economy gate at the start of Legacy `income_investment`, and the `earns_its_keep` harvester-reserve exemptions for purifier/industrial/cloning and power/refinery/weapons/radar/tech core structures.

- Continuation 64 expands `l0/build_policy.rs` with an income-investment candidate selector for the Legacy `income_investment`/`capital_candidate` order: candidate-specific readiness/ownership/producer/tech gates, screen-gated refinery and first-harvester fallback, low-income vehicle-floor reservation, capital payback and two-income-rate horizon, stable benefit-per-total-cost ranking, and active reservation continuity across a required power prerequisite. Busy production lines preserve the chosen investment intention so the existing income bank can hold funds instead of silently dropping the plan.

- Continuation 65 performs a broader `assist/build.rs` strategy/facility migration. New `l0/strategic_buildings.rs` covers strategic power classification, strike/support grants, damaging-base classification, missing-power set differences, first-strike/additional strategic-facility ranking, replacement-production capacity and two-strip budget admission. New `l0/facility_policy.rs` covers aircraft-line factory discovery, naval-yard legality/coastal admission, special-structure census (including ready structures), base-defense presence and country-exclusive building tokens. These are pure host-fact projections; live RuleSet/Observation enumeration and command submission remain native-adapter responsibilities.
