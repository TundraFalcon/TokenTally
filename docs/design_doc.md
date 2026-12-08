# TokenTally 设计文档（多平台 Token 用量与费用统计面板）

> **文档卡**｜类型：DESIGN｜适用：TokenTally 当前文档体系
> **用途**：需求、架构与界面设计
> **何时读**：实现或调整功能时
> **何时别读**：路径与任务定位先读 `docs/AI工作流索引.md`
> **关键词**：需求 / 架构 / 数据

| 项目 | 内容 |
|------|------|
| 项目名 | TokenTally（项目文件夹已统一为 TokenTally） |
| 文档版本 | v0.5.6-design |
| 日期 | 2026-11-23 |
| 状态 | v0.5.6 已交付 Windows 单文件 exe（内嵌 WebView + WebUI）；精简模式改为整窗缩放并支持可调半透明，新增界面设置面板与紧凑/舒适密度 |
| 项目根 | `H:\TokenTally`（本文所有路径相对此根，统一用 `/` 分隔） |
| 参考来源 | DevShield `AGENTS.md`、`docs/project_guide.md`、`docs/AI工作流索引.md` 中的通用工程工作流；已按本项目目标重写，非原文照搬 |
| 工程规范 | `docs/工程规范/AGENTS.md` 为唯一硬规则源；路径与任务路由见 `docs/AI工作流索引.md`；旧底稿仅存冷归档 |
| 单一版本源 | `src/version.py` 的 `__version__`；CHANGELOG / devlog / 验收报告均与之同步 |

> 本文只维护产品需求、架构与实现设计。工程规则、测试、打包已按模板分离；旧规范归档，现行路径与权威源见 `docs/AI工作流索引.md`。

---

## 1. 项目定位

**一句话**：本地优先、零上传、跨平台的多 AI 平台 Token 用量与美元费用统计面板。

### 1.1 设计目标

| 目标 | 含义 | 可验证口径 |
|------|------|-----------|
| 简洁 | 单页、无侧边栏、无嵌套菜单；打开即见柱状图 | 首屏内可见筛选器 + 柱状图主体 |
| 高兼容 | Windows 优先，架构不锁死平台；解析层零第三方依赖 | 解析只用标准库；界面/打包层允许 pywebview + PyInstaller |
| 多平台 | 一套统一数据模型接住各平台日志差异 | 新增平台只需加一个适配器文件 |
| 实时 | 日志追加后自动反映到面板 | 增量刷新间隔 ≤ 3 秒，无需手动重开 |
| 可信 | 费用与用量都可追溯到源文件与行 | 每条记录保留 `source_file` + `line_no` |

### 1.2 非目标（明确不做）

- 不上传任何日志或统计结果到云端；不设账号体系。
- 不修改、不重命名、不删除任何平台的原始日志文件（**只读**）。
- 不内置硬编码模型单价，不猜未知模型的价格。
- 不做模型能力评测、不做用量预测（仅做「按日均折算月用量」这一简单外推）。
- 不做插件市场或多用户协同。

---

## 2. 需求清单

| 编号 | 需求 | 优先级 | 验收要点 |
|------|------|--------|----------|
| FR-01 | 自动发现本机主流 AI 平台的会话日志 | P0 | 本机实测 Codex / WorkBuddy 均被发现 |
| FR-02 | 解析为统一记录：日期/平台/模型/请求数/未缓存输入/缓存输入/输出 | P0 | 字段齐全，缺失值记 0 不记 None |
| FR-03 | 按天 / 周 / 月 / 全部四个范围聚合 | P0 | 周以周一为起点，按本地时区 |
| FR-04 | 横向柱状图，按用量降序，条形从左到右延伸 | P0 | 首行用量最大，条形长度与数值成正比 |
| FR-05 | 显示美元费用，模型分开、平台可区分 | P0 | 已定价模型显示金额，未知显示 `—` |
| FR-06 | 半透明浮起视觉，深色极简 | P1 | 见 §5.3 视觉规范 |
| FR-07 | 增量实时刷新 | P1 | 追加日志后 ≤3 秒面板更新 |
| FR-08 | 平台 / 模型 / **项目**筛选与导出 CSV | P1 | 筛选后汇总同步变化 |
| FR-09 | 按项目分类统计（从日志元数据提取） | P0 | 实测 WorkBuddy 目录名与 Codex `cwd` 均可提取 |
| FR-10 | 单文件 exe 交付，WebUI 内嵌 | P0 | 用户只拿到 exe，不分发 .html；双击即见界面 |
| NFR-01 | 解析层零第三方依赖 | P0 | 解析只用 `json/glob/pathlib/csv` 等标准库 |
| NFR-02 | 全 UTF-8，中文界面 | P0 | 含中文脚本按规则编码保存 |
| NFR-03 | 离线可运行 | P0 | 前端资源内嵌进 exe，无外部 CDN、无独立 HTML 文件依赖 |

---

## 3. 数据源：实测结论与适配器设计

### 3.1 本机实测（2026-11-21，只读扫描）

