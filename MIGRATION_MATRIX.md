# v4 行为对照

下表原版路径相对 src/sim/strategy/assist。实测只表示在原生运行中观察到该类行为。

|WP|原始来源|新调用链与分工|证据与残差|
|---|---|---|---|
|A|census、perception|shared/host::survey 获取己方分页和可见敌情|原生运行，己方分页中断跳过，敌方只取首批。实体代次、伪装、跨帧记忆未闭环|
|B|rules/unit_role、tactics|host/reinforce::profile → L0 roles::army、opening::classify|规则读取与会话缓存。缺 WeaponN、Elite、IFV、乘员、特殊效果统一解析|
|C|control/board、brain|core/gateway::submit、receipt → Port|提交与实际结果分开，原生回执为弱关联。缺完整事件日志与超时隔离|
|D|orders/mining、income、ore|runtime/service → ore_rank，Runtime::advance → IncomeMeter|观察资金正差估计，不能归因单次卸矿。未实现完整矿区动态投资|
|E|expand、build、composition、regional_production|Runtime::step 与 service::purchase 共用 L2 队列锁|原生部署、排产、放置、补兵。各类别保守串行，区域交付和多厂仍受限|
|F/G|advance、safety、recon、strategy|strategy_policy::Director → front::respond → Unit::proposal 和 rotate|原生侦察与推进。缺有效火力、集火、风筝和交换反制生产闭环|
|H–R|fortifications、asset_ops、joint_ops、specialists、super_ops 等|保留历史算法|未完成新 Bot 生产接线或实战验收|

## Phase 2 实证补录

| 项目 | 阶段 | 证据与边界 |
| --- | --- | --- |
| Snapshot v2 | S1，原生分页探针已执行 | core/snapshot.rs → shared/host.rs。超过 128 的边界由 Rust fixture 验证。原生 generation 仍缺。 |
| Gateway Attempt v2 | S1 | core/gateway.rs → runtime → Bot 及 Copilot 的事件与提交路径。宿主接受订阅，唯一因果回执尚未验证。 |
| 并行类别生产 | S2 范围内 | runtime/service.rs 真实观察到步兵与车辆同时在产及各自交付。每类有独立资金承诺。具体工厂归属仍未知。 |
| 地面战斗 | S2 范围内 | front 的可见目标和原生推进已在对局观察。完整风筝、反制配兵和 S3 公平对照仍待验证。 |
