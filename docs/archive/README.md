# 历史资料归档

这一目录保存从上游 `vera20k-autoplay` 仓库打捞回来的、当前开发分支已经没有的文档资料。

## autoplay/

从 `https://github.com/HaoJun0823/vera20k-autoplay.git` 的**全部分支与全部提交历史**中导出的 114 篇 autoplay 相关 markdown 文档，共约 1.1MB。

- 扫描了 130 个分支引用。
- 其中 **107 篇**已从当前分支 `feature/autoplay-v4` 的工作树消失，是从"最后一次仍包含该文件的提交"中恢复的（包括被删除的 `docs/history/*`、只在其它分支存在的 `round-*` 系列、`optimization-v49/51/52.md`、`v5-plan.md`、`tasks/*` 等）。
- 另外 7 篇当前分支仍保留，一并归档以保持资料完整。
- `MANIFEST.json` 逐篇记录了：来源提交、最后改动提交、日期、提交说明、是否在当前 HEAD、持有该文件的分支列表、字节数。

### 导出方法

按路径遍历 `git log --all --name-only`，对每篇文档找最后一个能通过 `git show <commit>:<path>` 取到内容的提交导出原始 blob，不做任何改写。内容保持历史原貌，可能与当前设计不一致（例如旧的层号、已被推翻的结论）。

归档文档的用途是**考据与复盘**，不代表当前 SkyLyn 的架构结论。现行设计以 `docs/FIVE_LAYERS.md` 和 `docs/ARCHITECTURE.md` 为准。