| 平台 | 路径 | 实测结果 | 证据 |
|------|------|----------|------|
| OpenAI Codex | `~/.codex/sessions/**/rollout-*.jsonl` | **可用，51 个文件** | 现有 `generate.py` 已成功解析 51 个会话 |
| WorkBuddy | `~/.workbuddy/projects/**/*.jsonl` | **可用，69 个文件** | 现有 `generate.py` 已成功解析 68~69 个文件 |
| Claude Code | `~/.claude/projects/**/*.jsonl` | **本机无数据**（2026-12-08 复查仍无 `~/.claude`） | v0.10.0 按公开格式实现，标为「已支持（测试）」 |
| Gemini CLI | `~/.gemini/tmp/**/chats/session-*.json(1)` | **本机无数据**（无 `~/.gemini`） | v0.10.0 按公开格式实现，标为「已支持（测试）」 |
| Qwen Code | `~/.qwen/projects/**/chats/*.jsonl`、`~/.qwen/tmp/**/chats/session-*.json` | **本机未安装** | v0.11.0 按公开格式实现，标「已支持（测试）」 |
| Cline | `<编辑器>/User/globalStorage/saoudrizwan.claude-dev/tasks/*/ui_messages.json` | **本机未安装 VS Code / Cursor** | v0.11.0 按公开格式实现，标「已支持（测试）」 |
| Aider | `~/.aider/analytics.jsonl` | **本机未安装** | v0.11.0 按公开格式实现，标「已支持（测试）」；需开启 `--analytics-log` |
| Kimi CLI | `~/.kimi/sessions/<md5(cwd)>/<会话>/context.jsonl` | 本机未安装 | **未实现**：`_usage` 只有输入侧计数，输出侧在 `wire.jsonl` 且格式未核实，等真实样本 |
| DeepSeek Harness | `$DSH_HOME/sessions/**/session.vN.jsonl.zstd`（默认 `~/.dsh`） | **可用，本机 3 个会话**（2026-12-08 装 dsh 0.2.2-rc.5 实测） | v1.0.0 接适配器并标「已支持（实测）」；provider 直报 usage 与 `totalTokens` 自洽校验通过 |
| Kimi / GLM 等 CLI agent | 各自配置目录 | **本机未安装** | `预留`；Kimi CLI 的 `context.jsonl` 只记输入侧用量，等 `wire.jsonl` 格式核实后再接 |
| Cursor / Windsurf / Trae / 通义灵码等 IDE agent | 各自配置目录 | **本机未安装** | `预留`；走 §3.4 的声明式扩展 |

> 支持状态分三档（见工程规范 §2 H），v1.0.0 起在面板「数据源」行按平台逐个显示：Codex、WorkBuddy、DeepSeek Harness 为 `实测`；Claude Code、Gemini CLI、Qwen Code、Cline、Aider 为 `测试`——按公开格式实现并有测试覆盖，但本机没有真实日志，字段口径未校准；其余平台为 `预留`。`测试` 档必须在本文写清口径来源与未校准项，拿到真实日志并核对总量后才升级为 `实测`。

### 3.2 已实测格式

**Codex**（每行一条事件）：

```
type = "turn_context"        → payload.model, payload.turn_id
type = "token_usage_record"  → payload.turn_id, payload.usage,
                               usage.input_tokens / cached_input_tokens / output_tokens
```

关键点：`input_tokens` **包含**缓存部分，未缓存输入必须算 `input_tokens - cached_input_tokens`，否则重复计数。模型从 `turn_id` 关联，取不到时回退到最近一次 `turn_context` 的模型。

**WorkBuddy**：

```
providerData.usage = { inputTokens, outputTokens, totalTokens,
                       inputTokensDetails: [{ cached_tokens }] }
providerData.model = "hy3" / "deepseek-v4.1-flash" / ...
timestamp = 毫秒 Unix 时间
```

关键点：同一条消息可能在多个文件里出现，必须按 `(id, model, totalTokens)` 去重；`inputTokens` 是否含缓存依平台实际字段判断，按 `inputTokensDetails[0].cached_tokens` 拆出缓存后做差。

**DeepSeek Harness**（`$DSH_HOME/sessions/<projectKey>/<sessionId>/session.vN.jsonl.zstd`）：

```
首行  {"type":"session","version":4,"cwd":"...","id":"session-..."}   → 工作目录
其后  {"type":"assistant/message","time":<毫秒>,"data":{
         "turn":1,"step":1,
         "message":{"source":{"provider":"deepseek-official","model":"deepseek-flash"}},
         "usage":{"inputTokens","outputTokens","cacheReadTokens","cacheWriteTokens","totalTokens"}}}
```

关键点：`inputTokens` 是**未缓存**输入，缓存命中单列在 `cacheReadTokens`；实测两轮对话满足
`totalTokens = inputTokens + cacheReadTokens + cacheWriteTokens + outputTokens`
（首轮 6474 = 6472 + 0 + 0 + 2，次轮 6484 = 210 + 6272 + 0 + 2），所以不做差值运算，直接按字段拆。
`cacheWriteTokens` 按输入价计费，并入未缓存输入，与 Claude 口径一致。日志体是若干**独立 zstd 帧**首尾相接
（不是单个 zstd 流），必须先逐帧解压再按行解析：`ruzstd::decoding::StreamingDecoder` 解完一帧即报 EOF，
用 `into_inner()` 取回未消费尾部继续下一帧；尾部撕裂（DSH 自己会修复）时停止并保留已解内容。
会话文件按整份重解析，靠 fingerprint 去重，不做字节偏移续读。

