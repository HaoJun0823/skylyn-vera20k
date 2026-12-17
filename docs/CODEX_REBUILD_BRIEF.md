# SkyLyn 主线重构工程执行任务书

## 1. 授权与目标

直接在用户指定的 SkyLyn 主线工作树开展编码。用户已经批准架构级重构，无需再次确认路线。第一产品是 VERA20K WASM Bot AI；Copilot 后续复用核心，仅映射五键意图与授权。以 AutoPlay v4 成熟实战行为为最低目标，最终通过新架构提升战斗力。不得以新增文件、函数、测试或开发轮数代替实际功能交付。

## 2. 输入与优先级

-   `skylyn-vera20k.zip`：最新且唯一的工作树基线，优先于 C92 和 Bootstrap。
-   `deep-research-report (2).md`：正式工程实施规范，完整阅读，特别是 WP-A--R、宿主能力矩阵和验收标准。
-   `vera20k-autoplay-v4-cd3087b954.zip`：行为、算法及反馈基线，commit cd3087b954f2bd07f415af6eff7e91a181e0ca73。
-   `vera20k-main.zip`：当前宿主实现，核实 ABI、权限、事件及命令语义；快照 commit 待确认。
-   `wasm-sdk-83628381d659f7b490ebba450504f7770864b642.zip` 与 `wasm-sdk-main.zip`：SDK 对照；研究报告称 Rust 源码一致，编码前核实。
-   `ini.zip`：规则证据与测试夹具，不取代宿主有效规则。
-   `SkyLyn_L0_L3_L4_Development_Spec_v1.0 (1).md`：架构硬约束。
-   `skylyn.zip`、`SkyLyn-C92-Source.zip`：历史参考；不要覆盖最新工作树。
-   `SkyLyn-WASM-Bot-Bootstrap.zip`：可选反例，不作为继承基线。

先检查 git status、当前分支、HEAD、未提交和未跟踪文件。此前检查显示压缩包分支为 master 且有大量未提交成果；用户指定 main 为目标主线，不能假设两者已同步。保留所有工作树成果，必要时建立本地安全快照并核实分支映射。禁止 reset --hard、clean、覆盖用户修改或未经授权远程推送。不要将整套历史归档或游戏资源重复纳入新提交。

## 3. 不可破坏的架构

Independent minds, shared purpose.

-   L0 Interpret：共享领域计算内核，规则、动态能力、效果、空间、通行、情报、威胁、时间、依赖、经济、交战、不确定性。不持有战略目标或任务，不下令。
-   L1 Intent：战略目标、优先级、发展方向、经济及战役意图。
-   L2 Coordinate：Task、Operation、资源容量、承诺、屏障、生命周期与恢复的唯一所有者。不决定每个单位具体战术动作。
-   L3 Actor：每个可控实体独立选择局部方法、目标、位置、保持、撤退及支援需求。Group 不是聚合 Actor。
-   L4 Gateway：唯一原生命令出口，检查授权、归属、生命周期、窗口及预算，记录尝试和回执。
-   Runtime：只组织观察、规则、反馈、调度与各层调用，不成为新的混合职责 Brain。

数据流：合法 HostSnapshot → 反馈对账 → L0 更新 → L1 意图 → L2 任务与承诺 → L3 自主提案 → L4 准入与执行 → 原生效果 → 下一次观察。L0 为各层共享查询服务，不是只能顺序调用的流水线阶段。

保留 core 与 RA2 领域分离；不机械拆成五个 crate。Bot 与 Copilot 共用策略核心。禁止第二套 Opening Policy/Writer；将开局吸收为 L1 意图及正常建设任务。不要把 SDK 示例复制为另一套 AI。

## 4. v4 行为迁移要求

阅读 AssistBrain::think、Observation、Outbox、ControlBoard 及真实调用链。原版 pass 顺序经 replay 调优，必须保存其行为语义，而不是仅搬运纯函数。

建立行为不变量并用测试锁定： - 紧急避险优先于普通推进；有利交战不被低价值移动打断。 - 专家单位、运输、占领及联合任务的承诺不得被普通进攻抢占。 - 采矿避险后恢复经济任务；撤退、维修后恢复原任务或重新分配。 - 观察反馈先于新决策；安全审查在最终提交前重新执行。 - 火力、风险、友伤及在途效果变化后重新评价。 - 无进展才触发脱困，局部重规划不能无限重置期限。 - 不可逆动作结果未知时不盲目重发。 - fallback 只恢复已评估且仍合法的候选。 - 占领、生产、资产转换须以真实效果确认，不把提交当成功。

