> **迁移说明**：本文从 DevShield 项目原样复制，作为 TokenTally 的工程规范底稿。
> 凡涉及 DevShield 专属技术栈（PyQt6 / YARA / 隔离区 / 进程查杀 / 磁盘树 / 论文答辩）
> 与路径 `H://DevShield` 的条款，均不适用于 TokenTally。**本项目唯一权威是 `docs/design_doc.md`**；
> 仅在通用工程规则（版本号、测试验收、文档编写、打包、多会话协作）范围内参考。

# DevShield AI 工作流索引（唯一入口）

> **这份文件只做索引**：告诉你「去哪找、什么时候改、用哪个工具」，不承载规则正文，也不复述技术细节。
> 规则正文在 `AGENTS.md` 与 `docs/文档编写规则.md`；实现细节在 `docs/技术文档-*.md`；面向用户的操作说明在 `docs/使用手册.md`。
>
> **校对版本**：v1.13.15（2026-11-19）｜版本唯一源 `src/version.py`，本文所说一切版本号以它为准。
> **项目根**：`H:\DevShield`。下文所有路径均相对此根，统一用 `/` 分隔（Windows 与类 Unix 均可读）。

---

## 0. 怎么用（30 秒上手）

```
① 读本文件 §1（分清五类文档）→ ② 查 §3 任务路由表（我这个任务该读哪几份）
→ ③ 只读那几份（用 §7 的省 token 读法）→ ④ 提交前跑 tools/affected_docs.py 对必改清单
→ ⑤ 跑 check_docs 全 PASS
```

**最小读入预算**：接手任何任务，默认只需读 3 份 —— 本文件 + `AGENTS.md` 中对应的一组（A~K）+ 路由表指定的那 1~2 份。
**不要**为了「保险」把 `docs/` 全量读一遍：`devlog.md` 已过万行，整读等于烧掉一次完整任务预算。

### 三条铁律（先记这三条，其余按需查）

1. **动工前 + 交付前**各跑一次 `python tools/check_docs.py`，必须全 PASS（改完代码另跑 `affected_docs.py` 对必改清单）。
2. **版本号只从 `src/version.py` 取**，任何文档里写的版本号都是引用，不是定义。
3. **并行会话**：动工前 `git log -5` + `git status` 核归属，只显式 `git add` 自己的文件，**禁用 `git add -A`**。

### 新会话开场指令（可直接粘贴给任何 AI）

```
本项目 DevShield（静盾），根 H:\DevShield。先读本文件 §0+§3 路由表，按表定位该读哪几份，勿整读 devlog/ISSUES 等大文件。
动工前+交付前各跑 python tools/check_docs.py（须全 PASS，已含索引路径/版本戳/基线/验收清单校验）。
交付按 AGENTS.md H.29 给五项摘要；查「以前怎么改」走 §4 五条路径，勿凭印象。
```

---

## 1. 五类文档，先分清再动笔

| 类别 | 作用 | 代表文件 | 能否手改 | 权威性 |
| --- | --- | --- | --- | --- |
| **规则类** | 规定「必须怎么做」，违反即返工 | `AGENTS.md`、`docs/文档编写规则.md`、`docs/测试验收硬标准.md` | 需谨慎（改规则要用户同意） | **最高**，冲突时以它为准 |
| **台账类** | 记录「发生过什么」（缺陷、变更、日志） | `docs/ISSUES.md`、`docs/CHANGELOG.md`、`docs/devlog.md` | 部分禁止手改（脚本生成） | 事实源，只能追加/按规范改 |
| **设计与需求** | 说明「为什么这样设计、允许怎么调」 | `docs/设计大纲.md`、`docs/design_doc.md`、`docs/requirements_doc.md` | 可改（设计大纲为活文档） | 设计层依据 |
| **说明类** | 告诉人「怎么用、有啥收益」 | `docs/使用手册.md`、`README.md`、`docs/capture_guide.md` | 可改 | 面向用户，不含实现 |
| **论证类** | 论文与答辩材料，固定快照口径 | `docs/thesis.md`、`opening-report.md`、`technical-analysis.md`、`outline.md` | 可改但要保四份同源 | 对外结论 |

> 判定口径：**同一件事只在一类里写全，其它类只引用不复述**（详见 `docs/文档编写规则.md §2.4`）。

---

## 2. 文档地图（全量，按用途分组）

图例：**规则** = 必须遵守；**禁改** = 脚本生成，禁止手改；**活** = 可随时调整。

### 2.1 规则类 ★（必须先读，违反即返工）