### 3.2.1 已支持（测试）格式：Claude Code 与 Gemini CLI（v0.10.0）

**Claude Code**（`~/.claude/projects/<编码路径>/<会话>.jsonl`，每行一个事件）：

```
type = "assistant"
timestamp = ISO8601（UTC）
cwd       = 该会话的工作目录
message.model = "claude-sonnet-5-5" / ...
message.usage = { input_tokens, output_tokens,
                  cache_read_input_tokens, cache_creation_input_tokens }
```

关键点：`input_tokens` **不含**缓存部分（与 Codex 相反），所以未缓存输入 = `input_tokens + cache_creation_input_tokens`；记录模型没有「缓存写入」字段，写入量按输入价并入 `uncached_in`，1.25x / 2x 的写入倍率尚未展开。`model` 为空的行（`<synthetic>` 占位）跳过；同一条 assistant 消息会被重复写入，按 `(message.id, model, 总量)` 去重，无 id 时用行号兜底。

**Gemini CLI**（`~/.gemini/tmp/<projectHash>/chats/session-*.json`，早期整文档、后来 JSONL）：

```
{"sessionId","projectHash","startTime","messages":[
   {"id","timestamp","type":"gemini","model","tokens"}
]}
tokens = { input, output, cached, thoughts, tool, total }
```

关键点：`input` **已包含** `cached`（与 Claude 相反），先做差；`tool` 计入输入，`thoughts` 按输出价并入 `out`；同一轮次会被写两遍，按 `id` 去重。项目名要由 `~/.gemini/projects.json` 的 hash → 根目录映射还原，映射缺失时记「未归类」，不拿 hash 目录名当项目名。会话文件是整份文档，不能按字节偏移续读：内容一变就整份重解析，靠 fingerprint 去重。

> 两个适配器都按公开格式与第三方解析器实现，本机没有真实日志，字段口径未经实测校准，因此标为 `已支持（测试）`；拿到真实日志后要按 `tokentally.jsonl` 里的原始行数与平台自身 `/stats` 对照，再修正 `uncached/cached/out` 的拆分并升级为 `已支持（实测）`。

### 3.2.2 已支持（测试）格式：Qwen Code / Cline / Aider（v0.11.0）

**Qwen Code**（阿里，Gemini CLI 分支，两种落盘）：

1. 现代 ChatRecord（`~/.qwen/projects/<编码cwd>/chats/*.jsonl`，需开 `--chat-recording`）：
   `{uuid, sessionId, timestamp, type, cwd, model, message, usageMetadata}`，
   `usageMetadata = { promptTokenCount, cachedContentTokenCount, candidatesTokenCount, thoughtsTokenCount, toolUsePromptTokenCount }`。
2. 早期 `~/.qwen/tmp/<hash>/chats/session-*.json(1)` 与 Gemini CLI 逐字节同构，复用 `parse_gemini_as`。

关键点：`promptTokenCount` 含 `cachedContentTokenCount`，先做差；`toolUsePromptTokenCount` 计入输入，`thoughtsTokenCount` 按输出价并入 `out`；`type` 为 `assistant` 或 `message.role` 为 `model` 才算一轮。

**Cline**（VS Code / Cursor / Insiders 扩展）：

`<编辑器>/User/globalStorage/saoudrizwan.claude-dev/tasks/<任务id>/ui_messages.json` 是一个 UI 事件数组，
用量在 `say == "api_req_started"` 条目的 `text` 字段（JSON 字符串）里：
`{tokensIn, tokensOut, cacheReads, cacheWrites, cost}`；时间取条目 `ts`（毫秒）。
模型与工作目录在**同任务**的 `api_conversation_history.json`：第一条带 `model` 的消息给模型，
首条 user 消息里的 `# Current Working Directory (<路径>) Files` 给 cwd。任务目录是整份文档，
每次变化整份重解析。

**Aider**（`~/.aider/analytics.jsonl`，需 `--analytics-log` 开启）：

`{"event":"message_send","properties":{"prompt_tokens","completion_tokens","cost"},"time":epoch}`
每事件记一轮；模型取自事件 `model` 或最近一次 `cli session` 的 `main_model`。
analytics 没有 cwd，项目统一记「未归类」。没开 analytics 日志时**没有**可用数据源——
仓库里的 `.aider.chat.history.md` 只有人类可读的 `Tokens: 12k sent, 1.2k received` 文本行，本轮不做正则兜底。

> Kimi CLI 本轮不接：`context.jsonl` 里的 `_usage` 只记输入侧 `token_count`，输出侧在 `wire.jsonl`，
> 格式未经真实样本核实；只记输入会把费用低估数倍，比不接更糟。

### 3.3 统一记录模型

```
UsageRecord(
    date          : "YYYY-MM-DD"   # 本地日期
    platform      : "Codex" | "WorkBuddy" | ...
    model         : str
    project       : str            # 项目分类，见 §3.5
    requests      : int            # 每条 usage 事件记 1
    uncached_in   : int
    cached_in     : int
    out           : int
    source_file   : str            # 绝对路径，可追溯
    line_no       : int            # 行号
    fingerprint   : str            # 去重键哈希
)
```

