# SkyLyn Migration II --- M01 源码级审计

## 结论与证据等级

本轮不修改任何 Rust
源码。交付的是可追溯的初步行为审计，不是完整行为等价证明。 归档
/mnt/data/skylyn-vera20k-full-20261218-071736.zip 的
legacy/source-manifest.json 声明
cd3087b954f2bd07f415af6eff7e91a181e0ca73。 588 项中 164
原始字节一致，424 项将 LF 转回 CRLF
后全部匹配。归档清单内部一致性通过；未独立取得远端 Git
tree，不能证明清单自身来源。 公开引擎主页可访问，指定 autoplay 与 SDK
历史提交页面未获取。旧上传引擎归档仅作辅助 ABI
参考，不代表实际测试引擎。 R12 对照使用此前交付的
skylyn-round12-integrated-source.zip，不是已证明与实测 WASM
一致的本地修复源码。 66 个 assist 文件共 70287 行；词法索引 8557
项（含测试、注释匹配、重复调用；非 AST、非完整调用图）。 25
项人工行为族初审；其余函数级语义仍待审查。所有状态为源码判断，不是实机验证。

## 基准

Arena.mmx / seed 20414 / America / Hard / 200000 ticks。 原版 run.json
声明 commit cd3087b954，per_frame=512，9胜1崩溃；R12 0胜10负。 R12
run.json 记录 103 处 call_indirect table index 兼容补丁，运行 WASM hash
173296418fab0d7d9be1cddba25071bc77759ac8285e0031e079b80401d4ded2。
两种入口初始状态、调度、引擎构建及规则哈希尚未统一。v4 的 own/enemy
存活数量不能与 R12 built 累计数量比较。 必须确认
AUTOPLAY_HONEST：mod.rs:1318--1338 明确存在非 honest 全知 census
分支；不能将其移植至合法观察模式，也不能假定原基准使用 honest。

## 参考执行链

以下行号相对于最新上传归档的 legacy/vera20k/： -
src/bin/autoplay-match.rs:908 调用 brain.think。 -
src/sim/strategy/assist/mod.rs:404 AssistBrain 持久状态；1293--1458
census、反馈、任务协调、战略与预算。 - 同文件
1674--1725：域开关、扩张、建筑、扣除当帧承诺、多生产线、剩余资金维修。 -
1728--1854：特殊任务、资产、防守、微操、推进、侦察、采矿、运输。 -
1860--1952：同帧仲裁、安全审查、原生交付保护、能力域、后备攻击。 -
1968--2005：最终提案对账、未提交任务副作用清理。 -
src/sim/control/brain.rs:44 Outbox；rank 数值越小优先级越高；同 actor
最强请求、来源、联合攻击约束。 - src/sim/control/intent.rs:36 Intent；与
Order、Command 区分；请求不是效果。 - src/sim/control/board.rs:1087
联合攻击准入；1240 admit；1327 admit_receipt。 -
src/sim/control/observation.rs:1388 own_entities；2144
visible_enemy_entities；3243 engage。 M01-pass-order.csv 是直接 self
参数调用的源码顺序索引，不包括全部嵌套调用及条件语义。

## 五层归属

冻结规范 skylyn/ARCHITECTURE.md §§3--8。原版内部 L 编号不能机械照搬。 L0
解释规则、能力、空间、战力、可见信息；不得创建任务。 L1
决定战略目标、生产方案、风险取舍；L2
保留任务、资金、生产类别、编队与反馈。 L3 单 actor
任务内目标与局部协作；L4 机制执行、合法准入、提交与真实效果区分。
保留原版 Outbox
的优先级、原生反馈、临时行为恢复、同帧资金承诺与最终提案对账。
不得将旧原生 Board 的所有职责机械映射到 SkyLyn
L2，也不得将有状态战略函数放入 L0 后丢弃调用闭环。

## 行为迁移清单

### B01 完整己方 census 与合法敌情

-   参考：`legacy/vera20k/src/sim/strategy/assist/mod.rs:1293`
-   职责：L0/L2；状态：census, perception, income
-   原生依赖：Observation, visible_enemy_entities（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`host.rs survey`；部分接入
-   验收：同帧对象/身份/可见性逐字段比较

### B02 建筑预检、就绪产品选址与清障

-   参考：`legacy/vera20k/src/sim/strategy/assist/build.rs:234`
-   职责：L1/L2/L4；状态：site_jobs, site_preflight_after,
    site_exit_page
