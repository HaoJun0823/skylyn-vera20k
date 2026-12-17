# 验证记录

根目录 cargo test --locked --offline --no-fail-fast -j 4、python -B tools/verify_extraction.py 和 git diff --check。修复距离惩罚负数、已付款建筑恢复绑定及拒绝冷却。纠正互斥防空断言、混入国家专属候选、地面回退、前哨现金阈值、重复身份、射程、免疫、墙圈坐标等夹具。移动模拟明确检查拒绝后每 30 帧重试，成功提交仍去重。原始失败和复测日志保留。

在 adapters/vera20k-bot 和 adapters/vera20k-copilot 各自目录执行 cargo build --release --locked --offline。须使用目录内 .cargo/config.toml 的 --compress-relocations，否则原生加载器会拒绝未压缩指令。Copilot 只做 Node 模拟，未实机。

原生引擎在 vera20k-autoplay-v4 中用 python -m tools.cargo_run -- build --offline --locked -p vera20k-core --bin sim-bench -j 4 构建。运行 sim-bench --ra2-dir <游戏目录> --map Death.mmx --scenario skirmish --computers 2 --seed 24301 --ticks 36000 --bot 1=<skylyn_bot.wasm绝对路径>。见 dist/rebuild/native-final.log。宿主报告部分贴图和规则警告。双方未败，标准电脑不是 AssistBrain。格式化前后的构建哈希及最终状态哈希不同，未验证同一构建的动作确定性。尚无诚实视野 v4 配对基准。
## Phase 2 原生诊断

| 地图 | 帧数 | WASM 停用 | 峰值燃料 | 建成 | 单位损失 |
| --- | ---: | --- | ---: | ---: | ---: |
| Death.mmx | 36000 | no | 462011 | 115 | 99 |
| Carville.mmx | 18000 | no | 262798 | 27 | 25 |
| BayOPigs.mmx | 18000 | no | 426575 | 60 | 52 |

固定种子 Death 对照中，原 WASM 累计建成 54 项、损失 36 个单位，Phase 2 构建为 115 和 99。v4 使用 AUTOPLAY_HONEST=1 的诊断跑到 36,000 帧，观察到累计支出 155,508，期末资金 44,117。席位与对局初始化不同，S3 公平验收未执行。视频输出由后续测试 Agent 接手。

原生 U02 的首批分页返回四个对象及续页游标。下一帧复用游标也被接受，因此不能用游标推断 generation。U03 的己方对照表明对象视角 Engage 查询能返回结果，阵营视角在同一探针中为空。完整目标特异武器与伤害验证未执行。U01 订阅成功，探针期间未捕获可确认的因果对应。