- 去重键：`platform + source_file + line_no + model`。WorkBuddy 额外用 `(id, model, totalTokens)` 做二次去重。
- 派生量：`total = uncached_in + cached_in + out`；`hit_rate = cached_in / (cached_in + uncached_in)`。
- 时间一律取本地时区，不做 UTC 转换（与 DevShield 日志口径一致）。
- 大数值用 Python `int` 全程透传；禁止经过 32 位整型通道（DevShield BUG-019 的教训）。

### 3.4 预留适配器（声明式，不虚构支持）

每个平台一个文件 `src/adapters/<name>.py`，实现同一接口：

```
discover() -> list[Path]        # 返回候选日志文件
parse(path) -> Iterator[dict]   # 产出原始 usage 字典
normalize(raw) -> UsageRecord   # 转成统一记录
```

未接入平台只提供骨架 + 注释掉的路径模板；用户可在 `config.json` 里登记自定义路径与字段名映射（`root` 支持 `;` 多根目录与 `${APPDATA}` 占位）。面板「数据源」行按平台显示档位小括号：`实测` / `测试` / `预留`，文件数另列；本机没发现文件的平台收进「未发现：…」，不装作有数据。

### 3.5 项目分类提取（实测可行）

| 平台 | 实测证据 | 提取方式 |
|------|----------|----------|
| WorkBuddy | `~/.workbuddy/projects/` 下目录名为 `h-token totaly`、`h-DevShield`、`c-Users-hp-WorkBuddy-Claw` 等 | 前缀 `h-` / `c-` 表示盘符，按 `-` 切分后取业务末级作为项目名，如 `token totaly`、`DevShield` |
| Codex | `turn_context.payload.cwd` 实测存在，样例值为 `C:\Users\hp\AppData\Local\Temp` | 取 `cwd` 末级目录作为项目名；取不到时记 `未归类` |
| 其他平台 | 未提供项目元数据 | 统一记 `未归类`，不猜测 |

归一化规则：项目名保留原始大小写，去掉盘符前缀与路径分隔符；同一项目在不同平台命名不一致时**不自动合并**，在界面里并列显示，由用户肉眼确认。

---

## 4. 总体架构

```
  ┌──────────────┐   ┌──────────────┐   ┌──────────────┐
  │  Codex 日志   │   │ WorkBuddy 日志│   │ 其他平台日志  │
  └──────┬───────┘   └──────┬───────┘   └──────┬───────┘
         └──────────────────┼──────────────────┘
                            ▼
                   ┌───────────────────┐
                   │  discover + adapter│  ← 只读，不改原文件
                   └─────────┬─────────┘
                             ▼
                   ┌───────────────────┐
                   │ normalize + dedupe│  ← 统一记录 + 指纹去重
                   └─────────┬─────────┘
                             ▼
                   ┌───────────────────┐
                   │  aggregate        │  ← 日/周/月/全部、平台/模型/项目分组
                   └─────────┬─────────┘
                             ▼
                   ┌───────────────────┐
                   │ live + HTTP 本地服务│ ← 127.0.0.1，内嵌 WebUI 资源
                   └─────────┬─────────┘
                             ▲
       2s 增量扫描：字节偏移 + 半行缓存 + 文件清单 30s 缓存，revision 变化才重绘
```

> WebUI 可由本机浏览器或 pywebview 桌面窗口承载；单 exe 交付细则见 `docs/工程规范/打包规则.md`。

### 4.1 模块清单

| 路径 | 职责 |
|------|------|
| `src/version.py` | 版本号唯一源 `__version__` + `VERSION_HISTORY` |
| `src/config.py` | 读取 `config.json`：扫描路径、刷新间隔、Top N、单价表路径 |
| `src/discover.py` | 平台探测与文件枚举，返回「平台 → 文件列表」 |
| `src/adapters/codex.py` / `workbuddy.py` / ... | 平台专属解析 |
| `src/normalize.py` | 字段归一、去重、派生量计算 |
| `src/pricing.py` | 加载 `pricing.json`，计算美元费用，标记未定价 |
| `src/project.py` | 从日志路径元数据提取并归一化项目名 |
| `src/aggregate.py` | 时间范围 / 平台 / 模型 / 项目过滤与分组聚合 |
| `src/live.py` | 增量扫描引擎：字节偏移、半行缓存、文件清单缓存、revision、快照聚合 |
| `src/store_db.py` | 单文件本地库 `tokentally.jsonl`：持久化、恢复、去重、合并（原子替换写入） |
| `src/server.py` | 本地 HTTP 服务（仅 127.0.0.1）：内嵌 HTML、`/api/snapshot`、`/api/refresh` |
| `src/cli.py` | 命令行入口：`scan` / `check` / `web`（实时面板） |
| `templates/webui/` | WebUI 前端源码与构建产物，打包时内嵌进 exe |
| `pricing.json` | 用户维护的模型单价表（USD / 1M tokens） |

### 4.2 关键实现约束

- 扫描在后台线程做，主线程只渲染；默认 2 秒一次，异常收敛到 `last_error`，不中断循环（复刻 token-ledger 的 tick 容错）。
- 增量只读取新增字节；残留半行留到下次补齐；文件被截断时丢弃该文件旧记录并从头解析。
- revision 只在记录新增/移除时递增；前端仅在 revision 或筛选条件变化时重绘，心跳文字单独更新。
- 单个文件读取设大小上限（默认 200 MB），超限跳过并记 WARN，不中断全量。
- 解析失败逐行跳过，不让一条坏记录毁掉整次扫描。
- 本地服务只监听 `127.0.0.1`，HTML 内嵌且无外部资源引用；最终构建时打进 exe，**不向用户交付 .html 文件**。
- 项目名提取失败不得抛异常：记 `未归类` 并写一条 WARN。

