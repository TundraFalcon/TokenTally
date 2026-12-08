# TokenTally · 项目接手指南

> **文档卡**｜类型：GUIDE｜适用：TokenTally 当前文档体系（2026-11-21）
> **用途**：当前状态、运行入口与接手边界
> **何时读**：第一次接手项目
> **何时别读**：查全量路径请读 AI 工作流索引
> **关键词**：接手 / 状态 / 启动 / 目录

## 项目现状（2026-11-24）

- 本地优先、只读扫描 AI 客户端日志；Codex / WorkBuddy 为已支持（实测），Claude Code / Gemini CLI / Qwen Code / Cline / Aider 为已支持（测试），其他平台（含 Kimi CLI、DeepSeek）为预留。
- 桌面交付主线为 Rust 原生扫描、存储、HTTP 与 Wry/Tao 窗口；Python 兼容实现用于 CLI 和回归，不是发行构建路径。
- 当前版本 v0.10.0；Rust 版本权威为 `native/Cargo.toml`，`src/version.py` 同步兼容版记录。工作树可能含未提交改动，开始任务必须复查 Git 状态。
- 首次桌面启动自动扫描并弹窗告知本地数据库路径；默认在 exe 同级 `tokentally.jsonl`，设置中可更改。目标库存在时按 fingerprint 合并，原库保留。
- Rust release 采用体积优化、LTO、单 codegen unit、panic abort 与 strip；发行脚本生成版本化目录和 ZIP，两者只含 exe。`dist` 根目录可能包含运行数据，禁止打包时清理或收集。
- 本地库为 `tokentally.jsonl`，可备份与幂等合并；不修改平台原始日志。
- 项目目录已于 2026-11-21 更名为 `H:\TokenTally`；下列命令使用更名后的真实目录。

## 接手顺序

根 `AGENTS.md` → 工程规范 → 工作流索引 → `git status --short` 与 `git log -5 --oneline` → 对应设计或源码模块。不要全读归档规范，不得覆盖在途功能代码。

## 当前运行命令

最新未打包版本统一用根目录脚本启动：它每次都从当前工作树增量编译 `native/target/release`，再拉起 exe；参数原样透传，且不读取 `dist\` 里的成品。

```powershell
Set-Location -LiteralPath 'H:\TokenTally'
.\launch_latest.bat                       # 启动最新源码构建的桌面面板
.\launch_latest.bat --compact --port 8899 # 参数透传
.\launch_latest.bat --check               # 只跑数据自检，不开窗
```

源码与回归（Python 侧仍保留，非交付主线）：

```powershell
python app.py --version
python app.py
python -m unittest discover -s tests -p "test_*.py"
```

Rust 回归与最后打包：

```powershell
cargo test --manifest-path native/Cargo.toml --offline --locked
pwsh -File tools/package_native.ps1
```

最终用户使用方式、数据合并和迁移见 [使用与迁移说明](使用与迁移说明.md)。本次文档迁移不清理本地库、临时库、构建日志或既有工作区改动。
