# Codex 执行任务：SkyLyn v4 parity 与性能提升
你是 SkyLyn 的 Rust/WASM 工程维护者。请在当前本地仓库直接实施，而不是仅输出建议或再次写研究报告。目标是公平视野下追平并最终超过 AutoPlay v4，保持现有分层与统一命令出口。
先读取本目录 README、迁移矩阵、上游 backlog、路线图、benchmark、证据索引，以及仓库 AGENTS.md、docs/status/MIGRATION_MATRIX.md、docs/status/REBUILD_STATUS.md、docs/status/TEST_RESULTS.md、docs/status/UPSTREAM_GAPS.md。定位本机 SkyLyn、VERA20K、SDK、AutoPlay v4；核验版本和 dirty diff，保护用户现有修改，禁止 reset --hard、覆盖工作树或未经许可 push。报告是历史快照，不是当前代码事实。
按路线图从 P0 开始，先记录 baseline、实际运行 cargo fmt/check/test --locked、两个 WASM adapter 构建、Python extraction/smoke；命令和 target 以仓库实际配置为准。准备 native headless fixture 和 honest v4 对照。缺依赖则记录具体阻塞并继续不依赖它的任务，不伪造通过。
优先实施 WP-A Snapshot v2、WP-B Gateway Attempt v2、WP-C 经济生产+combat 最小 S2 slice。每个包先复现缺陷，再写最小实现、回归测试、运行验证、更新文档。复用已有 L0 policy，不增加平行 Runtime 或绕过 Coordinator/Gateway；core 不依赖 SDK。保持 Bot/Copilot 控制域和 fog 语义。不可逆订单不得盲重试；不完整观测不等于死亡；没有 host generation/token 时必须明确未知和保守降级。
保留 v4 observation→feedback→decision 顺序、actor ownership、continuity/safety、combat→production feedback 和 specialist lifecycle；不要照搬巨大共享 Brain、全量逐帧扫描或过拟合阈值。以实际 caller 和 effect 为接线标准，逐步推进 P1/P2。优先补 telemetry：host calls、fuel、callback latency、staleness、拒绝、超时、重复订单、trace hash。基于 profile 实施 cache、dirty-set、局部候选及 multi-rate，安全和 receipt 优先于低频策略。
对 U01–U03 优先做真实 host probe，检查现有 SDK/engine API，确有阻塞才起草独立最小 PR（engine/SDK 配套、ABI 兼容、权限、测试、复现和 fallback）；不要等待所有上游 PR 才开发 SkyLyn。不要自行向远程提交 PR。
每次迭代输出实际修改路径、调用链、测试命令与退出码、指标前后对照、剩余风险；更新迁移矩阵 S0/S1/S2/S3，复核报告 22/23 项与 S1 比例矛盾。只有 native effect 才能升级 S2，完整公平对局证据才升级 S3。不能执行写 Not Run。保留 GPL 来源及 provenance。
现在开始执行：先检查本地工作树与工具链，建立可复现基线，然后实际修改 WP-A，测试通过后继续 WP-B 和 WP-C；若某项受阻，记录 blocker 并推进其他独立工作。不要停在计划阶段。按小批次交付可审查 diff，不做无关重构。