-   原生依赖：QueueProduction, PlaceBuilding, native
    placement（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime.rs construction`；部分接入
-   验收：第二矿场完成；拒绝/无空间/迟到反馈不重复付费

### B03 多生产线与资金承诺

-   参考：`legacy/vera20k/src/sim/strategy/assist/composition.rs:182`
-   职责：L1/L2/L4；状态：remaining budget, line commitments
-   原生依赖：QueueProduction, TakeProduct, category（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`runtime/service.rs`；部分接入
-   验收：同帧各线支出、保留资金、领取及交付对照

### B04 矿量与运输距离驱动经济

-   参考：`legacy/vera20k/src/sim/strategy/assist/ore.rs:75`
-   职责：L0/L1；状态：ore patches, stock, targets
-   原生依赖：known ore, income, refinery capacity（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`l0/ore.rs; runtime.rs`；部分接入
-   验收：枯竭/远矿/多矿车对照

### B05 矿车采集、遇袭与恢复

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders/mining.rs:237`
-   职责：L2/L3/L4；状态：journey, raid, standby
-   原生依赖：Harvest, destination, native mission（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`runtime/service.rs`；部分接入
-   验收：采矿进展、避险、恢复采集

### B06 扩张与基地车部署

-   参考：`legacy/vera20k/src/sim/strategy/assist/expand.rs:148`
-   职责：L1/L2/L3/L4；状态：yard_commit, maker attempts, plot
-   原生依赖：Deploy, placement, move（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime.rs`；部分接入
-   验收：第二基地、远矿、部署失败重试

### B07 投资资金预约

-   参考：`legacy/vera20k/src/sim/strategy/assist/economy.rs:199`
-   职责：L1/L2；状态：income/research/quality banks
-   原生依赖：earned, spent, native queue（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime.rs; l0/finance.rs`；待核对
-   验收：预约期限、紧急打断、付费队列保留

### B08 战斗微操主动目标

-   参考：`legacy/vera20k/src/sim/strategy/assist/micro.rs:77`
-   职责：L3/L4；状态：target, firing, native mission
-   原生依赖：Engage, Attack, Move（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime/front.rs`；部分接入
-   验收：不同目标可攻击性、实际攻击及连续射击

### B09 风筝与规避

-   参考：`legacy/vera20k/src/sim/strategy/assist/kite.rs:208`
-   职责：L3/L4；状态：reload, exposure, escape
-   原生依赖：Move, weapon range, readiness（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/front/rotation.rs`；部分接入
-   验收：射击后移动、不打断可用射击

### B10 任务恢复与原生进展

-   参考：`legacy/vera20k/src/sim/strategy/assist/mission.rs:415`
-   职责：L2/L3/L4；状态：tracked primary, temporary intent
-   原生依赖：native destination, mission, receipt（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`core/coordination.rs; runtime/front.rs`；部分接入
-   验收：临时避险后恢复原目标；停滞可重试

### B11 战役与战略板

-   参考：`legacy/vera20k/src/sim/strategy/assist/campaign.rs:152`
-   职责：L1/L2；状态：phase, route, wanted, preparation
-   原生依赖：visible contacts, readiness（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/front/strategic.rs`；部分接入
-   验收：同输入阶段切换、战役准备及紧急中断

### B12 编队、集火、火力支援

-   参考：`legacy/vera20k/src/sim/strategy/assist/advance/fire_support.rs:185`
-   职责：L2/L3/L4；状态：screen, support post, target
-   原生依赖：Attack, Move, reach（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime/front/force.rs`；部分接入
-   验收：前排与支援保持距离、联合效果

### B13 工程师占领与护送

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:175`
-   职责：L1/L2/L3/L4；状态：capture reservations, escort, receipts
-   原生依赖：Capture, ownership, route（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：占领完成以所有权变化确认

### B14 海军与跨水域

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:5951`
-   职责：L1/L2/L3/L4；状态：naval demand, landing, water connectivity
-   原生依赖：Naval queue, Attack, transport（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：舰队生产、海域连通、登陆

### B15 空军与防空

-   参考：`legacy/vera20k/src/sim/strategy/assist/siege_counter.rs:820`
-   职责：L1/L2/L3/L4；状态：air work, ammo, AA corridor
-   原生依赖：Aircraft queue, Attack, rearm（机制名，不保证 SDK wrapper
    存在）
-   R12
    对照：`host/counter.rs; runtime/specialists.rs`；部分识别/执行未接通
-   验收：出击、补弹、避开防空

### B16 超级武器与组合

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:6417`
-   职责：L1/L2/L3/L4；状态：chrono_trip, muster, hazard
-   原生依赖：LaunchSuperWeapon, charge, target（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：充能、合法目标、多阶段效果、撤权

### B17 运输与乘员

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:5915`
-   职责：L2/L3/L4；状态：passenger leases, carrier, destination
-   原生依赖：Enter, Unload, capacity（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：装载/卸载/失败释放