| 路径 | 写什么 | 什么时候读 |
| --- | --- | --- |
| `AGENTS.md` | **唯一硬性规定源**：交付流程、工程约束、A~K 十一组红线、版本号规则、打包规范、更新日志/界面文案写作规范、多会话并行规范 | 每个任务开头；改代码/发版/写日志前必查对应组 |
| `docs/文档编写规则.md` | 规则的**说明与分层**：第一部分工程实行（同源/提交/交付/自检/验收/排查/红线），第二部分文档编写（受众三分/清单/写作规范/内容边界/命名/维护触发） | 写或改任何文档前；不确定放哪份文件时查 §2.4 |
| `docs/测试验收硬标准.md` | 测试与验收总纲 §0~§11（A 回归防火墙 / B 验收脚本入库 / D 失败留痕 已转正） | 写验收报告、跑验收、判定「算不算通过」时 |
| `docs/逆向分析流程规范.md` | 逆向对照分析的固定流程（样本选取→行为记录→复刻→实测对比→结论边界） | 做逆向复刻、写逆向技术文档时 |
| `docs/打包规则.md` | WebUI / PyQt 两条发行链路、体积优化边界与构建新鲜度记录口径 | 正式构建、瘦身或核验发行包时 |
| `docs/VERSION_MAP.md` | 版本编号新旧对照与主题阶段划分 | 查「这个旧版本号对应现在哪一版」时 |
| `docs/UI模块编号方案-提案.md` | UI 编号规则（P 页.子视图.模块 / C 组件 / G 全局 / S 样式，方案 D 混合制） | 新增页面/组件、要起 UI 编号时 |

### 2.2 版本与变更（三源同源，缺一即 FAIL）

| 路径 | 写什么 | 约束 |
| --- | --- | --- |
| `src/version.py` | `__version__` + `VERSION_HISTORY`（版本+日期+摘要） | **唯一版本源**；每版必改，新条目在最上 |
| `docs/CHANGELOG.md` | 用户视角变更（改了什么/为什么/怎么验证） | **禁改**，由 `tools/gen_changelog.py` 从 version.py 重建 |
| `docs/devlog.md` | 唯一开发日志：第一部分按日条目（当日插最上）；第二部分 §1~§233 设计取舍/根因/验证/数字 | 当日条目手写；§章节取最大号 +1 |

### 2.3 台账与缺陷

| 路径 | 写什么 | 约束 |
| --- | --- | --- |
| `docs/ISSUES.md` | BUG/UI 台账，五列（编号/版本/类型/内容/状态） | 新增取最大号 +1；状态必填；手改这里 |
| `docs/ENGINEERING_ISSUES.md` | 工程问题规范报告汇总（同编号的修法沉淀） | **禁改**，`tools/gen_issue_report.py` 生成 |
| `docs/reports/功能验收报告-v*.md` | 功能版本六段式验收报告（共 36 份；范本以硬标准 §11 为准） | 新功能交付必出；优化类附前后实测对比表 |
| `docs/reports/打包记录-v*.md` | 每次正式打包的新鲜度与产物记录（源码状态、工具链、时间、哈希、验收） | 正式构建或重打包时 |

### 2.4 设计与需求

| 路径 | 写什么 | 状态 |
| --- | --- | --- |
| `docs/设计大纲.md` | 设计目标与零级约束、8 条原则、四层架构意图、13 条关键决策取舍、四阶段路线、可调整点 vs 红线 | **活文档**；调整记入 §9 调整记录 |
| `docs/design_doc.md` | 总体架构、模块职责、数据流、关键流程（论文「系统设计」素材） | 早期基线材料，架构变了要同步 |
| `docs/requirements_doc.md` | 需求说明：用户画像、FR-x 功能需求表、非功能需求 | 需求增删改时 |
| `docs/ARCH_REFACTOR.md` | 架构重构记录（PyQt6 → Web 栈的动因与过程） | 历史归档，追溯用 |
| `docs/P0_STABILITY_PLAN.md` | 稳定性专项计划（P0 问题清单与处置顺序） | 历史归档 |
| `docs/MEMORY_STRATEGY.md` | 内存控制策略说明（四层栈设计意图与边界） | 改内存相关能力时 |

### 2.5 用户与说明（不含实现细节）

