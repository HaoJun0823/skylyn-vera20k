# 天翎 · SkyLyn

*Independent minds, shared purpose. 各自思考，共同行动。*

**Alpha 01 — AutoPlay 独立化与第一条重构切片**

SkyLyn（天翎）是合作性游戏 AI 框架，来源于 AutoPlay 的无障碍、分层分权、规则解释与实体自治设计。名字已定：中文「天翎」，英文 `skylyn`，crate 名与 WASM 产物名均用全拼。原 AutoPlay 继续作为玩家侧自动托管/无障碍功能的历史产品名。

本仓库 `skylyn-vera20k` 是 VERA20K（红色警戒2 / Phobos）领域的开发仓；引擎无关的通用五层架构核心在 `src/core/`，可复用到其它游戏。README 中的「Alpha 01」指这条独立化切片，不代表项目仍处暂定名阶段。

## 这份交付实际包含什么

- 一个不依赖 `vera20k-core` 或 SDK 的独立 Rust package：`src/core/` 为通用任务/资源/网关契约，`src/ra2/` 为领域逻辑。
- 第一批真实旧算法的移植：原规则驱动直接火力估算、替代武器汇总、crate 行程期限公式。
- 一条新 L0–L4 移动职责链源码，L3 自主规划、L2 唯一任务所有者、L4 唯一命令出口。
- 一个独立的 VERA20K Copilot WASM **待编译探针源码**，连接 SDK 的合法读写与原生 Move。不会在启动后自行运行整套旧策略。
- `legacy/` 原路径保留的 472 个旧文件，包括完整 AssistBrain 策略、规则、控制、行为、旧 v2 crate、历史基准/测试资料；有逐文件 SHA-256 校验清单。这些保留文件不参与新 crate 构建。
- 15 项候选 Rust 回归测试、Python 提取校验工具、设计/迁移文档和 Astra 的评审原文。

**现状：不是完整可玩 AutoPlay，不提供已编译的 WASM。** 本机（2026-12-16）已用 `cargo 1.99.1` 完成 `cargo test --offline`：15 项 Rust 测试全部通过，`cargo fmt` 已统一格式；`python tools/verify_extraction.py` 校验 472 个 legacy 文件 SHA-256 一致。但 WASM guest 构建、宿主加载、实际游戏行为仍未验证（需要 SDK 与游戏运行环境）。详见 `docs/VALIDATION.md`（原始记录，尚未更新本轮实测）。

## 目录

```text
skylyn-vera20k/
  Cargo.toml
  src/
    core/                 # 引擎无关的协调契约、授权与网关
    ra2/
      l0/                 # 已迁移的规则计算与候选解释
      world.rs            # RA2 领域事实与动作
      actor.rs            # L3 自主规划
      controller.rs       # L1 意图 + L2 分配 + 更新装配
  adapters/
    vera20k-copilot/      # 独立构建的宿主探针
  tests/                 # 候选 Rust 测试
  tools/verify_extraction.py
  legacy/                # 原源码迁移参考，不是另一个运行时
  docs/
    ARCHITECTURE.md
    MIGRATION.md
    VALIDATION.md
    reference/
```

## 本地构建与验证顺序

使用支持 Rust 2024 edition 的工具链。先在项目根目录运行：

```bash
python3 tools/verify_extraction.py
# 可选：对原始上传包做逐文件独立对照
python3 tools/verify_extraction.py --original-zip /path/to/vera20k-autoplay-v4-cd3087b954.zip
cargo test --offline
cargo fmt --check
```

首个 `cargo fmt --check` 可能报告旧算法与新源码尚未统一的格式，请在本地执行 `cargo fmt`；不要改写 `legacy/`，否则原始哈希校验将失效。以上 Rust 命令是待运行步骤，不是测试通过记录。

通过后单独构建 guest（需要 SDK 的公开 Git 仓库）：

```bash
cd adapters/vera20k-copilot
rustup target add wasm32-unknown-unknown
cargo build --release
```

按 `adapters/README.md` 验证实际导入、引擎加载及版本。目标是 `skylyn_ra2_copilot.wasm`，必须经过构建与加载验证后再放进 `Copilots/`。先使用测试场景，不在竞技在线环境运行。

### 探针预期操作（尚未实测）

1. 在支持 Co-pilot 的离线遭遇战中选择 SkyLyn，并确保 `AutomationAllowed` 生效。
2. 只选一个己方可移动实体，将鼠标放到合法空地。默认仅编队外，`Ctrl+Alt+G` 在编队内/外之间切换。
3. `Ctrl+Alt+M` 提交一次移动意图。按键回调只登记意图，普通 render 回调才通过授权、L0、L2、L3、L4 提交命令。
4. 观察已提交与真实到达分开；如果无法证明到达，会在任务期限内结束为未确认。`Ctrl+Alt+X` 取消后续自动提交，不撤销已经生效的原生命令。
5. 热键冲突时按游戏支持的配置方式重新绑定。若 SDK 读取失败、宿主不允许、作用范围不符或实体能力未知，则不应自动发令。

注意：当前只有 `Forces / Move` 连接宿主，Production 和 Abilities 仅保留通用委托模型。没有完整生产、经济、战斗、超级武器、MCV 回收或 Bot 运行入口。Graph fixture 用来检验 Actor 自治，不是引擎内飞行/钻地实现。

## 设计与迁移依据

阅读 `docs/ARCHITECTURE.md`、`docs/MIGRATION.md`，以及 `docs/reference/` 中的原讨论和 Astra 审查报告。

不按旧层号机械迁移；开发者确认 L0 解释、L1 决策、L2 调度、L3 **实体自主规划**、L4 执行。优先结构与功能可靠性，暂不要求性能等效，但不得绕过上游硬预算、原生权限或观察边界。

## 来源与许可

基于 VERA20K AutoPlay `cd3087b954f2bd07f415af6eff7e91a181e0ca73` 的选择性迁出。沿用 GPL-3.0-only 作为当前工程的许可选择，原许可证 `LICENSE` 和原 `legacy/vera20k/LEGAL.md` 随附。原文件来源、版权声明及项目许可要求应保留，正式独立发行前仍须检查贡献权属和适用条款。上游 SDK 另行依赖，按其自身许可使用；没有打包零售游戏素材或引擎二进制。此处没有进行商标/项目名唯一性调查。
