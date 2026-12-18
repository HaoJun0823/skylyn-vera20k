# ⚠ 仅文本日志，无录像（log-only, no replay）

本目录是历史诊断测试产物，**只有 `vs_*.log` 文本日志，没有可渲染的录像 JSON**。

- 因此**不能**用 `vera20k --replay-video` 渲染成视频，也无法做逐帧回放校验。

## 数据来源：原版 autoplay-v4（不是 SkyLyn WASM bot）

**本基准来自原版 `autoplay-v4`，不是本仓库的 SkyLyn WASM bot。** 它用
`autoplay-v4` 的 native autoplay policy（seat 1 = America）挑战原版 AI，
与 R12 / M20 两轮的 `sim-bench` + WASM bot 工具链不同，只能作为诊断对照，
不能混算胜率或视为同一套代码的公平 A/B。

| 项 | 本基准 |
| --- | --- |
| 来源仓库 | 原版 `autoplay-v4`（fork `vera20k-autoplay-v4`） |
| 工具 | `autoplay-match.exe`（native，dev profile） |
| 生成脚本 | `tools/country_challenge_baseline.py`（位于 autoplay-v4 仓库） |
| Binary SHA-256 | `893d88787c8e089…`（见 `run.json`） |
| 来源 git HEAD | `cd3087b954f2bd07f415af6eff7e91a181e0ca73` |
| 本地阵营（seat 1） | America，原生 autoplay policy（**非 WASM**） |

详见 `REPORT.md` 与 `run.json`。
