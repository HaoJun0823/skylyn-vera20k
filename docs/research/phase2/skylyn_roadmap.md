# 开发路线图（据报告重建）
## P0
0. 冻结本地基线，保存 dirty diff、版本、构建及 benchmark manifest，先跑现有测试。
1. WP-A Snapshot v2：集合完整性、generation 来源、分页、预算降级、跨帧 memory、identity。超过 128、预算耗尽、cursor 重复、handle 重用、变形、fog 消失均有回归测试。无法证实 generation 时标记未知，不伪造 host 保证。
2. WP-B Gateway Attempt v2：Proposed → Denied/Deferred 或 Sent → NativeAccepted/NativeRefused → EffectObserved/TimedOutUnknown（拒绝终止；允许迟到事件按证据处理）。无 token 时同 actor/kind 或实际冲突域串行不可逆命令；不把 submit 当成功；超时未知不盲重试。
3. WP-C 最小 S2 slice：refinery/miner/WF、生产线、target/attack/retreat/fire allocation。接入现有 Runtime/Coordinator/Gateway，验证 native effect 与指标；不另建命令出口。
## P1
完善 perception ledger、cashflow/ROI、combat feedback→composition、per-factory、持久 combat actor、kite/dodge、overkill、continuity/safety、capture/specialist、transport/IFV、air/naval。逐条生产接线和 native probe；只为实证阻塞提出上游 PR。
## P2
superweapon/chrono、special effects、joint/campaign、asset recovery、复杂 operation barrier；增量 cache、空间候选集、多频调度、长局 soak、跨地图/阵营 holdout。性能 instrumentation 从 P0 开始，不等到 P2。
## Gate
每个工作包：源码 caller → observation → policy → ownership → gateway → native receipt/effect → reconciliation → 测试证据。S0/S1/S2/S3 分开记录；无实际测试写 Not Run。P0 全 S2、核心经济生产战斗 S3 才能进入 parity 判定。