| 路径 | 写什么 | 读者 |
| --- | --- | --- |
| `docs/使用手册.md` | 16 个功能页逐页「解决什么/怎么用/收益/边界」+ 场景速查 + FAQ + 术语表 | 用户、答辩评委 |
| `README.md` | 对外说明：特性、目录结构、安装运行、打包、技术栈 | 外部读者 |
| `ui-poc/README.md` | WebUI 桌面版使用、开发与打包入口说明 | WebUI 开发者 / 发布者 |
| `docs/capture_guide.md` | 抓包使用说明 | 需要网络抓包功能时 |

### 2.6 论文与论证（固定快照口径，四份同源）

**当前正式开题报告**：`毕业论文合集/开题报告（新）.docx`；可编辑正文：`毕业论文合集/开题报告（新）.md`。含总体结构图及三大模块关系图、引用文献与正文对应表；引用来源经过核验，六篇学术论文与一篇 YARA 官方技术文档分开标识。所有旧版论文与开题报告副本封存于 `毕业论文合集/论文（旧）/`。提交和修改以“开题报告（新）”为准。

单独图表（PNG 预览及 SVG 矢量源）位于 `毕业论文合集/图表/`：总体模块结构图、静态检测关系图、动态实时监测关系图、日志审计关系图。

`docs/thesis.md` 与 `docs/opening-report.md` 作为四份论证基线检查所需的 Markdown 快照继续保留；它们不是新版开题报告的提交入口。

| 路径 | 写什么 |
| --- | --- |
| `docs/thesis.md` | 论文正文（含附录 A 版本演进与表 A-1 数据产生阶段） |
| `docs/opening-report.md` | 历史论证基线 Markdown 快照（保留供四份一致性检查，不作为当前开题报告提交入口） |
| `docs/technical-analysis.md` | 技术分析报告（为什么这样选、难在哪、边界在哪） |
| `docs/outline.md` | 论文大纲（章节骨架与写作要点） |
| `docs/对比实验.md` | 对比实验归档（已移出发行版） |
| `docs/figures/ui/v<版本>/` | 论文第 6 章功能展示的**实机截图源**（headless CDP 抓当前版真界面，图号 6-1~6-13 一一对应）；抓图脚本 `_debug/capture_thesis_ui*.py`，改界面后需重抓 |
| `docs/figures/png/` | 论文插图 PNG（注入 docx 用）；图 6-x 由上面的实机截图覆盖，其余为 SVG 转 PNG |

> 四份必须**同一论证基线 + 同一组数字**；改一份就要核另外三份。改完正文必须重出 docx（`build_*_html.py` → `convert_doc.py` → `inject_figures.py`），否则交付的 Word 仍是旧内容。

### 2.7 验收与测试

| 路径 | 写什么 |
| --- | --- |
| `docs/测试验收硬标准.md` | 总纲（见 2.1） |
| `docs/reports/` | 历次功能验收报告（36 份，按版本命名）+ 打包记录 + 安全对标与架构方案专题 |
| `docs/reports/安全对标分析-DevShield-vs-火绒-2026-11-17.md` | 与火绒 6.0.13.0 的安全对标与风险评估（真实样本证据 + 高中低危 + 防护建议 + 逆向规范 8 条改进） |
| `docs/reports/架构重调与病毒库移植方案-vs-火绒-2026-11-17.md` | VARDYHFS 加密实证 + 病毒库移植三路线（内存取证/复用引擎/等价重建）+ 架构重调分层 + 性能优化清单 + 高中低危合规边界 |
| `docs/reports/病毒查杀有效性与误报率测试报告-2026-11-20.md` | 可控静态样本集（EICAR+合成+良性+边界）逐一查杀：7/7 检出、0/7 误报、0/4 误判；真实系统 PE 默认 0/15 误报、社区深度 15/15（印证 opt-in） |
| `tests/acceptance/MANIFEST.md` | **验收套件清单**（脚本/简述/运行方式/版本标记/状态），由 `tools/run_acceptance.py --gen` 生成；条数用 `--check` 核对，脚本本体在 `_debug/`（不入库） |
| `docs/ui_map.json` | UI 编号机器锚点表（203 个模块锚点，含文件+字面字符串，供脚本校验） |
| `docs/UI_MAP.md` | UI 编号人读版（由 `tools/ui_map.py` 生成） |

### 2.8 技术文档（实现细节，五篇）

| 路径 | 写什么 |
| --- | --- |
| `docs/技术文档-磁盘高速枚举与全树常驻.md` | 一次建树 + 内存重排，导航零 IO |
| `docs/技术文档-删除固定成本与自适应清理策略.md` | 删除成本模型、自适应线程、规则匹配清理 |
| `docs/技术文档-Rust下沉-磁盘树与目录统计实测.md` | Rust 扩展下沉的实测收益与边界 |
| `docs/技术文档-ProcessLasso逆向与ProBalance复刻.md` | ProBalance 逆向与分级护栏 |
| `docs/技术文档-五目标逆向复刻.md` | 五个对照目标的逆向复刻方法与结论 |

