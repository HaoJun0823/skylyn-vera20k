# 天翎 SkyLyn C87 · 本地实机验收入口

**这一版是原生宿主接入测试候选，不是全功能发布版。** 你现在可以在
具有 VERA20K 构建环境和合法自有 RA2/YR 游戏资源的电脑上做第一轮
单单位移动闭环测试。原来的 copilot SDK 探针仍然独立存在，不需要为
这次无窗口测试硬接 WASM。

## 需要什么

1. 解压本次 SkyLyn 源码 ZIP，进入 `skylyn-vera20k`。
2. 保留原始 `vera20k-autoplay-v4-cd3087b954` 仓库 ZIP（无需手动
   修改、不要覆盖原有项目）。脚本严格检查原始版本。
3. Python 3.11+、Rust stable/cargo（原引擎自己的
   `rust-toolchain.toml` 指定 stable）、原引擎适用的系统编译工具与
   Cargo 依赖；第一次构建可能需要下载依赖。引擎测试还需要你自己
   的 RA2/YR 安装目录。包内不分发游戏资源。
4. 下列命令中的引擎 ZIP、游戏目录、输出目录替换为实际路径。
   目录刻意与旧仓库分开，避免覆盖。`python` 在某些系统上叫
   `python3` 或 `py -3`。

## 1. 检查并生成独立原生测试仓库

在 SkyLyn 源码根目录运行（一行一个命令）：

```sh
python tools/prepare_native_smoke.py --engine-zip "../03-vera20k-autoplay-v4-cd3087b954.zip" --check
python tools/prepare_native_smoke.py --engine-zip "../03-vera20k-autoplay-v4-cd3087b954.zip" --dest "../vera20k-skylyn-c87"
```

第二个命令会将引擎完整解压到一个**不存在的新目录**（原 ZIP 解压
约 637 MB，Cargo 构建产物另计）。只改该副本中根 Cargo workspace、
锁文件、autoplay 依赖和 headless 入口，安装桥及 SkyLyn 源码。
已存在目的目录、原始文件哈希不一致或补丁锚点不同都会拒绝。
不改你提供的原始 ZIP。没有加入正常 VERA20K 的 UI 或修改默认 AI。

## 2. 编译与合同测试

```sh
python tools/validate_release.py --engine-zip "../03-vera20k-autoplay-v4-cd3087b954.zip" --engine "../vera20k-skylyn-c87" --report "../skylyn-c87-validation-local.json"
```

这会执行静态检查、`cargo test --locked`（SkyLyn core）以及
原生引擎中桥接模块的测试：
```sh
cargo test --locked -p vera20k-autoplay --features retail-fixture --bin autoplay-match skylyn_bridge::tests
```
后一句须在新引擎根目录运行。缺失 cargo、编译错误、测试错误会返回
非零退出码；请勿跳过并把静态检查当成实际通过。若只希望在无 Rust
环境下检查 ZIP 与脚本，可传 `--static-only`，它明确不是编译验收。
SDK 可选 `--wasm` 构建仍是另一条 Move-only 实验路径，并不能证明
WASM 已被宿主加载。

## 3. 实机无窗口测试

回到 SkyLyn 源码根目录。把 RA2/YR 路径换成你的实际安装路径，例如：

```sh
python tools/run_native_smoke.py --engine "../vera20k-skylyn-c87" --ra2-dir "/path/to/RA2-YR" --log "../skylyn-c87-native.log"
```

Windows 可使用 `--ra2-dir "D:\Games\RA2YR"`（仅路径示例）。
默认指定原 harness 的 Death.mmx、seed 24301、720 帧、每方 10 个
起始单位、每帧预算 8。可用 `--map`、`--seed`、`--ticks` 选择
另一个测试条件；`--release` 使用 release 构建。日志必须是新文件。
第一次建议保持参数不变；若地图无候选单位或无可达可见目标点，脚本
会失败而不会制造一个成功证据。

也可以直接在新引擎根目录执行原 harness（手动保存完整 stdout/stderr）：

```sh
cargo run --locked -p vera20k-autoplay --features retail-fixture --bin autoplay-match -- --brain skylyn-smoke --ra2-dir "/path/to/RA2-YR" --map Death.mmx --seed 24301 --ticks 720 --units 10 --progress 120 --per-frame 8
```

原版 `--brain retail` 和 `--brain v2` 仍可使用。SkyLyn 只在
`--brain skylyn-smoke` 时替换 local house 的 Brain。对手仍是原
native AI；该切片不负责打赢比赛，完成一次 Move 后不再发指令。

## 4. 什么才算通过

必须同时具备引擎进程退出码 0，且日志只有一个完整的、同一单位和
同一目标格的顺序链：

```text
SKYLYN_SMOKE armed actor=7 from=2,3 to=5,3 tick=10
SKYLYN_SMOKE staged actor=7 to=5,3 tick=10
SKYLYN_SMOKE queued actor=7 to=5,3 tick=10
SKYLYN_SMOKE arrived actor=7 to=5,3 tick=42
PASS NATIVE SMOKE: ...
```

以上数字仅为**示例**，不是当前运行所得。真正数字由宿主决定。
armed 是 L2 任务安排，staged 是 Gateway/Outbox 提议，queued 是
VERA20K 控制板入队，arrived 则必须在随后原生帧内观察到精确格，
并由 SkyLyn L2 确认任务满足。缺少任一环节、拒绝、延期、压制、
玩家接管或没有观察到到达都不能算通过。没有任何自动重复提交。
可单独验证已有日志的结构：

```sh
python tools/run_native_smoke.py --verify-log "../skylyn-c87-native.log"
```

仅日志检查不证明引擎进程成功；执行脚本得到的 `PASS NATIVE SMOKE`
才同时验证两者。运行脚本的失败输出、编译器首个错误、日志及实际
地图/seed 是下一轮修复所需的关键材料。

## 5. 当前验收边界

| 项目 | 本轮状态 |
|---|---|
| 原始 ZIP 与 Legacy 校验、准备脚本、日志对抗测试 | 已实际通过 |
| 原生 Brain → Controller → Gateway → Outbox → ControlBoard 接入 | 已编写安装并对照原生 API；尚未 Rust 编译 |
| 单单位 Move 原生入队与实际到达 | 待你的本地实机执行 |
| 原生拒绝、手动接管断开 | 桥接测试已写；真实宿主负向测试未运行 |
| Attack/特种单位、经济建造/生产、占领/运输、超武、Chronosphere | 内部迁移阶段源码已在累计包，未接入这条原生桥 |
| 游戏 UI 中的完整 SkyLyn 操控、联机兼容、性能、战力 | 尚未进入可验收发布状态 |

本环境缺少 Rust 工具链，因此 C87 没有编译产物、DLL、EXE 或 WASM
可直接安装。当前不能把此版本称为完整 AutoPlay 迁移成功。建议先
运行上述闸门，确认第一段真实原生链路，再按后续模块扩展。
