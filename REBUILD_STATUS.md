# 当前开发检查点

Phase 2 代码已进入 Bot 和 Copilot 共用的 Runtime。L0 解释、L1 策略、L2 承诺、L3 部队决策与 L4 Gateway 仍沿同一调用链运行。手动 Copilot 移动经 Controller 和共用 Port。宿主和 SDK 版本见 [benchmark.json](benchmark.json) 和 [验证记录](TEST_RESULTS.md)。

| 工作包 | 当前证据 |
| --- | --- |
| WP-A Snapshot v2 | 单回调分页、重复游标防护、己方实体代次及短期敌情保留。无可用的跨帧 generation 令牌。 |
| WP-B Gateway Attempt v2 | 提交、弱回执、状态差分与超时未知分开，未确认的不可逆动作隔离对应类别。查证因果仍需宿主令牌。 |
| WP-C 原生运行 | 已观察到开矿、建设、步兵与车辆分别下单和交付，以及单位推进。长期对局的战损仍高。 |

恢复开发时先用 [TEST_AGENT.md](TEST_AGENT.md) 复测发布提交。重点核对延迟交付、不可逆订单隔离、局部战术作用域和燃料。公平视野下与 v4 的配对实验仍待完成。历史检查点保留于下。

## 历史主线恢复点

唯一开发基线为 master 23ac6d4 的工作树，改动前含未跟踪文件的快照在 dist/pre-rebuild.zip。没有本地 main 引用。未提交、未推送。按 dist/rebuild/changes.txt 核对相对改动，不能只用 git diff 查看未跟踪源码。

Bot 入口 adapters/vera20k-bot/src/lib.rs → adapters/shared/host.rs → src/ra2/runtime.rs → service、reinforce、front 和 rotation → Coordinator 与 Gateway → Port → House::order。原独立 opening 目录已迁入这条路径。Copilot 自动模式复用它，显式移动仍通过旧 Controller 和同一个 Port 类型。使用现有 SDK，不修改引擎。

已在 v4 引擎运行固定帧数的遭遇战，未证明战力等价。WP-A–F 只部分贯通。下一步先把 Runtime 内的建筑与派遣选择分离成明确的 L1 Intent 和持久 L3 Actor，统一手动移动控制器。对 production 和 placement 的结果未知保持隔离，禁止 Bot 通过重建会话解除未决订单。将原生回执事件接入任务恢复，补齐跨帧合法情报及矿车交付归因。随后接入目标特异火力和实际交换反馈，比较受控种子。当前不要把胜率、预算压力、隐藏信息非干扰或完整 MOD 兼容标为通过。