### 2.9 代码入口（不是文档，但天天要查）

| 路径 | 说明 |
| --- | --- |
| `src/version.py` | 版本唯一源 |
| `src/core/` | 引擎层（约 28 个核心模块，含子模块共 71 个 `.py`）；**零界面依赖** |
| `src/gui/` | PyQt 备用入口（`main_window.py` 体量大，改前先定位到具体类/方法） |
| `ui-poc/src/pages/` | React 功能页（16 个功能页 + 子视图） |
| `ui-poc/src/components/` | 共享组件（布局/表格/浮层/弹窗），**禁止各页内联拼布局** |
| `ui-poc/sidecar/` | 本地 HTTP 服务（`/api/*` 端点；数量以源码为准） |
| `rust_core/` | Rust 扩展（磁盘树、目录统计、进程全表枚举） |
| `rules/` | YARA 规则与哈希黑名单 |
| `src/gui/styles.py` | 6 套预设主题 + 自定义主题（QSS/PyQt 侧） |
| `tools/` | 全部正式脚本（见 §5） |

### 2.10 临时区（**不要当资产，不要引用**）

| 路径 | 说明 |
| --- | --- |
| `_debug/` | 568 个临时脚本（一次性补丁、探针、构建辅助）。只 `grep` 找历史写法，不当作正式工具 |
| `_samples/`、`output/`、`build/`、`dist/` | 样本、中间产物、构建输出；`dist/` 是发行包实况，构建中可能瞬时为空 |
| `quarantine/`、`logs/`、`data/` | 运行期数据，**不入库** |

---

## 3. 任务路由表（我要做 X → 读哪些 → 改哪些）

| 我要做的事 | 先读（顺序即优先级） | 必改 | 工具 |
| --- | --- | --- | --- |
| **接手项目 / 新会话开场** | 本文件 → `AGENTS.md` 交付流程 → `git log -5` + `git status` | — | `check_docs.py` |
| **改功能 / 加功能** | `AGENTS.md` A/D/F 组 + `docs/设计大纲.md §4`（是否动到决策） | `version.py`、`CHANGELOG`(由脚本)、`devlog` 当日、`devlog` §新号、`ISSUES`(若修 bug)、验收报告 | `check_docs` → `gen_changelog` → 启动验证 |
| **修 BUG** | `docs/ISSUES.md` 对应编号 → `docs/ENGINEERING_ISSUES.md` 同类修法 → `devlog` grep 关键词 | `ISSUES` 状态、`ENGINEERING_ISSUES`(脚本)、`version.py`、`CHANGELOG`、`devlog` | `gen_issue_report.py` → `check_docs` |
| **改 UI / 加页面** | `AGENTS.md` I/K 组 + `docs/UI_MAP.md`（找现成编号与模式） | `ui_map.json`(脚本)、`UI_MAP.md`(脚本)、`使用手册`(用户可见变化)、`version.py`、`CHANGELOG`、`devlog` | `ui_map.py` → `ui_smoke_test.py` → `audit_hover.py` → `check_docs` |
| **只改文档 / 论文** | `docs/文档编写规则.md §2.4`（内容该放哪） | `devlog` 当日一条 | `check_docs` |
| **升版本 / 发版** | `AGENTS.md` 版本号规则 + 正式版打包规范 | `version.py`、`CHANGELOG`(脚本)、`devlog` 头部版本、发行包 | `gen_version_info.py` → `build_exe.py` → 发行包校验 |
| **打包** | `AGENTS.md` 正式版打包规范 + `docs/打包规则.md` | 无（产物不入库）；版本号需已就位 | WebUI：`npm run build` → PyInstaller `--clean` → 单 EXE ZIP 校验；PyQt：`tools/build_exe.py --clean` |
| **写验收报告** | `docs/测试验收硬标准.md` + 任一份 `docs/reports/` 范本 | `docs/reports/` 下新增 `功能验收报告-v<版本>.md`（六段式） | 验收脚本按硬标准 §9 |
| **查「为什么这么改」** | `docs/devlog.md` grep → 命中的 §新号整节 | — | `grep -n` |
| **写论文 / 开题 / 技术分析** | `docs/thesis.md` 附录 A（数据产生阶段）→ 要改的四份；当前开题以 `毕业论文合集/开题报告（新）.md` 为准 | 真实来源核验 + 正文引文和文末对应表 + 四份基线口径 + docx 重建 | `_debug/build_*_html.py` → `convert_doc.py` → `inject_figures.py` |
| **改规则本身** | `AGENTS.md` 对应组 + `docs/文档编写规则.md` | 规则文件 + 本索引 §2（如涉及路径） | `check_docs` |
| **新增/移动文档** | 本文件 §1 判定类别 → `文档编写规则 §2.2` | **本文件 §2**、`docs/project_guide.md §1` 地图、`devlog` | `check_docs` |