### 4.3 Rust 原生内核（v0.6.0）

Python 版功能已完整移植到 `native/`，同一套数据口径用 Rust 重写，交付体积与启动延迟大幅下降。

| 路径 | 职责 | 对应 Python |
|------|------|-------------|
| `native/src/main.rs` | 入口与 CLI（`--check`/`--dump`/`--dbinfo`/`--merge`/`--web`/`--compact`/`--selftest`） | `src/cli.py` |
| `native/src/discover.rs` | 通配符路径发现、绝对化、项目名提取 | `discover.py` / `project.py` |
| `native/src/adapters.rs` | Codex / WorkBuddy 行解析与指纹 | `adapters/` |
| `native/src/store.rs` | 本地库（JSONL 追加写）、增量扫描、快照聚合 | `live.py` / `store_db.py` / `aggregate.py` |
| `native/src/server.rs` | 手写 TcpListener 本地服务，路由与 Python 版一致 | `server.py` |
| `native/src/ui.rs` + `win32.rs` | tao 窗口 + wry(WebView2)，整窗缩放与整窗 alpha | `desktop.py` |
| `native/src/webview2.rs` | 内联 WebView2 加载器，运行时释放并转发导出函数 | — |
| `native/build.rs` | windres 写入图标/版本资源（内置极简预处理器） | `tools/build_exe.py` |

关键约束：

- **指纹不变**：`SHA-1(platform|abspath|line_no|date|model|project|uncached|cached|out)`，WorkBuddy 省略 `project`；新旧库可互读、去重不重算。
- **追加写**：Python 版每次全量重写本地库，Rust 版只追加新记录并单独维护 `*.state.json` 游标，写入成本由 O(全库) 降为 O(新增)。
- **秒开**：启动时若 `*.state.json` 记录的记录数与库行数一致、且文件大小/修改时间未变，则只回放文件尾部 256 KB 重建适配器上下文，不重读历史；Codex 文件若在尾部窗口内没抓到 `turn_context`，自动退回全量解析，保证模型归属不错。
- **单一资源**：HTML/配置/价目表用 `include_str!` 编进二进制；`WebView2Loader.dll` 内联后释放到 `%LOCALAPPDATA%\TokenTally\`，exe 仍是单文件。
- 浮点消抖：快照里 `credit`/`usd` 统一保留 6 位小数，避免 HashMap 求和次序造成两次快照尾数不同。

#### 4.3.1 扫描并发与性能（v1.0.0）

本机真实日志长到 93 MB / 5300 条后，冷启动扫描成为首屏瓶颈。分段基准（`--bench N`）定位到三处，按收益依次改造：

| 环节 | 优化前 | 优化后 | 做法 |
|------|--------|--------|------|
| 落盘序列化 | 187 ms | 125 ms | 跳过 `to_json()` 的 Value 树，`Record::write_json_line` 直接拼字节 |
| 首扫解析 | 串行 483 ms | 并行 263 ms | 按文件动态分片，体积降序排队（LPT），上限 16 线程 |
| 行切分 | 每行 `to_string` | 零拷贝 `&str` | 直接借用读缓冲，省两万次分配 |

- **并行粒度是文件，不是行**：文件内存在 `turn_context` / 文件级项目名 / 前序事件依赖，拆行必须复制上下文并重新去重，容易重复入库；文件间无共享状态（指纹含绝对路径），可以安全并行。
- **只在首扫并行**：首扫时每个文件的 state 都从空开始，与串行语义等价；增量只涉及少量文件，串行更省。
- **结果一致性**：`TOKENTALLY_SERIAL=1` 走单线程路径，用于 A/B 校验与排障；两者在同批日志上记录数与总 token 完全相同。
- **落盘有下界**：同目录裸写 14 MB 实测 487 ms，125 ms 已接近磁盘带宽上限；再压只能改存储格式，会破坏与 Python 版的互读，不做。
- **编档位**：`opt-level` 由 `z` 改 `s`，冷扫 339 → 263 ms，exe 1.25 → 1.38 MB。

---

## 5. 界面设计

### 5.1 信息架构（极简单页）

```
┌──────────────────────────────────────────────────────────────┐
│ TokenTally        数据源：Codex 51 · WorkBuddy 69 · 03:26    │
│ [日] [周] [月] [全部*] [全部平台 ▾] [全部项目 ▾] [刷新]      │
│ 视图：[按模型*] [按项目]                                      │
├──────────────────────────────────────────────────────────────┤
│                                                              │
│  deepseek-v4.1-flash  ████████████████████████  1.23B  $8.42 │
│  hy4-free             ███████████████████       1.02B  $6.11 │
│  hy3                  ████████                  464M   $2.30 │
│  gpt-5.6-sol          ████                      196M   $1.84 │
│  ...                                                         │
│                                                              │
├──────────────────────────────────────────────────────────────┤
│ 合计 3.73B tokens · $18.67 · 命中率 97.3% · 未定价 2 个模型   │
└──────────────────────────────────────────────────────────────┘
```

### 5.2 柱状图规格（核心）

- **方向**：条形从左侧基线向右延伸；按 token 总量**降序**，第一行最大。
- **分组**：默认按模型分行，行内用小色标区分平台；可切换「按项目」或「按平台」分行，各维度口径一致、均按用量降序。
- **堆叠**：`缓存输入（紫） | 未缓存输入（蓝） | 输出（橙）`。因缓存占比极高（本机约 96.7%），提供「仅有效用量」开关，把缓存段收起，只看未缓存 + 输出。
- **数值**：右侧固定两列 —— token 数（K/M/B 缩写）与 USD 费用（两位小数，等宽数字）。
- **数量上限**：默认 Top 20，超出合并为「其他（N 项）」，防止长列表拖慢渲染。

### 5.3 视觉规范（Clinical 参考）

视觉基线来自 `C:\Users\hp\.codex\token-counter\report-all.html#style=clinical`（仅参考视觉，不复制其业务代码）：

