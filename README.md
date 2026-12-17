# 天翎 · SkyLyn

*Independent minds, shared purpose. 各自思考，共同行动。*

**SkyLyn Bot 与 Copilot**

Bot 用于 VERA20K 电脑席位。Copilot 由玩家按键授权。两者共用 Runtime 和 Gateway。

[文档目录](docs/README.md) · [测试 Agent 独立交接](docs/status/TEST_AGENT.md) · [现有实测](docs/status/TEST_RESULTS.md)

### Copilot 按键

Ctrl+Alt+F 启用[开局、经济、增援与地面作战](docs/features/FRONT.md)。Ctrl+Alt+X 停止后续派遣。

Ctrl+Alt+R 启用[开局、经济和地面部队生产](docs/features/REINFORCE.md)。仅生产和补充部队，未授权自动作战。

Ctrl+Alt+E 启用[开局与经济托管](docs/features/ECONOMY.md)，授权普通矿车补购和闲置派矿。

当前版本支持授权后自动展开基地车、排产和放置四类开局建筑，保留单单位移动。默认关闭。Ctrl+Alt+B 开始或停止开局，Ctrl+Alt+X 取消后续指令。Copilot 按键已通过模拟客户端验证。Bot 已独立完成原生长跑。

详见 [开局托管、构建步骤和已知限制](docs/features/OPENING.md)。

- src/core 保存引擎无关的授权、任务和命令契约。
- src/ra2 保存规则解释、开局决策、实体规划与领域任务实现。
- adapters/vera20k-bot 和 adapters/vera20k-copilot 分别构建 Bot 和客户端 WASM。adapters/vera20k-native 是独立的原生移动测试入口。
- legacy 保留原版参考文件，不参与运行时构建。docs 中各阶段清单记录对应版本的迁移范围。

## 设计与迁移依据

阅读 `docs/ARCHITECTURE.md`、`docs/MIGRATION.md`，以及 `docs/legacy/vera20k-autoplay/design/` 中的原讨论和 Astra 审查报告。

不按旧层号机械迁移；开发者确认 L0 解释、L1 决策、L2 调度、L3 **实体自主规划**、L4 执行。优先结构与功能可靠性，暂不要求性能等效，但不得绕过上游硬预算、原生权限或观察边界。

## 来源与许可

基于 VERA20K AutoPlay `cd3087b954f2bd07f415af6eff7e91a181e0ca73` 的选择性迁出。沿用 GPL-3.0-only 作为当前工程的许可选择，原许可证 `LICENSE` 和原 `legacy/vera20k/LEGAL.md` 随附。原文件来源、版权声明及项目许可要求应保留，正式独立发行前仍须检查贡献权属和适用条款。上游 SDK 另行依赖，按其自身许可使用；没有打包零售游戏素材或引擎二进制。此处没有进行商标/项目名唯一性调查。