---

## 4. 「之前改了什么」怎么查（五条路径）

| 维度 | 去哪查 | 怎么查（省 token） |
| --- | --- | --- |
| **按版本** | `docs/CHANGELOG.md`（用户视角）／`src/version.py` 的 `VERSION_HISTORY`（代码视角） | `grep -n "1\.13\." docs/CHANGELOG.md` 定位后只读该段 |
| **按问题编号** | `docs/ISSUES.md`（问题台账）→ `docs/ENGINEERING_ISSUES.md`（修法） | `grep -n "BUG-183" docs/ISSUES.md docs/ENGINEERING_ISSUES.md` |
| **按原因 / 踩坑** | `docs/devlog.md` 第二部分 §1~§233 | `grep -n "关键词" docs/devlog.md`，命中后只读该节 ±40 行 |
| **按功能 / 界面元素** | `docs/UI_MAP.md`（203 个模块锚点）→ 对应 `ui-poc/src/` 文件 | `grep -n "UI-094" docs/UI_MAP.md`，表里已给文件与锚点字符串 |
| **按验收结论** | `docs/reports/功能验收报告-v*.md` | `ls docs/reports/ \| tail` 找最近几份 |

**一次检索模板**（把 4 次整读变成 1 次定位）：

```bash
grep -rn "关键词" docs/ --include=*.md | head -20      # 全库定位（只出文件名+行号）
grep -n "关键词" docs/devlog.md | tail -5              # 日志取最新命中
```

---

## 5. 工具清单（能用什么、什么时候必用）

| 工具 | 用途 | 命令 | 何时必用 |
| --- | --- | --- | --- |
| `tools/check_docs.py` | 文档自检 21 项（台账五列/编号唯一、三源版本一致、章节号唯一、事实口径、汇总收录、UI 锚点、**活文档版本戳 / 论文四份基线一致 / 索引路径存在 / 验收清单一致**） | `python tools/check_docs.py` | **动工前 + 交付前，各一次** |
| `tools/check_index.py` | 校验**本索引**列出的路径是否全部存在（防索引腐烂） | `python tools/check_index.py` | 已被 `check_docs` 第 20 项复用；需单独看 73 条明细时直接跑 |
| `tools/affected_docs.py` | 按改动文件推导**必改文档清单**并**检测漏改**（§6 矩阵的代码版） | `python tools/affected_docs.py`（读 git 改动）/ `… --staged` / `… <文件>…` | 每次改完代码、提交前；有 `[缺失]` 时退出码 1 |
| `tools/run_acceptance.py` | 验收套件**统一入口**：列清单 / 单跑 / 按主题跑 / 跑全部 AUTO / 校验清单漂移 | `--list [KW]` / `--run NAME` / `--topic T` / `--run-all` / `--check` / `--gen` / `--python` / `--list-py` | 回归防火墙、交付前跑既有套件；改过 `_debug/` 脚本后 `--check` |
| `tools/gen_changelog.py` | 由 `version.py` 重建 CHANGELOG | `python tools/gen_changelog.py` | 每次升版本后 |
| `tools/gen_issue_report.py` | 由 ISSUES 重建汇总报告 | `python tools/gen_issue_report.py` | 台账有任何变更后 |
| `tools/ui_map.py` | UI 编号表生成/校验（203 个模块锚点） | `python tools/ui_map.py verify` | 改 UI 结构后 |
| `tools/ui_smoke_test.py` | 界面冒烟（真实窗口 + 窗口级事件投递） | 见脚本头 | 改 UI 后交付前 |
| `tools/audit_hover.py` | 悬停提示静态审计（H1~H3） | `python tools/audit_hover.py` | 改 `data-tip` / 提示文案后，要求 0 命中 |
| `tools/bench_scan.py` | 扫描链路性能基准（可前后对比） | `--rebuild --save` / `--compare` | 改扫描/遍历主路径 |
| `tools/gen_version_info.py` | 生成 exe 版本资源 | `python tools/gen_version_info.py` | 打 WebUI exe 前 |
| `tools/build_exe.py` | 单文件打包 | `python tools/build_exe.py --clean` | 出正式包 |
| `ui-poc/build_desktop.spec` | WebUI 单文件打包配置（含前端资源与当前 FileVersion 生成） | PyInstaller `--clean`，完整命令见 `docs/打包规则.md` | WebUI 正式发行 |
| `ui-poc/package.json` | Vite 前端构建入口 | `npm run build`（工作目录 `ui-poc/`） | 每次重建 WebUI 发行物 |
| `tools/launch_gui.ps1` | 实例生命周期（版本感知） | `-Action start\|stop\|status\|resolve` | 交付看效果；`status` 查 `versionMatch` |
| `tools/update_signatures.py` | 特征库更新（哈希 + YARA） | `--all` / `--mb` / `--yara` | 需要新特征时 |
| `python -m compileall -q src` | 语法体检（比 import 快） | 同左 | 改 `src/` 后先跑 |
| `_debug/build_*_html.py` → `convert_doc.py` → `inject_figures.py` | 论文 docx 构建流水线（md → html → docx → 插图） | 见 `_debug/build_thesis_html.py` 头 | 论文类改动后重出 docx |

