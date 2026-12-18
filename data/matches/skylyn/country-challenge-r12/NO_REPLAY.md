# ⚠ 仅文本日志，无录像（log-only, no replay）

本目录是历史诊断测试产物，**只有 `vs_*.log` 文本日志，没有可渲染的录像 JSON**。

- 因此**不能**用 `vera20k --replay-video` 渲染成视频，也无法做逐帧回放校验。
- 这是脚本改造之前留下的数据：当时 `tools/country_challenge.py` 只产出 log，
  没有调用 `--record-skirmish-replay`。
- 从改造后的脚本开始，`run` 要求每场必须录制录像（`replays/vs_*.json`），
  缺录像的场次会被标记为 `replay_missing`，见 `tools/country_challenge.py`。

要获得本轮的录像，需要用相同参数重跑（`--out` 指向一个新目录）。