| 属性 | 取值 | 说明 |
|------|------|------|
| 页面底色 / 面板 | `--bg:#ffffff` / `--panel:#f7f8fa`，边框 `--line:#e3e6ea` | 亮色为默认，`prefers-color-scheme:dark` 自动切暗色 |
| 文字 / 弱化文字 | `--fg:#14171a` / `--dim:#5b6570` | 暗色模式对应 `#e6e9ee` / `#9aa4b2` |
| 分段色 | 缓存 `#93b4f5`、未缓存 `#2563eb`、输出 `#10b981` | 与 Clinical 报告一致；暗色下降低饱和度 |
| 数据强调 | `font-variant-numeric: tabular-nums`；紧凑密度下数字 20px / 11.5px，舒适密度 23px / 12px | 等宽对齐，便于实时刷新时对比 |
| 浮起感 | 行背景 `rgba(255,255,255,.72)` + `translateY(-1px)` + 静态柔和阴影 | 保留原需求的浮起感；不用毛玻璃、不用渐变动画 |
| 圆角 / 间距 | 紧凑密度：卡片 9px、行 7px、面板间距 10px；舒适密度还原 10px / 8px / 12px | 留白优先，信息密度可调 |
| 字体 | `system-ui, -apple-system, "Segoe UI", "Microsoft YaHei UI", Roboto`，无衬线 | 无 CDN 字体，离线可用 |

> 实时刷新时只更新数字和已变化条形，**不做整页闪烁动画**；状态点用绿/蓝/红表达正常/有新数据/异常。

### 5.3.1 精简浮窗模式（v0.4.2）

- 主页面隐藏，只保留固定定位的小窗；窗内提供两个视图，不显示指标卡、每日趋势和筛选控件。
  - **统计图**：横向降序柱状图（沿用单位、范围与筛选条件）。
  - **实时统计**：最新 8 条请求，显示时间、模型、Token、美元。
  - 标题区两个按钮切换；切换不改变窗宽。URL `?compact=1&view=bars|recent` 可直达。
- **尺寸约束**：宽度按屏幕宽度取一次并固定（180–260px）；窗体面积 `w*h ≤ 屏幕面积/8`。条目多时高度取 `min(自然高度, 36vh, 面积上限)` 且大于宽度；条目少时高度收缩到 90px 起，允许宽大于高，但**宽度不变**。
- **贴边吸附**：拖动松手时若距任一屏幕边 ≤28px 则吸附到该边；窗口缩放后重新约束并吸附。位置与视图存 `localStorage`。
- 窗体背景 `rgba(...,.5~.55)` + `backdrop-filter: blur(14px) saturate(1.3)`；不支持毛玻璃时降为半透明纯色，不影响可读性。
- 柱体分段色保持不透明；窗体圆角 12px、柔和阴影，标题栏可拖动。
- 入口：主页面「精简窗」按钮或 `?compact=1`；浮窗内「返回」恢复主页面。

### 5.3.2 桌面整窗精简与半透明（v0.5.6）

桌面窗口版（exe）的精简模式与网页版不同：不是在同一扇大窗里浮一张小卡片，而是**整扇窗口缩小**。