### B18 奴隶矿场部署与迁移

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:3577`
-   职责：L1/L2/L3/L4；状态：ore, deployment, relocation
-   原生依赖：Deploy, Undeploy, Move（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime.rs; l0/opening.rs`；部分识别/执行未接通
-   验收：枯竭迁移后恢复收入

### B19 建筑修理与单位维修

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:4362`
-   职责：L2/L3/L4；状态：repairing, repaired, budget
-   原生依赖：repair toggle, Enter, HP（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：不重复切换；观察HP恢复

### B20 同帧仲裁及安全过滤

-   参考：`legacy/vera20k/src/sim/strategy/assist/mod.rs:842`
-   职责：L2/L3/L4；状态：Outbox rank, proposal ownership, fallback
-   原生依赖：admission receipt, native effect（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`core/gateway.rs; runtime.rs`；部分接入
-   验收：同一actor竞争、被否决提案不污染状态

### B21 工厂交付与主工厂切换

-   参考：`legacy/vera20k/src/sim/strategy/assist/regional_production.rs:207`
-   职责：L2/L4；状态：delivery tether, primary selection
-   原生依赖：factory product, primary, native mission（机制名，不保证
    SDK wrapper 存在）
-   R12 对照：`runtime/service.rs`；待核对
-   验收：交付未脱离工厂不接管；仅新队列切换

### B22 侦察与记忆

-   参考：`legacy/vera20k/src/sim/strategy/assist/recon.rs:489`
-   职责：L1/L2/L3；状态：sightings, sectors, progress
-   原生依赖：visible cells, coordinate memory（机制名，不保证 SDK
    wrapper 存在）
-   R12 对照：`runtime/front/strategic.rs`；部分接入
-   验收：失去可见性后仅保留坐标，不攻击隐藏句柄

### B23 防御建筑与墙

-   参考：`legacy/vera20k/src/sim/strategy/assist/walls.rs:570`
-   职责：L1/L2/L4；状态：ring, wall job, site
-   原生依赖：Defense queue, placement（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`runtime/specialists.rs`；执行未接通
-   验收：独立类别生产与合法选址

### B24 资产回收与出售

-   参考：`legacy/vera20k/src/sim/strategy/assist/mod.rs:1849`
-   职责：L1/L2/L4；状态：asset recovery, sale gate
-   原生依赖：SellBuilding, CanSell（机制名，不保证 SDK wrapper 存在）
-   R12 对照：`runtime/specialists.rs`；待核对
-   验收：保护公共科技、合法出售、资金效果

### B25 原生托管微操

-   参考：`legacy/vera20k/src/sim/strategy/assist/orders.rs:4658`
-   职责：L2/L3/L4；状态：attachments, native routine
-   原生依赖：AttachRoutine, DetachRoutine（机制名，不保证 SDK wrapper
    存在）
-   R12 对照：`host.rs`；待核对
-   验收：托管互斥、撤权、原生状态反馈

## 原生命令与接口核对

Intent
的八类请求：QueueProduction、CancelProduction、SuspendProduction、TakeProduct、PlaceBuilding、SellBuilding、UndeployBuilding、LaunchSuperWeapon。Order
由 actor + Goal 表达；Outbox 还承载直接
Command、Attachment、primary_for_queue、blocked、backup_attacks、attack_cohorts。
旧引擎 RFC 仅提供 ABI 候选：CaptureBuilding 17、PlantC4
18、ForceAttackCell 21、Enter 25、Harvest 26、TakeProduct 27；生产类别
Building/Defense/Infantry/Vehicle/Naval/Aircraft。未核验固定 SDK
源码，不得直接据此编写 wrapper。 M02
需建立逐项签名、合法观察条件、参数、拒绝、效果、预算与缺失能力表；不得把命令编号当作可执行证明。

## M02 门禁

1.  本地 git archive 精确提交，验证归档清单与真实 Git tree；获取实际 R12
    diff、引擎 HEAD、SDK pin。
2.  原版同引擎同配置重跑
    honest/默认模式并记录差异；统一初始状态，记录每次 think 调度。
3.  建立原生 reference adapter 与 shadow
    trace：输入、状态、候选、仲裁赢家、最终
    Outbox、准入、实际效果；不得让 shadow 提交命令。
4.  先复现美国对美国，再扩展十国。M03
    之前需证明原生入口可编译、行为记录可复现。
5.  保留冻结架构；不承诺八轮必然结束，任何未通过门禁的阶段不得标记完成。

## 本轮限制

没有编译、运行新对局或修改
AI。词法索引不覆盖宏展开、动态分派、跨模块完整依赖、全部状态转移或 SDK
实际可用性。25 行行为矩阵是初审，不是 66 文件的完整语义审计。未取得实测
R12 修复源码及指定 SDK，不能关闭 M01 全量审计门禁。