> `convert_doc.py` 依赖 docx 插件环境的 edsdk RPC，纯命令行无法独立驱动；没有该环境时，只保证 markdown 源正确并说明 docx 未重建。

---

## 6. 完成动作清单（DoD 联动矩阵，交付前逐项打勾）

> **不用背这张表**：跑 `python tools/affected_docs.py` 会按你的改动文件自动列出必改项，并直接报出 `[缺失]` 的那几条（退出码 1）。下表是它的规则来源，两者不一致时以本表为准并同步脚本 `RULES`。

| 改动类型 | 必须同步 | 校验 |
| --- | --- | --- |
| **运行代码**（`src/`、`ui-poc/src/`、`rust_core/`） | ① `version.py`（`__version__` + `VERSION_HISTORY` 追加）② `CHANGELOG`（脚本重建）③ `devlog` 当日条目 ④ `devlog` §新号（若有设计取舍/踩坑）⑤ `ISSUES`（若修缺陷）⑥ 验收报告（若属功能交付） | `check_docs` → 启动实例 → `error.log`/`fatal.log` 无新增 |
| **纯文档** | ① `devlog` 当日条目（不升版本、不重启）② git 提交 | `check_docs` |
| **新缺陷登记** | ① `ISSUES` 新编号（最大 +1、状态必填）② `ENGINEERING_ISSUES`（脚本重建） | `check_docs` |
| **UI 新增/改名/删除** | ① `ui_map.json`（脚本）② `UI_MAP.md`（脚本）③ `使用手册`（用户可见变化）④ 版本三件套 | `ui_map verify` → `check_docs` |
| **新增/移动/废弃文档** | ① **本文件 §2** ② `docs/project_guide.md §1` 文档地图 ③ `devlog` | `check_docs` |
| **设计路线调整** | ① `docs/设计大纲.md` 正文 + §9 调整记录 ② `devlog` §新号（记录为什么调） | 人工复核红线（§6） |
| **论文类改动** | ① 四份同源（thesis/opening/technical-analysis/outline）② 论证基线与数字口径 ③ docx 重建 | 人工核对 + 四份 grep 同一数字 |
| **发版/打包** | ① 按 `docs/打包规则.md` 选择 WebUI / PyQt 链路 ② 前端与干净构建 ③ 版本资源、ZIP 单 EXE、SHA-256 和 `docs/reports/打包记录-v*.md` 新鲜度记录 | 启动器 `-UseRelease` 版本校验通过；20 秒存活复查 |

**交付回复固定五项**（`AGENTS.md` H.29）：改了什么 / 为什么 / 怎么验证 / 当前版本与实例状态 / 遗留风险。

---

## 7. 省 token 的读法（纪律，不是建议）

### 7.1 大文件黑名单（禁止整读）

