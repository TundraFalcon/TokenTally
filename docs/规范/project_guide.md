> **迁移说明**：本文从 DevShield 项目原样复制，作为 TokenTally 的工程规范底稿。
> 凡涉及 DevShield 专属技术栈（PyQt6 / YARA / 隔离区 / 进程查杀 / 磁盘树 / 论文答辩）
> 与路径 `H://DevShield` 的条款，均不适用于 TokenTally。**本项目唯一权威是 `docs/design_doc.md`**；
> 仅在通用工程规则（版本号、测试验收、文档编写、打包、多会话协作）范围内参考。

# 项目指令与文档地图（可整体迁移到新项目）

> **校对版本**：v1.13.15
>
> 用途：把 DevShield 这套「协作约定 + 文档制度 + 踩坑沉淀」抽出来，新建项目时直接复用。  
> 本项目自己的硬性规定以 `AGENTS.md` 为准；路径与任务路由以 `docs/AI工作流索引.md` 为准。本文件是**可迁移模板快照**，其中流程与条目可能落后，复制到其他项目时必须先按目标项目规则复核，不能替代本项目硬规则。
> 路径与更新时机的**唯一权威清单**是 `docs/AI工作流索引.md`。



---

## 0. 一句话

本科毕业设计：面向程序员的低存在感、低误报终端安全工具「DevShield 静盾」。  
技术栈 Python 3.13 + React/Vite + pywebview + sidecar + psutil/yara-python + Rust 扩展 + SQLite（PyQt6 为历史界面入口，可 `-UI qt` 回退），  
Win11 Defender 风格深色无边框 GUI，单文件 exe 分发。

---

## 1. 文档地图（哪份文档在哪、写什么、什么时候更新）

> **权威版**：路径与更新时机的**唯一权威清单**是 `docs/AI工作流索引.md`；本表是可移植到新项目的模板快照，与本项目实况有出入时以索引为准。


| 文件                                                                       | 定位                                                                                       | 写给谁        | 更新时机                        |
| ------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------- | ---------- | --------------------------- |
| `AGENTS.md`                                                              | **协作约定 + A~K 硬性规定**（交付、异常、数据、UI、文档、并行协作等） | 人 + AI 助手  | 每次踩到新坑、或用户返工同一类问题后，**追加一条** |
| `docs/AI工作流索引.md` | **AI 工作流唯一入口索引**：五类文档划分 / 全量文档地图 / 任务路由表 / 工具清单 / 历史查询入口 / 交付联动矩阵 / 省 token 读法 / 单一权威源 | 人 + 任何 AI | 新增或移动文档、新增工具脚本、DoD 联动变化时 |
| `README.md`                                                              | 对外说明：特性、目录结构、安装运行、打包、技术栈                                                                 | 评审/答辩/外部读者 | 功能或使用方式变化                   |
| `ui-poc/README.md` | WebUI 桌面版使用、开发与打包说明 | WebUI 开发者 / 发布者 | WebUI 开发或发行方式变化 |
| `docs/requirements_doc.md`                                               | 需求说明：用户画像、功能需求表（FR-x + 优先级）、非功能需求                                                        | 论文「需求分析」章  | 需求增删改                       |
| `docs/design_doc.md`                                                     | 设计文档：总体架构图、模块职责、数据流、关键流程                                                                 | 论文「系统设计」章  | 架构、模块边界变化                   |
| `docs/使用手册.md` | **使用手册（用户向）**：每功能怎么用、有什么用、收益与边界（不含实现细节） | 使用者 | 功能变化时 |
| `docs/设计大纲.md` | **设计大纲（开发向·活文档）**：设计目标/原则/取舍/路线/可调点与红线 | 开发/评审 | 设计路线调整时 |
| `docs/文档编写规则.md` | **规则索引**：工程实行规则 + 文档编写规则（受众分层 / 内容边界 / 命名） | 人 + AI | 制度或文档体系变化时 |
| `docs/打包规则.md` | WebUI / PyQt 发行链路、体积优化边界与构建新鲜度记录 | 开发 / 发布 | 正式构建、瘦身或核验发行包时 |
| `docs/reports/打包记录-v*.md` | 构建时间、源码状态、工具链、产物哈希与验收结果 | 开发 / 发布 | 每次正式打包后 |
| `docs/outline.md`                                                        | 毕设论文大纲（章节骨架）                                                                             | 自己         | 论文结构变化                      |
| `毕业论文合集/开题报告（新）.docx` / `毕业论文合集/开题报告（新）.md` | 当前开题报告（含总体模块树图、分模块关系图与逐篇文献对应表） | 学生 / 指导教师 | 开题报告内容、结构或引用变化时 |
| `docs/CHANGELOG.md`                                                      | **版本变更**：用户视角「改了什么、为什么、怎么验证」                                                             | 用户/评审      | 每个版本一条（新版本在最上）              |
| `docs/devlog.md` | **开发日志（LOG · 合并版）**：第一部分当日条目的「用户反馈 / 改动 / 验证 / 下一步」；第二部分设计取舍、根因分析、验证手法、数字结论（§编号小节） | 未来的自己 + 答辩材料 | 当日条目插最上；设计章节取最大号 +1 |
| `src/version.py`                                                         | **版本号唯一来源** + `VERSION_HISTORY`                                                          | 代码         | 每版必改；窗口标题/托盘/关于页都从这里取       |
| `build.spec`、`tools/build_exe.py`、`tools/make_icon.py`                   | 打包链                                                                                      | 自己         | 打包需求变化                      |
| `tools/launch_gui.ps1`                                                   | 实例生命周期（计划任务拉起，脱离终端会话）                                                                    | 自己         | 启动方式变化                      |
| `config.yaml`、`rules/`、`state.json`、`devshield.db`、`quarantine/`、`logs/` | 运行期配置与数据（除 config/rules 外均不入库）                                                           | 运行时        | 用户操作产生                      |

