> **迁移说明**：本文从 DevShield 项目原样复制，作为 TokenTally 的工程规范底稿。
> 凡涉及 DevShield 专属技术栈（PyQt6 / YARA / 隔离区 / 进程查杀 / 磁盘树 / 论文答辩）
> 与路径 `H://DevShield` 的条款，均不适用于 TokenTally。**本项目唯一权威是 `docs/design_doc.md`**；
> 仅在通用工程规则（版本号、测试验收、文档编写、打包、多会话协作）范围内参考。

# UI 模块编号方案 · 提案（已决策）

> **决策记录（2026-11-15）**：用户选定 **方案 D 混合制 + 阈值触发维护 + 3 层含横切层**。
> 已落地：`docs/ui_map.json`（150 条）/ `docs/UI_MAP.md`（生成总表）/ `tools/ui_map.py`
> （gen·verify·scan）/ `check_docs.py` 第 17 项 / AGENTS.md §K.33~36。
> 本提案保留作方案论证过程；**日常以 `docs/UI_MAP.md` 与 AGENTS.md §K 为准**。

---

> 目的：你提出任何 UI 修改（如「清理页那个统计条去掉扫光」）时，能**报一个编号直接查表定位**到
> 页面 → 子视图 → 具体组件/文件，不再靠文字描述猜位置；同时新增/修改 UI 模块时按约定维护此表。
> 本文档是**提案**：四套方案细节如下，选定后再生成正式的 `docs/UI_MAP.md` 全量编号表并接入维护流程。

---

## 1. 使用流（选定方案后的日常形态）

```
你：「把 P05.02.03 的扫光去掉」/「清理页结果区的扫光去掉」
  ↓ 查 docs/UI_MAP.md（一张表）
定位：ui-poc/src/pages/CleanPage.jsx → 扫描结果卡 → bar-shine 节点
  ↓ 改动 + 验收
改动分类：
  仅样式/文案/逻辑 → 不动表
  新增/删除/移动模块 → 标记 dirty（改动说明写进当日 devlog 即可）
  ↓ 集中维护触发（见 §5）
python tools/ui_map.py verify → 报漂移 → 人工确认 → 增量更新编号表
```

---

## 2. 现状盘点（2026-11-15 实测，编号的事实基础）

### 2.1 层级结构（真实存在 4 层 + 2 个横切层）

| 层 | 数量 | 事实 |
|---|---|---|
| L1 页面 | **15** | `Sidebar.jsx GROUPS` 五分组：总览(1) / 检测与清理(4) / 实时监控(4) / 规则与审计(5) / 配置(1) |
| L2 页内子视图 | 15+ | `SystemPage` 6 视图、`EnhancePage` 8 页签、`CleanPage` 2 模式、`ScanPage`/`DiskPage` 等另有内部分区 |
| L3 模块块 | ~90 | 每页的 `Card` / 分区 / 弹窗（`Modal`/`confirm`/`ProcViewDialog`/`FolderPicker`） |
| L4 基础组件 | 16 文件 | `ui.jsx`(Bar/Card/Modal/Toggle…)、`KpiCard`、`LiveChart`、`SegmentMotion`、`TooltipLayer` 等 |
| 横切 G 全局层 | 4 | `Sidebar` / `TopBar` / `TooltipLayer` / `MotionLayer` + toast/confirm 体系 |
| 横切 S 样式 | 2 | `styles.css`（主题/磨砂/动效）、`theme.js`（6 预设 + custom） |

### 2.2 页面清单（侧边栏顺序 = 天然稳定序）

| 组 | # | key | 名称 | 文件 | 子视图 |
|---|---|---|---|---|---|
| 总览 | 1 | dashboard | 防护中心 | DashboardPage.jsx | 快捷操作/风险概览等分区 |
| 检测与清理 | 2 | scan | 病毒扫描 | ScanPage.jsx | 扫描主区/插件下载条/深度扫描开关 |
| | 3 | disk | 磁盘分析 | DiskPage.jsx | 分析区/树图/表格/下钻 |
| | 4 | clean | 垃圾清理 | CleanPage.jsx | junk/cdrive 两模式 + 分类筛选 |
| | 5 | enhance | 增强清理 | EnhancePage.jsx | 8 页签：reg/cookie/wipe/custom/vac/schtask/hist/profiles |
| 实时监控 | 6 | perf | 进程管理 | PerfPage.jsx + ProBalancePanel/ProcessRiskPage/AutoRulesPanel | 主表/ProBalance/风险/自动化 |
| | 7 | network | 网络监测 | NetworkPage.jsx | 连接枚举/详情 |
| | 8 | hardware | 硬件信息 | HardwarePage.jsx | CPU/内存/磁盘/显存分区 |
| | 9 | system | 系统治理 | SystemPage.jsx | 6 视图：start/persist/dup/tree/enhance/guard |
| 规则与审计 | 10 | popup | 弹窗拦截 | PopupPage.jsx | 规则列表 |
| | 11 | trust | 信任与隔离 | TrustPage.jsx | 信任名单/隔离区 |
| | 12 | scan-records | 扫描记录 | ScanRecordsPage.jsx | 记录明细 |
| | 13 | alerts | 威胁告警 | ThreatAlertsPage.jsx | 告警列表 |
| | 14 | log | 防护与日志 | LogsPage.jsx | 日志查看/清理 |
| 配置 | 15 | settings | 设置 | SettingsPage.jsx | 主题/透明度/杂项设置卡 |

