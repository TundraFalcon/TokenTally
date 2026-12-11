# TokenTally

本地优先的多 AI 平台用量与费用账本。扫描本机 AI 工具的会话日志，把 Token 消耗、缓存命中、请求次数和估算费用汇总成一块实时面板。所有记录只保存在本地单个 `tokentally.jsonl`，支持片段导出、整库合并与分段导入，迁移和备份不依赖云端。

![TokenTally 用量面板](assets/dashboard.png)

> 截图为 v1.2.17 面板，使用脱敏的演示数据，不代表任何真实账户用量；底部「用量热力图」固定展示最近一整年的按日 Token 用量。图中背景为本地自定义壁纸示例（垂直取景拉到最低、卡片不透明度 36%），壁纸不会上传网络。

![TokenTally 精简窗](assets/compact.png)

> 精简窗同样使用脱敏演示数据与同一张本地壁纸，可切换 DAY/YDAY/WEEK/MONTH/TOTAL 时段、按模型/项目/平台分组，并在「统计图 / 实时统计」之间切换。

## 功能

- **扫描够快**：按文件并行 + 增量续扫，冷启动全量扫描约 0.3 秒（93 MB / 5300 条），之后每轮只读新增字节，通常 10 毫秒内；本地库仍是可读的 JSONL，可用 `--bench` 复现分段耗时。
- **八平台汇总**：按各平台本地日志接入 8 个 agent 开发平台，面板「数据源」行按平台标注档位。

  | 平台 | 读取位置 | 状态 |
  | --- | --- | --- |
  | Codex | `~/.codex/sessions/**/rollout-*.jsonl` | 实测 |
  | WorkBuddy | `~/.workbuddy/projects/**/*.jsonl` | 实测 |
  | DeepSeek Harness | `$DSH_HOME/sessions/**/session*.jsonl.zstd`（默认 `~/.dsh`） | 实测 |
  | Claude Code | `~/.claude/projects/**/*.jsonl` | 测试 |
  | Gemini CLI | `~/.gemini/tmp/**/chats/session-*.json*` | 测试 |
  | Qwen Code | `~/.qwen/projects/**/chats/*.jsonl`、`~/.qwen/tmp/**` | 测试 |
  | Cline | 编辑器 `globalStorage/saoudrizwan.claude-dev/tasks/*/ui_messages.json` | 测试 |
  | Aider | `~/.aider/analytics.jsonl`（需 `--analytics-log`） | 测试 |

  `实测` = 本机有真实日志并核对过总量；`测试` = 按公开日志格式实现并有自动化测试覆盖，但本机没有真实日志，字段口径待真机校准，一有日志即自动出现。Kimi CLI（输出侧用量未核实）未接适配器，只提供价目。
- **实时刷新**：增量读取日志末尾，新请求几秒内出现在面板上。
- **用量热力图**：固定展示最近一整年（365/366 天），7 行周一起按天着色，同色系五档，悬停查看当日明细；跟随平台、项目与有效口径筛选，不被上方日/周/月范围裁剪。
- **多维聚合**：按模型、项目、平台切换口径，支持每日柱状图与日/昨日/周/月/全部范围筛选。
- **缓存拆分**：分别统计缓存输入、未缓存输入与输出，给出缓存命中率。
- **费用估算**：按 `pricing.json` 的公开目录价折算美元；日志自带真实成本时优先采用。可选 USD/CNY，按每条记录的日期取 ECB 参考汇率逐日换算，不用新汇率重算历史费用。
- **本地账本**：归一化记录落到单个 `tokentally.jsonl`，可备份、转移、跨设备合并。
- **数据管理**：设置内提供片段导出、合并导入、二次确认清库与存档目录。
- **工作区分类**：按用户指定的工作文件夹优先归类，未命中回退为项目名。
- **桌面窗口**：Rust 原生无边框窗口内嵌 WebUI，主界面右上角固定显示最小化/最大化/关闭控件，四边四角可拉伸；主窗默认不透明，透明度与精简窗独立调节，精简窗随系统深浅主题统一样式。精简窗默认累计今日用量，保留统计图与实时统计，统计图可按模型/项目/平台分组，并在精确 Token 总量下方显示 B/M 近似值；设置可调整统计柱条厚度，费用同时列出 USD/CNY；拖动或缩放后自动吸附到显示器工作区边缘并平滑过渡。
- **本地背景图**：设置中可上传、清除背景图片，拖动预览裁剪画面，调节水平/垂直位置与填充方式；主界面与精简窗共用本地图片和取景偏好，无需上传图片到网络。