**版本联动**：运行代码改动按 `AGENTS.md` 同步版本源、变更日志与开发日志；缺陷台账及验收报告按任务类型补齐。纯文档/注释改动不升版本、不重启实例，但仍要提交并在 `devlog.md` 第一部分记一条。

---

## 2. 交付流程（每个任务点，7 步固定动作）

1. 定位代码：先读 `AGENTS.md` 硬性规定，再定位到具体类/方法（`main_window.py` 体量大，别通读）。
2. 实现改动，顺手补异常护栏与性能上限（见第 3 节 C/F 组）。
3. 自测：语法编译 + 离屏/真实窗口验证 + 数字验收（不是「看着像」）。
4. 升版本：`src/version.py`（`__version__` + `VERSION_HISTORY` 追加一条，新条目在最上）。
5. 同步文档：CHANGELOG（用户视角）、devlog 第一部分（当日条目插最上）、devlog 第二部分（设计+踩坑章节取最大号 +1）。
6. 复核改动归属，只显式暂存本任务文件（禁止 `git add -A` / `git add .`），提交信息按当前 `AGENTS.md` 版本规则填写。
7. **拉起实例给用户看**：先关旧实例再起新的，至少等 20 秒复查进程还活着，  
   标题必须是 `DevShield 静盾 v<当前版本>`，并检查 `logs/error.log`、`logs/fatal.log` 有无新条目。

---

## 3. 通用规则示例（旧版模板，不能替代本项目 `AGENTS.md`）

### A. 交付与实例

1. 一个任务点做完 → 提交 + 同步四份文档 + 自动拉起实例，不等用户问「窗口呢」。
2. 拉起后验证「活着」而非「出现过」：至少等 20 秒用 `Get-Process -Id <pid>` 复查；进程没了就是崩了。
3. 新实例启动前先关掉旧实例，桌面只留一个当前版本；标题必须带当前版本号。
4. 交付前查 `logs/error.log`、`logs/fatal.log` 有无新条目 —— 有就是有回调在抛异常。
5. 纯文档改动不升版本不重启；动了 `src/` 下运行代码就必须升版本 + 同步三份文档。

### B. 崩溃与可观测性

