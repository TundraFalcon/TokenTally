# 开发日志（TokenTally）

## 2026-11-21

- v0.4.2：精简浮窗尺寸与交互收敛。应用 `applyCompactSize()` 按 `innerWidth*innerHeight/8` 限制面积，宽度固定（180–260px），条目少时高度收缩到 90px 起、允许宽大于高；`snapPos()` 实现 28px 阈值四边吸附，拖动松手与窗口缩放均重新约束并记忆位置；标题区增加「统计图 / 实时统计」切换，URL `?compact=1&view=recent` 可直达实时视图。
- 修复：本地库 `_write_rows()` 原用固定 `.tmp`，二次启动在 H: 盘报 `PermissionError`；改为 `pid + 毫秒` 唯一临时名并在异常时清理。这是实测发现的真实缺陷，不是推测。
- 验证：19 项测试通过，JS `node --check` 通过；无头浏览器截图实测 1280x800 下浮窗约 248x288（约 7% 屏幕面积），宽小于高、切换按钮可见、毛玻璃背景生效。
- 提交：`8f24248 feat(v0.4.2)`
- v0.4.1：精简浮窗模式。主页面 `.wrap` 在 compact 下隐藏，仅保留可拖动浮窗；窗体 `backdrop-filter: blur(16px)` + 半透明底色，柱体分段色保持不透明；拖动位置写入 localStorage。入口：主页面「精简窗」按钮或 `?compact=1`。19 项测试通过，JS 语法检查通过。
- 提交：`b48a2f6 feat(v0.4.1)`
- v0.4.0：$ 单位 + 实时请求消耗 + 可转移本地库。价目来源实测为 Sovyron 价格矩阵（2026-11-21 更新，OpenRouter 列），已录入 `pricing.json` 并在文件头写明来源；缓存价缺失按 0 保守处理。
- 本地库：因 H: 盘 SQLite 关连接后重开写入报 `readonly`（DELETE/MEMORY/WAL/OFF 均实测失败），改用单文件 `tokentally.jsonl` + 临时文件原子替换；`insert/delete/merge` 全部按 fingerprint 幂等。
- 实测真实日志：Codex 51 文件 / 1652 条，WorkBuddy 70 文件 / 25586 条，共 27,238 条、3,849,394,074 tokens、积分 3859.51；库文件约 11 MB。合并自测：同一份库合并 27,238 条全部跳过，新增 0 条。
- $ 单位实测费用：deepseek-v4.1-flash $1.95、hy3 $5.84、gpt-5.6-sol $66.48、glm-5.3-flash $0.39；免费/本地模型显示 $0.00，未定价显示 --。
- 新增 `docs/使用与迁移说明.md`：启动、$ 口径、转移、合并（CLI + API）、常见问题。测试 19 项全部通过。
- 提交：`b48a2f6 feat(v0.4.1)`（与 v0.4.1 同批交付）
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