## 本地数据与迁移

- **本地数据文件**：归一化记录默认写入单个 `tokentally.jsonl`，可直接复制备份或带到另一台设备；文件不包含平台日志原文。
- **片段导出**：按时间范围、平台、项目或模型导出子集，适合分批归档或只迁移某段用量。
- **分段导入（分离导入）**：可分别导入多个导出片段，也可指定另一个 `tokentally.jsonl` 或 JSON 数组文件。
- **整库合并**：按 `fingerprint` 与现有库、导入批次双重去重；重复记录跳过，不会覆盖已有数据。
- **清库保护**：清空记录前自动备份到存档目录，并写入截止时间，旧日志不会在下次扫描时重新入库。

## 近期更新与修复（v1.2.7–v1.2.17）

相对已发布的 v1.2.6，以下为本轮新增与修复：

- **原生 CLI**：扫描、检查、WebUI、数据库概览与合并迁入 Rust 入口，新增 `--check`、`--dump`、`--dbinfo`、`--web`、`--compact`、`--selftest`；命令行模式附着父终端。
- **精简窗增强**：摘要区在精确 Token 总量下显示 B/M 近似量级；时间段扩展为 DAY/YDAY/WEEK/MONTH/TOTAL；统计图旁可切换模型/项目/平台分组，柱条厚度可调，费用同列 USD/CNY。
- **自定义背景**：设置可上传、清除本地图片，拖动预览调整取景，支持水平/垂直位置与三种填充方式；自动识别背景明暗切换高对比文字，主界面与精简窗分别识别。主窗背景固定于视口，避免卡片展开时缩放。
- **界面动效**：新增轻量进场、悬停、按压与弹窗动效，并尊重系统「减少动态效果」设置。
- **BUG 修复**：精简窗摘要标签缺少 ID 导致统计渲染中断（v1.2.9）；背景文字对比与描边在不同取景/深浅背景下失效（v1.2.12/v1.2.14）；合并导入写入失败却报告成功、批内重复指纹未去重的问题（v1.2.17），现在写入失败会明确报错并校验落盘记录数。

## 技术栈

- 桌面交付主线：Rust + Wry/Tao + Windows WebView2，入口 `native/src/main.rs`。
- Python 兼容实现：保留作旧版浏览器面板与回归对照；发行包及下方 CLI 命令均由 Rust EXE 提供，不需要安装 Python。
- 前端为单文件 `templates/webui/index.html`，无外部资源、无遥测。

## 运行

```bat
:: 启动最新未打包版本（增量编译 native 后运行）
launch_latest.bat

:: 只构建并自检，不打开界面（排查启动问题时用）
launch_latest.bat --check
```

Rust EXE 同时提供原生面板与命令行：

```bat
TokenTally.exe scan --range all --by model --top 12
TokenTally.exe scan --range week --by project --database "D:\TokenTallyData\usage.jsonl"
TokenTally.exe dbinfo
TokenTally.exe merge "D:\backup\tokentally.jsonl" --database "D:\merged\usage.jsonl"
TokenTally.exe web --no-browser --port 8765 --interval 5
```

旧 Python 浏览器面板仍可选用（需自行安装 Python，不属于发行运行路径）：

```bat
python app.py
```

Rust 回归测试：
```bat
cargo test --manifest-path native/Cargo.toml --offline --locked
```

打包发行版（仅含 exe）：
```powershell
pwsh -File tools/package_native.ps1
```

## 数据与隐私

- 只读扫描平台日志，不修改、不移动、不删除源文件。
- 记录默认保存在本地 `tokentally.jsonl`，不上传、不联网、无遥测。
- `tokentally.jsonl`、`settings.json`、`logs/`、`dist/`、`native/target/` 已在 `.gitignore` 中排除，不会进入仓库。

## 目录结构

| 路径 | 说明 |
| --- | --- |
| `native/` | Rust 桌面版源码与构建脚本 |
| `src/` | Python 兼容实现 |
| `templates/webui/` | 单文件 WebUI 模板 |
| `tools/` | 图标生成与打包脚本 |
| `assets/` | 图标与演示截图 |

## 版本

源码与最新发行包均为 v1.2.17，包体记录见 `docs/reports/打包记录-v1.2.17.md`。其中主页面背景取景固定在视口内，卡片背景不透明度默认 50%。公开可下载 Release 为 v1.2.17（见 Releases）。