| 文件 | 规模 | 正确读法 |
| --- | --- | --- |
| `docs/devlog.md` | 11,102 行 | `grep -n` 关键词 → 只看命中节 ±40 行 |
| `docs/ENGINEERING_ISSUES.md` | 脚本生成，随台账增长 | 只 `grep` 目标编号 |
| `docs/ISSUES.md` | 267 行且持续增长 | 只按编号或关键词定位 |
| `docs/thesis.md` | 长篇成文 | 按 `##` 章节读指定范围 |
| `AGENTS.md` | 16 KB / 92 条规则 | **由 IDE/平台约定全量注入，通常已在上下文**；不要重复请求读入，直接按组号 A~K 取用即可 |
| `_debug/` | 568 个脚本 | 只 `grep` 找历史写法 |
| `src/gui/main_window.py` | 体量大 | 先 `grep -n "class \|def "` 定位再读 |

### 7.2 五条读法纪律

1. **先定位后读取**：`grep -n` 拿行号 → `Read` 带 `offset/limit`，不整文件通读。
2. **按路由表读**：§3 列了几份就读几份，多余的一份不读。
3. **不重复读**：同一会话已读过的内容直接用，不复查（除非文件被改过）。
4. **用脚本代替人肉比对**：想确认「版本/编号/口径一致」，跑 `check_docs`，别逐份对照。
5. **要「全部」时先汇总**：需要「所有 BUG 里未处理的」这类问题的答案，用一条命令汇总成几行，而不是把台账读进来自己在上下文里数。

```bash
# 例：只看未处理项（不读全文）
grep -c "待处理" docs/ISSUES.md
grep -n "待处理" docs/ISSUES.md | head -10
```

---

## 8. 一致性保障（防漂移）

### 8.1 单一权威源（同一事实只在这一处定义，别处只能引用）

| 事实 | 唯一源 | 别处怎么写 |
| --- | --- | --- |
| 版本号 | `src/version.py` 的 `__version__` | 只写引用值，不写「约」「最新」 |
| 版本历史 | `src/version.py` 的 `VERSION_HISTORY` | CHANGELOG 由脚本生成 |
| 硬性规则 | `AGENTS.md` | 其它文档只链接组号（如「见 A.5」） |
| 缺陷编号 | `docs/ISSUES.md` | 汇总报告由脚本生成 |
| UI 编号 | `docs/ui_map.json` | `UI_MAP.md` 由脚本生成 |
| 文档地图 | **本文件 §2** | `project_guide.md` 保留可移植模板版 |
| 文档新鲜度 | 各文档头部的 `校对版本` 戳（论文四份为 `论证基线`） | 自检第 18/19 项据它判定，别处不重复声明 |
| 设计意图 | `docs/设计大纲.md` | 技术文档只讲实现，不重讲取舍 |
| 实测数字 | `docs/技术文档-*.md` / `thesis.md` 附录 A | 其它处引用并标注产生阶段 |

### 8.2 冲突时的优先级

```
AGENTS.md（硬规则）> docs/文档编写规则.md（规则解释）> 本文件（路径与流程）
> 设计大纲（设计意图）> 技术文档 / 论文（结论与数字）
```

发现两份文档说法不一致：**先按优先级判定谁是真源，再改另一份**，不要两边都改成「折中说法」。

### 8.3 三招防漂移

1. **改前改后各跑一次 `check_docs`**：21 项里已有八类硬校验——版本三源、编号唯一、章节号唯一、UI 锚点、**文档版本戳、论文基线一致、索引路径存在、验收清单一致**。
2. **脚本生成的东西绝不手改**：`CHANGELOG.md`、`ENGINEERING_ISSUES.md`、`UI_MAP.md` 三份，手改必被下次生成覆盖。
3. **数字只写一处**：同一数字出现在两份文档时，一份是定义、另一份必须标注「引自 X」。

---

## 9. 换平台 / 换 AI 也能照着做（可移植性）

### 9.1 环境事实（先看这张表，别猜）

| 事实 | 值 |
| --- | --- |
| 操作系统 | Windows 11（部分脚本需 PowerShell 5.1） |
| 项目根 | `H:\DevShield`（换机器只需改这一处） |
| Python | 3.13，虚拟环境 `.venv/Scripts/python.exe` |
| 前端 | `ui-poc/`（Vite + React），`npm run build` 产出 `build-web/` |
| 权限边界 | **用户态，不装驱动、不提权、不注入** |
| 编码 | 全部 UTF-8；含中文的 `.ps1` 必须 UTF-8 **with BOM** |
| 行尾 | 文档多为 CRLF，改文档按字节保留行尾 |

### 9.2 让任何 AI 都能上手的三条写法要求

1. **路径用相对根 + `/` 分隔**：不写带盘符的绝对路径，只写相对根的 `docs/...`、`tools/...`（根在 §0 声明一次）。
2. **命令给双版本**：`python tools/check_docs.py`（通用）／`pwsh -File tools/launch_gui.ps1 -Action status`（Windows 专有）。
3. **每条规则自包含**：不写「按上文说的做」，直接写清条件与动作 —— 换 AI 后没有上文。

