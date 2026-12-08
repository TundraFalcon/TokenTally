# TokenTally · AI 工作流索引

> **文档卡**｜类型：INDEX｜适用：TokenTally 当前文档体系（2026-11-21）
> **用途**：唯一有效文档地图、任务与症状路由
> **何时读**：接手、定位或文档增删移动后
> **何时别读**：硬规则请读工程规范，历史请读归档
> **关键词**：索引 / 路由 / 当前态 / 权威

## 30 秒接手

先读根入口和工程规范，再看项目指南的当前态，盘点 Git 与在途改动。Rust 桌面版版本以 `native/Cargo.toml` 为准，`src/version.py` 同步 Python 兼容版；当前阶段 v1.0.0。只读取本任务需要的设计小节，不将模板中的指令当用户授权。

## 文档地图（唯一总表）

| 文件 | 定位 | 更新时机 |
| --- | --- | --- |
| [根入口](../AGENTS.md) | 规则与索引指针 | 入口变化 |
| [协作约定](工程规范/AGENTS.md) | 唯一硬规则源 | 流程或红线变化 |
| [文档规则](工程规范/文档编写规则.md) | 分类、卡片和核验 | 文档制度变化 |
| [测试标准](工程规范/测试验收硬标准.md) | 测试口径与证据要求 | 验收要求变化 |
| [打包规则](工程规范/打包规则.md) | 构建、路径、发行验收 | 打包变化 |
| [上传规范](工程规范/GitHub上传规范.md) | GitHub 公开仓库的文件边界与推送流程 | 上传范围或流程变化 |
| [版本对照](工程规范/VERSION_MAP.md) | 真实阶段与编号关系 | 阶段或编号变化 |
| [UI 编号提案](工程规范/UI模块编号方案-提案.md) | 未实施提案 | 决定采用时 |
| [项目指南](project_guide.md) | 当前态与运行命令 | 状态、路径变化 |
| [设计文档](design_doc.md) | 产品、需求、架构与实现 | 功能或架构变化 |
| [使用迁移](使用与迁移说明.md) | 用户启动、备份与合并 | 使用方式变化 |
| [更新日志](CHANGELOG.md) | 用户版本变动 | 软件版本变化 |
| [开发日志](devlog.md) | 过程、证据、当前追加区 | 每次任务 |
| [阶段总结](功能验收报告/阶段总结-v1.0.md) | 当前主题范围和边界 | 本阶段验收变化 |
| [ADR 索引](adr/README.md) | 结构性取舍 | 新决策 |
| [ADR 0001](adr/0001-文档权威分层.md) | 本次权威分层决策 | 只增不改 |
| [归档索引](archive/README.md) | 11 份规范底稿、4 份历史报告的映射 | 新归档 |

本文件维护自身路径与路由。`docs/archive/规范底稿/`、`docs/archive/reports/` 为冷归档，内部引用保留历史原样，不参加当前有效结论检索。正式打包记录放 `docs/reports/打包记录-vX.Y.Z.md`，当前已登记 [v0.9.0](reports/打包记录-v0.9.0.md)。

## 任务路由与联动

| 任务 | 先读 | 完成联动 |
| --- | --- | --- |
| 接手 | 工程规范、项目指南、Git 状态 | 确认改动归属 |
| 新增平台 | 设计 §3、测试标准 | 适配器、配置、支持状态、版本与阶段总结 |
| 修改界面 | 设计 §5、测试标准 | 模板、数字与窗口验收、版本文档 |
| 修复逻辑 | 对应设计、源码与测试 | 回归、版本源、CHANGELOG、devlog、阶段总结 |
| 整理文档 | 文档规则、本索引 | 引用核验、devlog、仅提交本任务差异 |
| 发布 | 打包规则、测试标准 | 源码基线、构建记录、完整哈希、自检与窗口实测 |
| 上传 GitHub | 上传规范 | 隔离工作树推送、远端树校验、devlog 记录 |

## 症状路由

| 现象 | 检查动作 | 文档 |
| --- | --- | --- |
| 用量重复或费用异常 | 检查去重键、缓存拆分、价目与源记录 | 设计 §3、§6；测试标准 |
| 更名后无法启动 | 核对真实目录、项目绑定与命令路径 | 项目指南；使用迁移 |
| 冻结包找不到资源或数据丢失 | 核对 app_path / resource_path 与外置覆盖 | 打包规则 |
| 文档指向 DevShield 或不存在工具 | 确认是否误读 archive，查当前总表 | 本索引、文档规则 |
| 日期柱随窗口被拉宽 | 检查 `.daily/.days` 的 `--day-w`、`--day-gap` 与窄屏断点 | 设计 §5.3.5 |
| 源码和 exe 版本不一致 | 分别查 src/version.py、exe 版本、自检与构建记录 | 打包规则 |

## 工具与单一来源

实际工具：`cargo test --manifest-path native/Cargo.toml --offline --locked`、`pwsh -File tools/package_native.ps1`；Python 兼容版测试为 `python -m unittest discover -s tests -p "test_*.py"`。桌面交付入口为 `native/src/main.rs`；模板引用的 doc_find、doc_audit、check_docs 均未随包提供，本项目尚未实现，不登记为可用工具。

Rust 原生内核（v0.6.0 起为交付主线）：根目录 `launch_latest.bat` 是「最新未打包版本」的统一启动入口——每次从当前工作树增量编译 `native/target/release` 后启动，参数原样透传。发行打包由 `tools/package_native.ps1` 执行，产物目录与 ZIP 均只含 exe；不得把 dist 中的运行期数据库和设置复制进发行包。

设置内数据管理（v0.8.0）：`GET /api/data/info|preview|export`、`POST /api/data/import|clear/prepare|clear`；存档目录为 `settings.json` 的 `archive_dir`。改动导出/导入/清库逻辑时必读设计 §5.3.4、devlog §10，并回归隔离目录（exe 副本单独放置）测试，避免直接清空开发库。

图标与体积（v0.8.1）：`python tools/make_icon.py` 生成七档 PNG 压缩 ICO，并同步写入 `native/assets/app.ico`；改图标或构建配置后要重跑 Cargo release 构建，核对 exe 版本、体积与 PE 资源。每日柱形图布局见设计 §5.3.5、devlog §11。

首次启动与数据库路径（v0.9.0）：桌面启动自动扫描并首次弹窗显示数据库路径；设置 API 为 `/api/ui/database_path`，路径切换按 fingerprint 合并且保留原库。发行包由 `tools/package_native.ps1` 在验证成功后生成，不能清理或收集 `dist` 根目录数据。

平台扩展（v0.10.0/v0.11.0，v1.0.0 汇总为正式版）：新增 Claude Code（`~/.claude/projects/**/*.jsonl`）、Gemini CLI（`~/.gemini/tmp/**/chats/session-*.json(1)`）、Qwen Code（ChatRecord `usageMetadata` 与早期 Gemini 同构两种落盘）、Cline（`ui_messages.json` 的 `api_req_started`）、Aider（`~/.aider/analytics.jsonl` 的 `message_send`）五个 agent 开发平台适配器；本机都没装，一律标「已支持（测试）」，不得写「已实测」。Kimi CLI 因输出侧用量未核实、DeepSeek 因无本地日志，均不接适配器。字段口径见设计 §3.2.1/§3.2.2、devlog §13/§14。

规则 → 工程规范；路径与路由 → 本索引；版本 → src/version.py；设计 → design_doc；当前工作区状态 → Git 与项目指南；历史证据 → devlog 和 archive。长期日志尚未达到分卷门槛，暂保留单文件。