---

## 3. 四套编号方案

### 方案 A · 分层点号制（纯数字层级）

**规则**：`P{页}.{子视图}.{模块}`，横切层独立前缀。

```
P04        = 垃圾清理页
P04.1      = junk 模式
P04.1.03   = junk 模式下第 3 个模块（如「清理结果卡」）
G1         = 全局层 Sidebar；G3 = TooltipLayer
C07        = 共享组件第 7 个（KpiCard）
S1         = styles.css 样式体系；S2 = theme.js
弹窗不单独占层：编号跟所属模块走，表内「类型」列标注 dialog
```

- 编号**终身稳定**：新页面取下一空号（P16），删除的号**不复用**（表内留 `P09 已删除` 一行防误引）。
- 子视图号 `.1/.2/...` 按页内出现顺序；模块号两位 `.01~.99`。
- 优点：最短（口述/记录成本最低，`P04.1.03` 5 个字符定位到组件）；排序即导航顺序；纯数字不依赖命名约定。
- 缺点：编号本身零语义，**必须查表**才知道是什么；新人接手要先学映射。

**样例（CleanPage 片段）**：

| 编号 | 类型 | 名称 | 文件锚点 | 备注 |
|---|---|---|---|---|
| P04.1.01 | card | 模式与筛选区 | CleanPage.jsx `Card sub=...` | junk/cdrive 切换 |
| P04.1.02 | card | 统计进度卡（bar-shine 扫光） | CleanPage.jsx `clean-scan-bar` | 任务态扫光 |
| P04.1.03 | card | 清理结果列表 | CleanPage.jsx 结果区 | |
| P04.1.04 | dialog | 清理确认弹窗 | `confirm({ title:'确认清理' ... })` | 危险操作二次确认 |

### 方案 B · 语义助记制

**规则**：全大写短码，`页面.子视图.模块`，如 `CLEAN.JUNK.RESULTS`、`SYS.DUP.DIALOG`、`COMP.BAR`、`GLOB.TOOLTIP`。

- 优点：**自解释**——看编号就知道位置，git grep `CLEAN.JUNK` 直接命中源码注释；对「人提需求」最友好。
- 缺点：命名需约定（缩写字典：CLEAN/SCAN/DISK/PERF/NET/HW/SYS/POP/TRUST/REC/ALERT/LOG/SETT/DASH/ENH）；编码长；两位层级不一致时易拼错。

**样例**：`CLEAN.JUNK.SCANBAR` = 垃圾清理 · junk 模式 · 统计进度卡。

### 方案 C · 机器锚定制（脚本全自动）

**规则**：人工**不编号**。`tools/ui_map.py` 扫描 `ui-poc/src`（正则匹配 `<Card title=`、`<Modal`、`options={[{ value:`、`confirm({ title:` 等），自动生成 `docs/UI_MAP.md` + `ui_map.json`：

```
每条记录 = { id: 自动序号, file, line, kind, title(提取的标题文本), page_key }
verify 模式：重扫并 diff —— 新增/删除/行漂移全部报出
```

- 优点：**零维护失真**——表永远和代码一致，行号漂移自动跟进；一次开发永久受益；可直接挂进 `check_docs.py` 做第 17 项门禁。
- 缺点：自动序号在增删后会**变号**（你之前记的 `#42` 下次可能指别的东西）；标题文本 ≠ 你口中的模块名时，对不上号；纯结构扫描不理解嵌套语义。

### 方案 D · 混合制：A 的稳定短码 + C 的机器锚点 + 语义别名（推荐）

**规则**：表结构四合一条目——

```
编号(A 式 P04.1.03) | 语义别名(B 式 RESULTS) | 名称(中文) | 机器锚点(文件 + 源码字符串) | 类型 | 备注
```

- 编号沿用 A：**人工分配、终身稳定**（解决 C 的变号问题）；
- 每行挂**机器锚点**（文件 + 能 grep 到的唯一字符串，如标题文案/组件名），`tools/ui_map.py verify` 校验锚点仍存在、报漂移（解决 A 的「改名后失联」问题）；
- 语义别名给 grep 与口述用（解决 A 的零语义问题）；
- 你提需求时**三种引用都认**：编号（`P04.1.03`）、别名（`清理页结果区`）、甚至中文俗称（表内名称列模糊匹配）。

