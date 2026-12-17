# SkyLyn 五层架构（L0–L4）

这是 SkyLyn 的核心设计资产，与具体游戏引擎无关。它回答一个问题：如何让多个「各自思考」的 AI 实体在共享目标下可靠协作，同时不绕过宿主权限与观察边界。

 motto：*Independent minds, shared purpose. 各自思考，共同行动。*

## 五层职责

| 层 | 名称 | 职责 | 明确不是 |
|---|---|---|---|
| **L0** | 解释器 / Interpret | 从真实规则与观察得出知识、能力评估、候选；只做事实解释 | 不是 N 个专家 Agent 互传信息；不用硬编码 unit tag 伪造火力 |
| **L1** | 目标 / Intent | 选择目标与优先级；本地 AI 是完整功能的基础，LLM 可选 | 当前切片只接收明确的玩家移动意图，不冒充全局策略 |
| **L2** | 协调 / Coordinate | Task、跨实体承诺、资源分配的**唯一所有者**；关心宏观任务可靠性 | 不规定个体具体路线；Group 是协调关系，不是聚合 Actor |
| **L3** | 实体自治 / Actor | 单实体自主决策者，有自己的局部规划；在任务范围内决定如何实现效果 | 不是只执行 L2 列出候选的执行器；空闲 Actor 不主动制造战略任务 |
| **L4** | 执行 / Gateway | 把 Actor 局部决定实现为原生行动；唯一命令出口 | 宿主许可、实体生命周期、命令反馈是正交边界，不可绕过 |

关键分权原则：**L2 拥有任务与资源，L3 拥有局部方法，L4 拥有唯一的命令出口**。三者互不越界——这是「各自思考、共同行动」能成立的结构前提。

## 职责链（当前实现）

```mermaid
flowchart TD
    W[Host read-only snapshot] --> K[L0 Interpret and rank]
    I[L1 Structured movement intent] --> C[L2 Coordinator]
    K --> C
    C --> A[L3 Individual Actor]
    W --> A
    A -->|Local movement proposal| G[L4 Command gateway]
    A -. Need .-> C
    C -->|Task and leases| G
    G --> H[Host writer]
    H --> N[Native runtime]
    N -. Observation .-> W
    W -. Goal evidence .-> C
```

## 跨游戏复用边界

- `src/core/`：`Coordinator<G>`、`TaskSpec<G>`、`Evidence`、`Gateway<A>`、`CommandSink<A>` 等抽象，类型参数化，不含任何游戏数据。新游戏提供自己的目标类型与行动类型即可接入。
- `src/ra2/`：RA2 / VERA20K 领域事实、L0 解释器、Actor 与最小协调装配。这是第一个落地领域，不是架构本身。
- `src/core/` 与 `src/ra2/` 分离，就是为了让这套架构能迁到其它游戏（设计目标之一是用 Minecraft 反证通用核心）。

## 设计约束

1. 不追求单层独立运行；不增加事后自然语言解释系统；不把 LLM/训练设为必要条件。
2. 暂不以性能等效为迁移门槛，但宿主硬预算、权限和有效行动窗口必须遵守。
3. 只用排他资源（当前），运输座位、厂线额度等容量资源待真实用例扩展。
4. 任务有总期限、无进展期限、终态与资源释放；旧 TaskId 不可重新获得资源。
5. SDK 返回只是一次尝试的即时证据，任务效果由领域观测判定。

> 来源：`docs/design/ARCHITECTURE.md` 与 `docs/legacy/vera20k-autoplay/design/AutoPlay_Architecture_Review.md`。本文件是面向复用的提炼，详细设计依据以原文为准。
