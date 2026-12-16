# Replay report: Death.mmx (seed 24301)

## Function coverage: 3/28 covered

| function | what | count | first |
|---|---|---|---|
| `mcv:deploy` | 展开基地车 | 1 | 1 |
| `mcv:redeploy` | 基地车再部署 | **0** | — |
| `build:power` | 电厂 | 1 | 28 |
| `build:refinery` | 矿厂 | **0** | — |
| `build:barracks` | 兵营 | **0** | — |
| `build:factory` | 战车工厂 | **0** | — |
| `build:airfield` | 机场 | **0** | — |
| `build:battlelab` | 作战实验室 | **0** | — |
| `build:depot` | 维修厂 | **0** | — |
| `build:radar` | 雷达 | **0** | — |
| `build:defense` | 防御建筑 | **0** | — |
| `produce:infantry` | 步兵 | **0** | — |
| `produce:vehicle` | 载具 | **0** | — |
| `produce:aircraft` | 空军 | **0** | — |
| `unit:engineer` | 工程师 | **0** | — |
| `unit:spy` | 间谍 | **0** | — |
| `move` | 移动 | 17 | 1 |
| `attack` | 攻击 | **0** | — |
| `attack-move` | 进攻 | **0** | — |
| `guard` | 警戒 | **0** | — |
| `stop` | 停止 | **0** | — |
| `rally` | 集结点 | **0** | — |
| `capture` | 占领/渗透 | **0** | — |
| `repair` | 维修 | **0** | — |
| `sell` | 卖建筑 | **0** | — |
| `cancel` | 取消生产 | **0** | — |
| `superweapon` | 超武 | **0** | — |
| `defend` | 防守（本方损失） | **0** | — |

- File: `target/autoplay-results/seed24301-smoke.json` — 300 ticks, 20.0 s at 15 Hz
- Map: `Death.mmx` (sha256 `e8174e8ff5fae62b…`)
- Playback: 300 ticks, 20 recorded hashes checked, all matched (final `0x9d0fb86b4ed14297`)
- Houses: 4 (1 human)

## Player (human)

- Credits: start 10000 → final 9670; earned 10000; spent 330; score 0
- Army: peak 7900 at tick 1 (0.1 s), final 4900; buildings worth 3000
- Final: 5 units, 7 infantry, 0 aircraft, 1 structures
### Built (from the sampled roster, every 75 s)

| copies | type | first seen |
|---|---|---|
| 7 | E1 | 1 (0.1s) |
| 5 | MTNK | 1 (0.1s) |
| 1 | AMCV | 1 (0.1s) |
| 1 | GACNST | 76 (5.1s) |


### Build order

The command stream, in ticks: what was clicked, not what was finished. A queue that no factory could serve still appears here; the roster column of the JSON report says what was actually alive.

| tick | time | what |
|---|---|---|
| 28 | 0:01.87 | queue GAPOWR |

## Every house

| house | side | credits | spent | army | structures | lost | defeated |
|---|---|---|---|---|---|---|---|
| Player | 0 | 9670 | 330 | 4900 | 1 | 0 | no |
| Computer1 | 1 | 9703 | 297 | 4800 | 1 | 0 | no |
| Neutral | 3 | 0 | 0 | 140 | 95 | 0 | no |
| Special | 4 | 0 | 0 | 0 | 0 | 0 | no |

## Timeline

| time | tick | Player credits | Player army | Player structures | field army | field structures |
|---|---|---|---|---|---|---|
| 0.1 | 1 | 10000 | 7900 | 0 | 7800 | 0 |
| 5.1 | 76 | 9925 | 4900 | 1 | 4800 | 1 |
| 10.1 | 151 | 9805 | 4900 | 1 | 4800 | 1 |
| 15.1 | 226 | 9670 | 4900 | 1 | 4800 | 1 |

19 exact-tick events are in the JSON report.