以旧行为和真实效果作为迁移矩阵单位，注明 v4 源码路径、新调用者、层归属、宿主能力及验收。禁止将 legacy 文件存在或 fixture 通过当作迁移完成。

## 5. 第一大型集成交付：WP-A 至 WP-F

在同一工程范围内贯通以下子系统，不拆成大量只增加抽象的交付。

### Runtime 与合法世界模型

完整 house-wide snapshot、分页完整性、实体代次、合法情报记忆、规则缓存、事件日志、dirty-set、确定性调度。不可见不等于死亡；分页未完成不等于缺失。优先保证命令反馈及危险响应预算。所有查询有界。

### L0 有效规则与能力

统一解析宿主 merged rules、武器、弹体、弹头、装甲、建筑、科技、生产、特殊效果及 MOD 参数。保留证据与未知语义。覆盖 WeaponN/EliteWeaponN、17 槽 IFV、SREF、部署、等级、乘员、OpenTopped。特殊效果不能无依据折算 DPS。复用 C92 已有算法，消除重复解释。

### L4 生命周期

重构 Gateway：Proposed / Denied / Deferred / Admitted / SubmitRejected / Sent / NativeAccepted / NativeRefused / EffectObserved / TimedOutUnknown。区分即时提交、原生接受、实际效果和 Task 成功。修复失败尝试永久去重问题。按幂等、持续意图、状态切换、不可逆动作分类重试。无 token 时使用本地 AttemptId、串行化歧义动作及状态差分，不伪造因果。

### 经济、建设与生产

迁入 v4 income、ore、investment、build、composition、regional production 的实际行为。完整采矿周期、收入反馈、资金储备与承诺、动态矿车、科技推进、建设选址、持续补兵、反制生产、扩产、扩张及经济恢复。生产模型忠实表达宿主共享 lane 或独立实例语义，不能虚构每工厂队列。

### 战斗与基础战略

迁入 tactics、kite、micro、safety、combat_feedback、protect_base、advance 等关键反馈。每个 Actor 比较保持、攻击、移动、侧移、风筝、撤退等方法；考虑武器适配、冷却、射程、风险、任务约束和切换成本。集火分配由 L2 管理承诺，Actor 自选局部实现。保留战斗反馈到反制生产的闭环。不得以简单 AttackMove 冒充 v4 微操。

### 接线验收

必须有真实 Bot adapter 调用完整 Runtime，经济、建设和战斗使用同一 L2/L3/L4，且没有独立策略 Writer。第一交付必须能进行持续完整对局；如仍有阻塞，明确列出，不宣称通过。

## 6. 后续完整迁移及增强

按依赖关系推进 WP-G--R，而非逐文件移植： - 战略板、战役、侦察、区域控制、防御塔选址。 - 联合行动、容量资源、支援、维修、运输、动态乘员。 - 工程师占领、MCV 回收、资产保护及身份连续性。 - 海空军、出击返航、反潜、停机位及护航。 - 间谍渗透、专家单位、部署、心控、辐射、寄生、牵引、超武及多阶段操作。 - 高级交战推演、动态反制、经济预测、投资 ROI、MOD 泛化、性能优化。

三个重点顾问必须接入生产运行链：防御塔选址、间谍渗透、小队区域交战。没有校准证据不输出可靠成功概率。

## 7. 宿主能力不足：先实现，不等待上游

以下来自研究报告的静态审计，必须对当前源码重新核实。不要把已有属性误报为缺失，不要擅自修改引擎来掩盖 SkyLyn 问题。

  -----------------------------------------------------------------------------------------------------------------------------------------
  候选缺口                                 当前实现及限制
  ---------------------------------------- ------------------------------------------------------------------------------------------------
  Target-specific effective combat query   用 merged rules、己方动态属性、WeaponReady、CanFireAtTarget 建立有证据的近似；未知效果保守处理

  Native path query                        有界 A\*、合法 Passable、移动反馈；不泄露隐藏障碍

  Production instance facts                按真实共享生产类别保守调度；未证实的多工厂语义不冒充完整

  Order correlation                        本地 AttemptId、事件、状态差分；歧义不可逆命令串行

  Entity transformation lineage            无强关联证据则暂停，不接管最近同类单位

  Visible projectile facts                 合法位置与轨迹保守估算；不声称精确在途伤害

  Resolved rule facts                      明确默认值证据，未知不填零

  Snapshot consistency                     同 callback 关键分页、tick/revision 与 completeness

  Special-state relations                  已支持状态与合法观察；无法确认的效果标 Unknown

  Placement/exit diagnostics               现有 Placeable + 自建 footprint/交通模型
  -----------------------------------------------------------------------------------------------------------------------------------------