- **尺寸**：进入精简窗时窗口缩到 320×470（含标题栏，客户区约 304×431），退出时还原进入前的尺寸与位置；进入前是最大化则直接恢复最大化。窗口最小尺寸下调到 300×380，允许小窗手动拉伸。
- **启动模式**：窗口尺寸由 Python 在创建窗口时决定（`run_desktop` 读 `settings.json` 的 `compact`），页面不再在启动时调用缩窗，避免「窗口尚未显示就 SetWindowPos」把窗口压成系统最小尺寸。
- **半透明**：Win32 分层窗口 `WS_EX_LAYERED` + `SetLayeredWindowAttributes(LWA_ALPHA)` 做整窗 alpha；CSS 的 `backdrop-filter` 在 WebView2 里无法穿透到桌面，实测无效，故窗口级 alpha 是唯一可行路径。分层样式加上后保留（退出精简窗时置 255），避免反复切换闪烁。
- **不透明度**：设置面板滑块 55%–100%，默认 88%；拖动实时生效（`apply_alpha`，不落盘），松手写盘。低于 55% 时桌面内容会盖过文字，故作为下限。
- **设置持久化**：`settings.json` 落在 exe/项目根目录，不可写时回退 `%LOCALAPPDATA%\TokenTally\`；pywebview 默认 private_mode 会清空 localStorage，所以偏好必须落盘。字段：`alpha`、`density`、`compact`、`pos`。
- **界面密度**：默认「紧凑」（正文 13px、行高 32px、瓦片 84px、每日图 150px）；「舒适」在 `body.cozy` 下还原 14px / 38px / 190px 等原间距。
- **网页版降级**：无 pywebview 桥接时仍沿用 v0.4.2 的卡片浮窗；卡片背景改用 `rgba(..., var(--alpha))`，滑块只影响卡片不透明度。桥接以「`api.load_settings` 存在」为就绪判据并轮询兜底，防止早期注入的空 api 让设置永不生效。

### 5.3.3 工作区分类子页（v0.7.0）

分类口径由「日志自动推导的项目名」升级为「用户选择的工作地址文件夹优先」：

- 用户在设置面板增删文件夹路径，存到 `settings.json` 的 `workspaces` 数组（最多 50 个，自动去重、正反斜杠归一）。
- 记录保存日志里的原始工作目录 `cwd`（Codex 取 `turn_context.cwd`，WorkBuddy 取项目目录名）。旧库没有该字段时回退到 `project`，因此历史记录照常参与分类。
- 匹配规则：工作目录等于文件夹、位于其子目录、或末段目录名与文件夹末段相同（不区分大小写）即命中；命中后归入该文件夹，否则沿用原 `project`，界面用「工作文件夹 / 项目名兜底」徽标区分。
- 指纹公式不含 `cwd`：新解析不会让旧库记录变成重复项，旧库可以直接用。
- 「打开工作区子页」按钮经 `api.open_workspaces()` 发 `UserEvent::OpenWorkspace`，由 tao 主线程新建一个独立窗口加载 `/?workspace=1`；同一时刻只允许一个子页，关闭后可再次打开。网页版降级为 `window.open`。
- 子页只轮询 `/api/workspaces`，与主面板的 `/api/snapshot` 互不干扰；接口按分组返回 Token、请求数、缓存命中率、积分、费用、平台分布和 Top 5 模型。

### 5.3.4 设置内的 README 与数据管理（v0.8.0）

界面设置面板不再只管外观，README 与全部数据操作收进同一个面板，避免用户去翻外部文件或命令行：

- **README**：可折叠区，说明数据来源、看板/工作区/精简窗用法、数据存放位置与常用命令行参数；桌面与网页版共用同一份模板。
- **存档目录**：`settings.json` 的 `archive_dir`（空值时为 exe 同目录 `archives\`），同时作为导出文件与清空前备份的落点；导出时自动建目录，文件名带范围标签与时间戳，重名自动加序号。
- **片段导出**：`GET /api/data/export` 接受 `range`（all/today/week/month/last7/last30/custom）、`start`/`end` 本地日期、平台、项目、模型名包含匹配；`GET /api/data/preview` 用同一套过滤函数先给条数与 Token 预览。导出首行 `_meta` 记录筛选条件与条数，其余为与本地库逐字段相同的 JSONL，可直接再导入。
- **合并导入**：`POST /api/data/import` 接受文件内容或服务端路径；按 `fingerprint` 与现有库、导入批次内部双重去重，坏行跳过并计数；追加写后 `reload()`，不覆盖既有记录。JSONL 与 JSON 数组都兼容，请求体上限 64 MB，界面另做 50 MB 提示。
- **清空与防回灌**：`POST /api/data/clear/prepare` 发放 180 秒令牌并回报条数/备份目录；`POST /api/data/clear` 要求令牌 + 输入「清空」双确认。服务端先备份本地库，再写 `<db>.cleared.json` 的 `cutoff`（epoch 秒），清空库与内存记录并保留扫描游标。扫描器丢弃 `timestamp < cutoff` 的日志行，因此重启后旧日志不会重新入库；用户仍可主动导入旧备份恢复历史。

### 5.3.5 每日柱形图与单文件体积（v0.8.1–v0.8.2）

- **固定窄条**：每日用量按统计日生成固定宽度列，宽屏 8px / 间隔 4px，窄屏 5px / 2px；日期标签用同一列数与间隔占位，不再用 `flex:1` 均分面板，也不再用 `space-between` 单独排版标签。
- **整体居中**：柱形与日期标签使用相同的 CSS Grid 列宽、间隔、内边距和居中对齐，作为一个日期序列在面板中水平居中；数据列仍逐项对应。
- **图标与资源**：`tools/make_icon.py` 是图标唯一来源，生成七档 PNG 压缩 ICO 并同步写入 `native/assets/app.ico`；`windres` 把图标与版本信息写进 PE 资源。Rust 构建关闭 wry 的 `drag-drop` / `protocol` / `objc-exception` 默认特性，这些能力未被界面使用。
- **版本单一来源**：Rust 运行时版本常量取 `CARGO_PKG_VERSION`，与 `src/version.py`、`Cargo.toml` 同步升版，避免窗口标题、自检输出与发行版本脱节。

### 5.3.6 首次扫描与本地数据库位置（v0.9.0）

- **首次桌面启动**：确保数据库文件可用后执行日志扫描；首次运行完成后弹窗显示新增记录数与实际 JSONL 路径。此提示由桌面主程序触发，`--web` 模式不显示该桌面弹窗。
- **默认位置**：`tokentally.jsonl` 位于 exe 同级目录；用户可在设置输入 `.jsonl` 路径，相对路径按 exe 所在目录解析。路径设置保存在 `settings.json`，exe 目录不可写时回退 `%LOCALAPPDATA%\\TokenTally`。
- **切换规则**：校验扩展名并创建父目录。目标库不存在时复制当前库及游标/清空状态侧车；目标已存在时按 fingerprint 合并。原数据库不删除。切换失败恢复当前库与设置。
- **精简发行**：`tools/package_native.ps1` 读取 Cargo 版本，release 构建后依次验证 `--version`、`--selftest`，再输出版本目录与 ZIP；两者都只包含单个 exe，且同版本产物已存在时拒绝覆盖。

### 5.4 时间范围口径

| 选项 | 起点 | 说明 |
|------|------|------|
| 日 | 今天 00:00 | 本地时区 |
| 周 | 本周一 00:00 | 周一为一周起点 |
| 月 | 当月 1 日 00:00 | 自然月 |
| 全部 | 最早记录日期 | 不做时间过滤 |

---

## 6. 费用计算口径

### 6.1 单价表结构（`pricing.json`）

```json
{
  "currency": "USD",
  "unit": "1M tokens",
  "updated": "YYYY-MM-DD",
  "models": {
    "<model-name>": {
      "input": 0.0,
      "cached_input": 0.0,
      "output": 0.0
    }
  }
}
```

> 数值必须按各平台**官方最新价**填写；本项目不预置未经核实的单价。示例文件只给结构，`input/cached_input/output` 全为 `0.0` 占位并在注释里写明「需替换」。

### 6.2 计算公式

```
cost = uncached_in / 1e6 * price.input
     + cached_in   / 1e6 * price.cached_input
     + out         / 1e6 * price.output