1. 窗口「凭空消失」的默认解释是 **abort**，不是启动失败（PyQt 槽函数未捕获异常 → `qFatal` → 进程 abort，  
   事件日志签名 `Qt6Core.dll` / `0xC0000409`；`pythonw` 没有 stderr，那行 traceback 等于没打印）。
2. `_install_crash_guard()` 不得移除：`sys.excepthook` / `sys.unraisablehook` 写 `logs/error.log` 并继续运行，  
   `faulthandler` 把致命栈写 `logs/fatal.log`。
3. 排查先看证据：Windows 事件日志（Application + pythonw）、`logs/*.log`、进程存活时长；不要先猜代码。

### C. PyQt 踩过的坑

1. `QLinearGradient` / `QRadialGradient` 坐标参数必须 `QPointF`；传 `QPoint` 在 `paintEvent` 里抛 `TypeError` → 直接 abort。
2. 内联样式表不要写裸类型选择器（`QFrame {}` / `QWidget {}`）：`QLabel` 是 `QFrame` 子类，会被一起刷底色，  
   表现为「字后面一块方形色差」。用 `#objectName` 限定，样式放 `styles.py`。
3. 全局 `QWidget { background-color }` 会被文字控件继承；`QLabel / QCheckBox / QRadioButton / QGroupBox`  
   必须显式 `background: transparent`。
4. 表格整体重建会让系统 tooltip 的「已显示」状态残留（悬停详情只弹一次）；这类提示要自绘浮层，  
   显示与否只由悬停状态驱动。
5. 离屏 `grab()` 验证交互会失真：交互与视觉要真实窗口 + `sendEvent` 投递鼠标事件（且投到 `windowHandle()`，  
   不能直投控件，否则绕过冒泡出现「测试通过但真人无效」）。

### D. 数据与用户资产

1. 删除/清理类功能默认只统计 + 干跑，真删必须用户确认；删前 `resolve()` 比路径前缀，防符号链接逃逸。
2. 白名单/信任名单永不清除；性能模式里系统进程与游戏进程不可勾选。
3. 版本号只从 `src/version.py` 取，窗口标题/标题栏/托盘三处同源，不许硬编码。

### E. Windows 脚本

1. 含中文的 `.ps1` 必须存成 **UTF-8 with BOM**（PowerShell 5.1 按 ANSI 解析会语法错）。
2. 杀进程前先校验映像名（`pythonw` / `python`），避免过期 `.run.pid` 指向别的程序时误杀。

### F. 数据正确性（静默错比崩溃更难查）

1. `pyqtSignal` 的类型是 **C++ 类型**：`int` 是 32 位，字节数/计数超 2GB 会被静默截断（236 GB → 4.3 MB）。  
   可能很大的数字（大小、字节数、时间戳）一律用 `object` 透传。
2. 画不出来的 bug 先看 `logs/error.log`，不要先怀疑数据：绘制异常每次重绘抛一次，日志会被同一行刷满。
3. 自绘控件必须自带护栏：`paintEvent` 用 `try/except/finally`（finally 里 `painter.end()`），  
   事件处理套统一装饰器；出错只记日志 + 画布红字提示。
4. 布局/绘制工作量必须有上限（块数上限 + 像素下限 + 时间节流）：每快照全量重算是 O(n²)，  
   几十万文件必卡死；正确做法是后台线程按 5 次/秒节流发快照，前台只画看得见的。
5. 改可视化算法要拿数字验收，不能只看「像不像」：判定函数与铺排函数必须同一套长宽比口径  
   （否则算法以为在铺方块、实际画出 1:36 细长条）；验收看面积误差、最大长宽比、是否铺满、覆盖率。

---

## 4. 常用命令（本项目实测可用）

```powershell
# 实例生命周期（GUI 无控制台、脱离终端会话）
pwsh -File tools\launch_gui.ps1 -Action start   # 起（会先按 .run.pid 关旧实例）
pwsh -File tools\launch_gui.ps1 -Action stop    # 停
pwsh -File tools\launch_gui.ps1 -Action status  # 查（含窗口标题=版本号）
# PowerShell 提示执行策略时先：Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force

# 语法体检（比 import 快，不会触发 GUI）
python -m compileall -q src

# 打包（单文件 exe + 发行文件夹；--clean 彻底重建）
python tools\build_exe.py --clean
python tools\make_icon.py        # 重新生成 assets/devshield.ico（7 尺寸）

# 离屏渲染验证（不会弹窗，自绘控件专用）
$env:QT_QPA_PLATFORM="offscreen"; python _tmp_render.py
# 注意：离屏环境常缺字体，中文/字母会画成方块，属环境问题，别当 bug 修
```