### 3.5 四案对比

| 维度 | A 数字分层 | B 语义助记 | C 机器生成 | D 混合（荐） |
|---|---|---|---|---|
| 编号长度/口述 | ★★★ 最短 | ★★ 长 | ★ 不定 | ★★★ 短 |
| 自解释性 | ★ 查表 | ★★★ | ★★ 标题即语义 | ★★★ 三通道 |
| 编号稳定性 | ★★★ 终身 | ★★★ | ★ 会变号 | ★★★ 终身 |
| 防失真（改名/重构） | ★★ 靠人工 | ★★ 靠人工 | ★★★ 自动 | ★★★ verify 校验 |
| 初建成本 | 中（人工编 90 行） | 中+命名约定 | 低（脚本跑一遍） | 中（脚本打底 + 人工校号） |
| 长期维护成本 | 低 | 中 | ★★★ 近零 | 低（dirty 集中制） |
| 接入门禁 | 可 | 可 | ★★★ 原生 | ★★★ verify 挂 check_docs |

**推荐 D**：你口述任一形式都能定位；重构改名时 verify 会主动提醒补锚点；编号永不重排。

---

## 4. 各方案的落地工作量

| 方案 | 初建 | 新增脚本 | check_docs 挂钩 |
|---|---|---|---|
| A | 人工写全表 ~90 行 | 无 | 校验编号唯一（16+1 项） |
| B | 同上 + 缩写字典 | 无 | 同上 |
| C | 跑一遍 `ui_map.py gen` | `tools/ui_map.py`（~150 行） | verify 直接挂 |
| D | `gen` 打底 + 人工定号校别名 | `tools/ui_map.py`（verify + gen --diff） | verify 挂 |

---

## 5. 维护机制（四案通用，重点优化「不必即时维护」）

### 5.1 什么改动需要登记（dirty 判据）

| 改动 | 登记？ |
|---|---|
| 样式/文案/交互逻辑/bug 修复（模块仍存在） | **否** |
| 新增 Card/弹窗/页签/页面 | 标 dirty（+1 行占位：`P07.3 新增 待编`） |
| 删除模块 | 标 dirty（原编号标「已删除」不复用） |
| 模块移动（页面间搬家） | 标 dirty |
| 页面级新增/删除（L1 层） | **立即登记**（影响编号空间，等不得） |

dirty 记录方式：在当日 devlog 条目尾部写 `UI-MAP dirty: +P07.3, -P04.1.02`（一行，随手），不单独开流程。

### 5.2 集中维护触发条件（满足其一即做，平时不碰）

1. dirty 累计 **≥ 5 项**；
2. 距上次维护 **≥ 14 天**且有 dirty；
3. **大改动收口时**（新增页面/架构级 UI 变更/功能验收报告交付前——验收报告要引用编号，表必须是新的）;
4. `ui_map.py verify` 报锚点漂移 ≥ 3 处（挂进 check_docs 后会自动拦）。

### 5.3 集中维护动作（一次 10 分钟内）

```
python tools/ui_map.py verify      # 机器报：漂移/待编/已删
→ 人工确认（新模块分配下一空号）
→ 更新 docs/UI_MAP.md + gen 重建锚点
→ check_docs 17 项全 PASS → 提交（纯文档改动：不升版本，走 A.5）
```

---

## 6. 选定后的落地步骤（约一次会话完成）

1. `tools/ui_map.py`：`gen`（扫描生成底表）/ `verify`（校验锚点）两模式；
2. 生成 `docs/UI_MAP.md` 全量编号表（四层 + 横切层，L1/L2 层全量，L3 层按页分组全量，L4 组件层全量）；
3. `check_docs.py` 增加第 17 项：UI_MAP 锚点校验（FAIL 即文档与代码失联）；
4. AGENTS.md「协作约定」补一小节：编号引用规则 + dirty 判据 + 维护触发条件；
5. 全量跑一次 verify + check_docs 17/17 → 提交（纯文档+工具，不升版本）。

---

## 附：决策点小结（需要你拍板的）

1. **方案**：A / B / C / D（我推荐 D）；
2. **层级深度**：3 层（页面.子视图.模块）够用，还是要把共享组件/全局层也编入（D 案默认含）；
3. **弹窗归属**：跟所属模块走（推荐，不单独编号）还是独立一层 `D01~`；
4. **维护节奏**：§5 的阈值（dirty≥5 / 14 天 / 大改动 / verify≥3 漂移）是否认可，或改成「每版本必更」。