```

### 6.3 未定价处理（硬规则）

- 模型不在单价表里：费用栏显示 `—`，不计入总费用。
- 汇总条必须同时显示「已定价模型数」与「未定价模型数」，禁止把未知价格当 0 混进总额而不说明。
- 单价表变更只改 `pricing.json`，不改代码、不升版本（属于配置数据，记 devlog 一条即可）。

---

## 7. 工程文档入口

工程制度已迁出本文，避免多个权威源：

- [协作约定](工程规范/AGENTS.md)：版本、交付、数据与协作红线。
- [测试验收](工程规范/测试验收硬标准.md)：测试基线与验收指标。
- [打包规则](工程规范/打包规则.md)：单 exe 构建、运行路径与发行验收。
- [工作流索引](AI工作流索引.md)：唯一文档地图、任务与症状路由。
- [项目指南](project_guide.md)：当前工作区状态、项目路径与启动方式。

旧 §7～§12 已拆分；不再引用原条款编号。历史报告与规范仅作冷归档证据。

---

## 13. 路线图

| 版本 | 主题阶段 | 内容 |
|------|----------|------|
| v0.1.0 | 项目初始化 | Git 仓库、本设计文档、现有原型纳入版本管理 |
| v0.2.0 | 数据链路 | Codex / WorkBuddy 适配器、项目分类、统一记录、去重 |
| v0.3.0 | 实时界面草稿 | WebUI（本地浏览器）+ 2 秒增量扫描、横向降序堆叠柱状图、Clinical 视觉、日/周/月/全部、平台/项目筛选 |
| v0.4.0 | 费用与可迁移 | `$` 单位切换、实时请求消耗流、单文件本地库 `tokentally.jsonl`、幂等合并与使用迁移说明 |
| v0.5.0 | 发行与扩展 | 单 exe + pywebview 封装、CSV 导出、更多平台适配器、完整验收报告 |
| v0.5.1 | 发行修复 | 筛选值异常导致偶发空图表：前端参数规范化 + 后端非法值兜底 |
| v0.5.2 | 发行修复 | 切换筛选不立即刷新：强制重绘、忙碌排队补发、精简窗实时流即时拉取 |
| v0.5.3 | 分析下钻 | 项目/平台柱点击展开模型占比（默认折叠），Token/$ 分别显示；修复聚合视图费用显示 |
| v0.5.4 | 软件图标 | 简约三柱递降图标，纯标准库生成七档 DIB ICO，打包内嵌，三处图标统一 |
| v0.5.5 | 图标校准 | 严格复刻简约方案 widget 第一稿：蓝底 #2563eb、圆角 22、三条白条 56/40/24 带圆角 |
| v0.5.6 | 整窗精简 | 精简模式整窗缩到 320×470 并支持 55%–100% 可调整窗半透明；新增设置面板与紧凑/舒适密度 |
| v1.0.0 | 正式版 | 单 exe 发行包、完整验收报告、README 与支持状态公开 |

---

## 14. 文档结构迁移记录

2026-11-21 按用户提供的《工程规范模板包-占位版》调整目录。原 `docs/规范/` 的 11 份底稿移至 `docs/archive/规范底稿/`；4 份逐版验收报告移至 `docs/archive/reports/`，原文不变。现行规则、阶段总结、ADR 与索引按 TokenTally 实况重写，未引入原模板的业务、版本历史或不存在工具。
