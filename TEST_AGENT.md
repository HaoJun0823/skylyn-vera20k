# SkyLyn 测试 Agent 交接

由测试 Agent 负责长时间运行、基线对照、结果统计、回放和录像。先读 [当前检查点](REBUILD_STATUS.md)、[验证记录](TEST_RESULTS.md) 和 [实测输入](benchmark.json)。测试开始前保存运行清单，完成后交付清单、原始日志、汇总表、回放和 MP4。功能改动交回开发工作树处理。

## 环境与构建

使用独立 checkout，记录 SkyLyn、VERA20K 和 SDK 的精确修订、工具链及二进制 SHA-256。上轮使用 Rust 1.99.1、Node 24、Python 3.14。SkyLyn 的两个适配器锁定 SDK `83628381d659f7b490ebba450504f7770864b642`。原生基准用 `cd3087b954f2bd07f415af6eff7e91a181e0ca73` 的 `sim-bench`，v4 对照用用户提供的 `autoplay-match.exe`。如有该二进制的构建记录，一并保存。云端另行准备合法安装的游戏、规则和地图，填写 `RA2_DIR`。将运行输出存到源码检出之外的独立批次目录。

下列 PowerShell 命令在 SkyLyn 实现仓库根目录运行。首次构建需要取得锁定的 SDK，从适配器目录执行以加载其 WASM 链接配置。

```powershell
rustup target add wasm32-unknown-unknown
cargo fmt --all -- --check
cargo check --locked --tests
cargo test --locked --no-fail-fast
python -B tools/verify_extraction.py
python -B -m unittest discover -s tools -p test_native_smoke.py
foreach ($adapter in 'bot','copilot') {
    Push-Location "adapters/vera20k-$adapter"
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "$adapter build failed" }
    Pop-Location
}
foreach ($case in 'movement','opening','economy','reinforce','front','rotation') {
    node "tools/${case}_smoke.cjs" adapters/vera20k-copilot/target/wasm32-unknown-unknown/release/skylyn_ra2_copilot.wasm
    if ($LASTEXITCODE -ne 0) { throw "$case smoke failed" }
}
```

逐项记录退出码。全仓格式检查在现有基线上已有历史差异。静态校验、Rust 测试、模拟 WASM 与原生对局分别记录。要复核分页和 Engage，可构建附加 `--features host-probes` 的 Bot，独立保存其哈希及日志。

## 原生长跑

完整 VERA20K 工作树中可用 `python -m tools.cargo_run -- build --locked -p vera20k-core --bin sim-bench`。先用各二进制的 `--help` 确认版本对应选项。为脚本设置绝对路径 `$SimBench`、`$AutoPlayMatch`、`$BotWasm`、`$RunDir`，创建全新输出目录，并在 VERA20K 工作树中运行。以下是单组复查示例。

```powershell
$env:AUTOPLAY_HONEST = '1'
& $SimBench --ra2-dir $env:RA2_DIR --scenario skirmish --map Death.mmx --computers 2 --seed 24301 --ticks 36000 --bot "1=$BotWasm" --csv "$RunDir/bot-frame.csv" --record-skirmish-replay "$RunDir/bot-replay.json" --verify-recording *> "$RunDir/bot.log"
$botExit = $LASTEXITCODE
& $AutoPlayMatch --ra2-dir $env:RA2_DIR --map Death.mmx --seed 24301 --ticks 36000 --country Russia --opponent America --difficulty normal --credits 10000 --economy-receipt --replay-out "$RunDir/v4-replay.json" *> "$RunDir/v4.log"
$v4Exit = $LASTEXITCODE
"bot=$botExit v4=$v4Exit" | Set-Content "$RunDir/exit-codes.txt"
```

首轮用短跑验证加载、超时和回放，再启动批次。每局使用唯一目录，记录启动与停止时间、退出码、终局 tick、地图及规则哈希、初始资金、座位、阵营、玩家数、敌人类型、合法视野、超时上限、是否录制及构建参数。使用独立进程和资源限额，断点恢复时只补未完成或明确失败的局。设墙钟超时，保留失败原件。通过进程句柄和日志尾部确认状态。宿主接管、脚本中止和规则不符应分别计为无效或故障并报告原因。

Bot 席位和 v4 本地玩家席位启动机制存在差异。以上命令产出诊断对照。要作 S3 公平比较，需在同一引擎和规则下匹配座位初始化、命令限制、对手、阵营、出生点及合法视野。预先固定地图、配对种子、阵营交换、独立 holdout、样本量、目标效应和胜负平规则。测试过的地图包括 Death.mmx、Carville.mmx、BayOPigs.mmx。记录未验证的参数并区分诊断组与公平组。

## 统计与录像

每局汇总结果、故障、时间上限、开局里程碑、支出和可观测收入、采矿交付、生产空转、战损和建筑损失、命令拒绝、WASM 停用及燃料分位数。缺失指标写 NA 并给出原因。保留逐局 CSV、汇总表、配对差异、样本数和胜率区间。报告平局分母及超时处理。优先按预先选定的种子制作视频，附上对局清单与日志位置。诊断强度与公平对局证据分开记录。

先检查回放包含启动状态和有效终点。Bot 回放可随录制做哈希验证。录制 Bot 回放时保留对应 WASM 和规则，供回放复现。用具有 `video` 特性的同修订游戏构建，准备支持 H.264、AAC 和 drawtext 的 ffmpeg。视频先渲染短预览，再跑完整版本。视频输出路径用源码目录之外尚未创建的文件。

```powershell
& $VideoGame --replay-video --replay "$RunDir/bot-replay.json" --ra2-dir $env:RA2_DIR --out "$RunDir/bot.mp4" --full-map --every 3
ffprobe -v error -show_entries format=duration,size -of json "$RunDir/bot.mp4"
```

核对渲染日志里的最终回放验证、视频可读性和时长。录制与渲染参数以该引擎版本为准。缺少素材、兼容引擎、GPU 或 ffmpeg 时，将受影响步骤标为 Not Run，附错误和剩余验证。对外提交只保留获准公开的结果和产物。上游回放文档见 [legacy/vera20k/docs/en/replay-video.md](legacy/vera20k/docs/en/replay-video.md)。