Chronosphere 两阶段、spy、repair/garrison、captured-yard repack、air dock、native routine 权限等先做最小原生探针。SDK Action 与 House::order 权限不同，禁止假设普通 Bot 可调用 simulation 特权动作。已有 fog、SeatHouse、ControlDomains、Ore、WeaponReady、Placeable、Passengers、OrderRefused 等优先复用。

每个阻塞登记引擎/ABI/SDK 路径、影响、证据、临时降级及建议 PR。用户负责上游协作；当前任务不等待 PR，不提交未经授权的上游修改。

## 8. 编译、测试与实战验收

如果 Codex 环境有工具链，直接运行根 crate tests、Bot wasm32 构建、格式与静态检查，并修复引入的问题。实际命令以仓库 Cargo 配置和宿主文档为准，不猜测 sim-bench 参数。若缺依赖、游戏资产或引擎，记录具体错误及用户可执行命令，继续可验证的编码。

分层记录 Static / Unit / Contract / Native probe / Scenario / Match，不混淆通过状态。保留原始日志。使用固定地图、规则 hash、阵营、国家、种子、初始资源、引擎与 SDK revision。比较原始 v4 和同等合法观察条件下的 v4；禁止 omniscient fallback。测试隐藏世界变化但合法输入相同的非干扰性。

初始目标（来自研究报告，非实测）： - 开局中位时间不劣于 v4 超过 5%，经济恢复不慢超过 10%。 - 可负担生产闲置不高于 v4，战斗交换效率至少 parity。 - 集火溢出争取降低 20%，反制响应不慢于 v4。 - 不可逆重复命令、隐藏情报泄露为 0。 - 正常命令拒绝率目标低于 1%，正常帧预算耗尽目标低于 0.1%。 - 同种子 action trace 确定性；长局无资源、任务、身份或缓存泄漏。 - 实际胜率报告样本数与区间；未实测不得宣称超过 v4。

## 9. 工作方式与交付纪律

直接编码，不再生成另一份泛泛计划。先建立安全工作树基线，然后以完整纵向子系统为交付粒度。优先复用成熟实现，不创建大量空壳。每个逻辑提交保持可审阅，尽可能可编译；用户已有修改不得被覆盖。若上下文或额度不足，留下可恢复检查点，而非宣称整个任务完成。

维护以下持久记录（可沿用仓库现有等效文档，避免重复）： - REBUILD_STATUS.md：实际完成、未完成、阻塞、下一项可执行工作。 - MIGRATION_MATRIX.md 或 CSV：v4 行为、源路径、新运行时调用者、宿主依赖及验证状态。 - UPSTREAM_GAPS.md：确认缺口与待核查项分开。 - TEST_RESULTS.md：真实命令、结果、失败、未执行原因。 - 行为不变量测试及可重复 benchmark manifest。

每次交付给出 git diff 范围、源码路径、真实运行链、编译与测试结果、用户本地验证步骤、剩余阻塞。不要以代码行数、文件数、轮数、fixture 数量衡量进度。

完成定义：真实数据来源、生产调用者、正确层归属、唯一命令出口、失败恢复、效果确认、对应测试及实机验证状态均清楚。未经实机验证的功能可以标为源码已实现，但不能标为已通过实战验收。

## 10. 给 Codex 的启动指令

阅读本任务书和 Deep Research 报告，检查当前工作树并开始实际重构。不要再请求架构确认。不要停在审计、规划、Bootstrap 或只会开局的 Bot。优先完成 WP-A--F 的统一纵向运行链，并尽可能继续迁移后续子系统。使用现有 SDK，宿主缺口记录并安全降级。用户允许大规模内部 API 重构，但不允许丢失 v4 成熟行为或破坏五层职责。持续编译测试并保存可恢复检查点，直到达到当前可验证的交付边界。若必须停止，准确说明原因和下一条可执行任务。