---

## 5. 已验证的技术结论（新项目可直接复用）

- **崩溃语义**：PyQt 虚拟函数/槽里的未捕获异常 = 进程 abort，不是「窗口关掉了」；护栏是必需品不是可选项。
- **信号类型**：`pyqtSignal(int)` 走 C++ 32 位，大数值静默截断 → 用 `object`。
- **QSS**：`setStyleSheet` 作用于整个子树，选择器要带 `#objectName`；文字控件必须透明底色。
- **tooltip**：表格整体重建后系统 tooltip 不再弹第二次 → 自绘浮层。
- **性能**：可视化必须「块数上限 + 像素下限 + 节流」，否则大目录必然卡死（H 盘 6.1 万文件 0.95s 是扫描侧指标）。
- **打包路径双根**：`sys._MEIPASS`（只读资源，退出即删）vs exe 所在目录（可写数据）必须分开，  
  否则打包后 state/db/quarantine/logs 全写进临时目录、退出即丢。
- **控制台隐身**：`pythonw` 无控制台时，子进程是控制台程序（typeperf/nvidia-smi/tasklist）会**新建控制台窗口**闪黑框，  
  必须 `creationflags=CREATE_NO_WINDOW` + `STARTUPINFO(SW_HIDE)`。
- **图标**：Qt 只能写单尺寸 ICO；多尺寸要手拼 ICONDIR + 各尺寸 PNG；16/24px 别放文字。
- **测试**：交互要真实窗口事件投递；纯逻辑（布局/折叠/抽稀）用纯 Python 单测 + 数字断言。

---

## 6. 新建项目起步清单（约 10 分钟）

1. 以目标项目的规则为准；不要直接复制本文件中的旧版条目。本项目硬规则仅维护在 `AGENTS.md`。
2. 复制 `src/version.py` 骨架（`__version__` + `VERSION_HISTORY` + `changelog_text()`）。
3. 复制 `tools/launch_gui.ps1`（计划任务拉起 + `.run.pid` 校验）、`启动/停止.bat`。
4. 复制 `src/core/config.py` 的**双根路径模型**（`RESOURCE_ROOT` / `PROJECT_ROOT` / `_run_hidden`）。
5. 复制 `src/gui/app.py` 的 `_install_crash_guard()` 与自绘控件 `_guard` 装饰器写法。
6. 复制 `build.spec` + `tools/build_exe.py` + `tools/make_icon.py`（改名字与图标文案即可）。
7. 建两份文档：`docs/CHANGELOG.md`、`docs/devlog.md`（当日条目 + 设计与踩坑合一份），首条写「项目初始化」。
8. 第一次提交后立刻验证一次完整链路：起实例 → 标题带版本 → 改一行运行代码 → 升版本 → 同步文档 → 重打包。

---

## 7. 可直接粘贴的「新项目开场指令」

> 这是一个新项目 `<项目名>`，路径 `H:\<项目名>`，技术栈 `<Python/PyQt6/...>`。  
> 请先读 `AGENTS.md`（协作约定与硬性规定），然后：
>
> 1. 每个任务点完成后自动升版本、同步 `src/version.py` + `docs/CHANGELOG.md` + `docs/devlog.md`，并提交 git；
> 2. 每个任务点完成后自动拉起实例给我看效果，先关旧实例、起新实例、等 20 秒复查进程存活并检查 logs；
> 3. 改动前先定位具体类/方法，耗时不放 UI 线程，自绘控件必须有异常护栏与工作量上限；
> 4. 排查问题先看 `logs/error.log` / `logs/fatal.log` 与事件日志，再动代码；
> 5. 每次回复告诉我：改了什么、为什么这么改、怎么验证的、当前版本号与实例 PID。
