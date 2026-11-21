# 开发日志（TokenTally）

## 2026-11-21

- v0.3.0 实时 WebUI 草稿：按 `H:\token-ledger-portable-win64\token_ledger.py` 实测复刻实时显示机制（字节偏移增量、半行缓存、清单缓存、2 秒 tick、异常隔离、有变化才重绘），视觉改用 `C:\Users\hp\.codex\token-counter\report-all.html#style=clinical` 的 Clinical 风格（亮/暗自适应、细边框面板、等宽数字、按模型分色堆叠）。
- 实测：本机 Codex 51 文件 + WorkBuddy 70 文件，首轮增量解析 26,813 条，总量 3,785,123,930 tokens；第二次扫描新增 0 条，revision 不变；按模型 6 组，Top 5 为 deepseek-v4.1-flash 1.23B、hy4-free 1.02B、hy3 464M、hy4-flash-free 412M、glm-5.3-flash 320M。
- WebUI 本地服务实测：`/` 返回 14,632 字节内嵌 HTML；`/api/snapshot` 正常返回 6,614 字节 JSON；`/api/refresh?range=day` 返回 458 条当日记录；无外部资源引用。
- 测试：15 项全部通过，新增增量追加、半行缓存、截断重置、只读性、快照顺序、WebUI API 等 7 项。
- 提交：`0502720 feat(v0.3.0)`
- v0.2.0 初版草稿：完成数据链路。Codex 51 个会话文件解析出 1492 条记录，WorkBuddy 69 个文件解析出约 25251 条，总量约 3.78B，命中率 97.3%。8 项测试全部通过。
- 验收：真实日志集成测试通过，按模型 / 平台 / 项目三个维度 CLI 输出正常，日/周/月/全部范围过滤正常。
- 提交：`d43de8e feat(v0.2.0)`
- 实例状态：纯 CLI 草稿阶段，无 GUI 实例。

## 设计章节

### §1 项目分类提取的两种模式

WorkBuddy 的目录名有两种形态：`h-token totaly` / `h-DevShield` 这类直接编码项目路径，以及 `c-Users-hp-WorkBuddy-2026-11-03-23-12-04` 这类带时间戳的临时会话。最初统一按 `-` 取末段，导致时间戳目录被切成 `28` / `06` 等无意义数字。修正为先用正则剥掉末尾的 `YYYY-MM-DD-HH-MM-SS` 时间戳，再取业务末段，时间戳型目录统一归为 `WorkBuddy`。

### §2 初版统计口径与旧脚本的差异

旧 `generate.py` 按 (日期, 平台, 模型) 聚合，总量 3.73B / 70 条；初版草稿按每条 usage 事件记一条记录，总量约 3.78B / 26743 条。差异来自记录粒度不同，不是解析错误。后续版本需要明确「请求数」与「记录数」的口径并统一到一处。