### 9.3 平台入口文件（同一行指针，只维护一处内容）

在以下任一平台，把「先读 `docs/AI工作流索引.md`」放进它的入口文件即可，内容只有一行、永不重复：

| 平台/工具 | 入口文件 |
| --- | --- |
| 本项目 / 通用 AGENTS 约定 | `AGENTS.md` 顶部 |
| Claude Code | `CLAUDE.md` |
| Cursor | `.cursor/rules` 或 `.cursorrules` |
| GitHub Copilot | `.github/copilot-instructions.md` |

---

## 10. 本文件的维护

- **什么时候改**：新增/移动/删除任何文档、新增工具脚本、改动 DoD 联动关系时，同步本索引 §2 / §5 / §6 与 `docs/project_guide.md` 文档地图，并记入 `docs/devlog.md`。
- **不要往这里搬内容**：规则写进 `AGENTS.md`，写法规范写进 `文档编写规则.md`，实现写进技术文档。这里只留「路径 + 一句话 + 什么时候用」。
- **改动必记**：本文件变更属于纯文档改动 —— 不升版本，但要在 `devlog.md` 第一部分记一条，并跑 `check_docs`。

| 日期 | 版本 | 变更 |
| --- | --- | --- |
| 2026-11-17 | v1.13.8 | 建立本索引：五类文档划分、全量地图（含代码入口）、12 条任务路由、五条历史查询路径、DoD 联动矩阵、省 token 读法、单一权威源表、跨平台可移植规则 |
| 2026-11-17 | v1.13.8 | 增补机制：`check_docs` 由 17 项扩到 **20 项**（版本戳 / 论文基线 / 索引路径），工具增至 14 个（新增 `check_index.py`）；§11 重排为「已解决 / 存量 / 待建」三档 |
| 2026-11-17 | v1.13.8 | 新增 `tools/affected_docs.py`（DoD 清单 + `[缺失]` 漏改检测），工具 15 个；§0 上手流程与 §6 改为「先跑脚本对清单，表只作规则来源」 |
| 2026-11-17 | v1.13.10 | 按当前台账与实现复核计数、更新验收清单/UI 锚点数量，并同步近期清理功能文档路由 |
| 2026-11-17 | v1.13.10 | `check_docs` 20→**21 项**（新增验收清单一致，复用 `run_acceptance.verify()`）；runner 加 `.venv` 解释器自动选择（`--python`/`--list-py`）；集中实跑盘点历史脚本失效状况 |
| 2026-11-17 | v1.13.13 | 补充 WebUI/PyQt 打包路由、规则和新鲜度记录索引；登记 WebUI README 与构建入口并统一发行说明 |
| 2026-11-19 | v1.13.17 | token 精简：开场指令/铁律1去重、删工具表 4 行重复、修 §7.1「AGENTS 按组读」失效假设、压缩 §11 历史考古（省约 323 tok / 5.3%）；路径零改动 |

---

## 11. 待完善（已知短板与建议，供后续决定）

| # | 短板 | 状态 / 做法 | 成本 |
| --- | --- | --- | --- |
> 历史短板 1~5、8 已由 `check_docs` 第 18/19/20/21 项与 `affected_docs.py` 固化解决，细节见 devlog v1.13.8~v1.13.10 条目，不再在本表复述。仅列仍待决项：

| # | 短板 | 状态 / 做法 | 成本 |
| --- | --- | --- | --- |
| 6 | 索引是给人读的 Markdown，脚本无法消费 | 可增 `docs/doc_index.json`（**未创建**）；收益仅在有第二个工具消费时体现，单机 + AI 协作下建议**暂不做** | 中 |
| 7 | 验收脚本本体未入库（`_debug/` 被忽略） | 已落地路径 2：`tests/acceptance/MANIFEST.md`（154 条）+ `tools/run_acceptance.py`（`--list/--run/--topic/--run-all/--check/--gen`），实跑 PASS/FAIL 两路正确；脚本留 `_debug/`。仍未满足「clone 即可跑」，见硬标准 §10.8 | 中 |
| 9 | 集中实跑历史脚本大量失效（依赖 `sys_api`、等 sidecar 超时） | 已盘点（v1.13.10）：未验证脚本标 `?` 保安全，runner 本体经 `verify_hist`/`verify_cookie` 回归 PASS；结论见 devlog 当日条目 | — |
