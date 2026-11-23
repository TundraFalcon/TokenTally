# TokenTally · 项目接手指南

> **文档卡**｜类型：GUIDE｜适用：TokenTally 当前文档体系（2026-11-21）
> **用途**：当前状态、运行入口与接手边界
> **何时读**：第一次接手项目
> **何时别读**：查全量路径请读 AI 工作流索引
> **关键词**：接手 / 状态 / 启动 / 目录

## 项目现状（2026-11-21）

- 本地优先、只读扫描 AI 客户端日志；已实测 Codex / WorkBuddy，其他平台不宣称支持。
- Python 标准库解析 + 原生 WebUI + 本地 HTTP + pywebview；Windows 优先，单 exe 分发。
- 源码版本 v0.5.0，既有 Git 最新版本 v0.4.2（`d8938d5`）。工作区已有 v0.5.0 功能改动，不能视为已提交发行基线。
- `dist/TokenTally.exe` 已存在；历史自检和窗口验证见 devlog。本次整理不重启、不重打包。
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
python tools/build_exe.py --selftest
```

最终用户使用方式、数据合并和迁移见 [使用与迁移说明](使用与迁移说明.md)。本次文档迁移不清理本地库、临时库、构建日志或既有工作区改动。
