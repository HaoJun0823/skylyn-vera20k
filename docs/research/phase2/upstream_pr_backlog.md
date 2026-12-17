# 上游 PR backlog（据报告重建）
| ID | 优先级 | 候选能力 | 最小验收 |
|---|---|---|---|
| U01 | P0 | Order correlation / receipt ID | 同 actor/kind 并发、重试、house scoped 回执可唯一归因；拒绝与接受可区分 |
| U02 | P0 | Snapshot generation/completeness | 分页同 revision；过期 cursor 显式失败；不完整集合不得产生负事实 |
| U03 | P0/P1 | Target-specific effective combat query | 合法可见 attacker/target 的有效武器、射程、伤害及状态语义与 native 对照 |
| U04 | P1 | Entity transformation lineage | handle 重用、部署/变形、死亡生命周期可区分 |
| U05 | P1 | Production instance facts | 多工厂队列归属、进度、可用性可验证 |
| U06 | P1/P2 | Native path query | 可达性及路线成本对照 |
| U07 | P1/P2 | Visible projectile facts | 可见飞行物及伤害归属，不泄露隐藏信息 |
| U08 | P2 | Resolved rule facts | 与 native resolved rules 对照 |
| U09 | P2 | Special-state relations | 特殊状态来源、剩余时间、容量可验证 |
| U10 | P1/P2 | Placement / exit feasibility | 放置与出口可行性对照 |

先对 U01–U03 编写最小复现并检查当前 SDK/engine 是否已有等价能力；U04–U05 按实测阻塞决定。其余延后。每个 PR 独立记录 engine/SDK revision、现有 API、失败 probe、最小 ABI 变更、兼容性、权限/fog、预算、测试与 SkyLyn fallback。策略留在 SkyLyn。不得未经用户授权推送或提交远程 PR。
