# GitHub 上传规范

> **文档卡**｜类型：RULE｜适用：TokenTally 公开仓库 `TundraFalcon/TokenTally`
> **用途**：规定哪些文件可以进入公开仓库、哪些必须留在本地，以及只推送部分文件的操作与校验流程
> **何时读**：任何一次推送到 GitHub 之前（首次上传、补文件、改 README、发版）
> **何时别读**：只在本机提交、不涉及远端时读工程规范即可
> **关键词**：GitHub / 上传白名单 / 敏感数据 / 隔离推送

## 1. 三条原则

1. **只上传程序本身**：能让用户跑起来、看懂、参与构建的东西才进仓库。
2. **不上传本地测试与 AI 文档**：`tests/`、`docs/`、`AGENTS.md`、`.workbuddy/` 属于开发过程与协作记录，不进公开仓库。
3. **只上传用户需要看到的**：打开仓库首页第一眼值得看的内容才留下，其余一律挡在外面。

一句话判定：**「用户拿到这个仓库，要靠它运行程序吗？」** 靠 → 上传；只是本地验证、开发过程或 AI 协作需要 → 不上传。

## 2. 白名单：允许上传

| 路径 | 内容 | 为什么可以 |
| --- | --- | --- |
| `src/` | Python 兼容实现（适配器、聚合、CLI、服务） | 程序本体 |
| `native/`（`src/`、`assets/app.ico`、`vendor/WebView2Loader.dll`、`Cargo.toml`、`Cargo.lock`、`build.rs`、`tools/pp.rs`） | Rust 桌面主线源码与运行依赖 | 程序本体，缺 DLL 无法运行 |
| `templates/webui/` | 单文件前端模板 | 程序本体 |
| `assets/` | 图标与 PNG | 程序资源 |
| `tools/` | `make_icon.py`、`package_native.ps1`、`build_exe.py` | 用户可自行构建发行版 |
| `app.py`、`generate.py` | 入口脚本 | 程序本体 |
| `config.json`、`pricing.json` | 默认配置与目录价 | 运行必需，且不含个人信息 |
| `launch_latest.bat`、`刷新用量面板.bat` | 启动入口 | 用户第一次运行就要用 |
| `README.md` | 简介 | 用户第一眼看到 |
| `.gitignore` | 忽略规则 | 保护后续贡献者不上传数据 |

发布产物（`dist/` 不跟踪）以 GitHub Release 资产形式提供，属于「用户需要看到的」范畴，允许上传 exe/ZIP；但 `dist/` 目录本身、其中的 `settings.json`、`tokentally.jsonl`、WebView2 用户数据目录一律不进仓库。

## 3. 黑名单：禁止上传

| 路径 / 类型 | 内容 | 后果 |
| --- | --- | --- |
| `docs/` 全部 | 设计文档、工程规范、devlog、验收报告、打包记录、ADR、归档 | 暴露内部规范、开发过程与 AI 协作痕迹 |
| `AGENTS.md`、`docs/AI工作流索引.md` | AI 协作入口与硬规则 | 同上，且对用户无意义 |
| `.workbuddy/`、`.claude/` 等 | 会话记忆、项目记忆 | 隐私与内部流程 |
| `tests/` | 本地回归测试 | 用户不需要，属于开发验证 |
| `logs/`、`cache/`、`*.log` | 运行日志 | 可能含真实路径与用量 |
| `tokentally.jsonl`、`*.jsonl.state.json`、`*.db*` | 本地账本与状态 | 真实用量数据泄露 |
| `settings.json`、`archives/` | 用户设置与导出存档 | 个人配置 |
| `dist/`、`build/`、`native/target/` | 构建产物与中间文件 | 体积失控，可由源码重建 |
| `__pycache__/`、`*.pyc`、`.venv/` | 缓存与虚拟环境 | 无意义 |
| `_dbg.bat`、`_cptest.bat`、`_build.log`、`_snapshot.json`、`_demo.html` | 临时调试产物 | 一次性文件，污染仓库 |
| 任何含令牌的文件 | `token.txt`、带 PAT 的脚本或 URL | 凭据泄露，必须立即撤销 |
| 含真实模型名/用量的截图 | 未脱敏的面板截图 | 泄露个人使用情况 |

`.gitignore` 已覆盖账本、设置、日志、`dist/`、`native/target/`、`.workbuddy/`；`docs/`、`tests/`、`AGENTS.md` 属于**跟踪但不上传**，靠推送流程隔离，不靠 `.gitignore`（本地仍需版本管理）。

## 4. 上传前检查

推送前逐条确认：

1. **文件清单**：`git show --stat HEAD` 与 `git diff --cached --name-only`，确认只包含白名单路径。
2. **敏感串**：对待上传文件做一次检索，命中即停——令牌（`ghp_`、`github_pat_`）、绝对路径（`C:\Users\`、`D:\AI_Tools`）、真实库文件名。
3. **README 是否仍是最小版本**：只保留标题与一段简介；技术细节放程序里，不进 README。
4. **截图（若放）**：必须是脱敏演示数据，并在图注声明「演示数据，非真实用量」。

## 5. 只推送部分文件：隔离工作树流程

本地 `master` 承载 `docs/` 等不上传内容，**不要直接 `git push`**，否则会把文档回推到公开仓库。做法是从远端最新状态拉一个临时工作树，只放本次要上传的文件，单独提交后推送：

```bash
# 1. 取远端最新（本机 TLS 吊销检查异常，需跳过校验）
GIT_TERMINAL_PROMPT=0 git -c http.sslVerify=false fetch \
  "https://x-access-token:$TOKEN@github.com/TundraFalcon/TokenTally.git" master

# 2. 在远端基线上开临时工作树，避免带上本地未上传文件
git worktree add --detach "$WT" FETCH_HEAD
cp <本次要上传的文件> "$WT"/
cd "$WT" && git add <文件> && git commit -m "<类型>: <一句话>"

# 3. 推送并清理
GIT_TERMINAL_PROMPT=0 git -c http.sslVerify=false push \
  "https://x-access-token:$TOKEN@github.com/TundraFalcon/TokenTally.git" HEAD:master
cd - && git worktree remove --force "$WT"
```

约束：

- 令牌只经命令行参数临时传入，**不写入 `git remote` 配置、不落文件、不留在提交信息里**；用完提醒用户撤销。
- 需要删除远端文件时，同样在临时工作树里 `git rm` 后提交，不在本地 `master` 上删（本地仍要保留文档）。
- 一次提交只做一件事（补 README、修脚本、删文件），提交信息用 `docs:` / `fix:` / `chore:` 前缀。

## 6. 上传后校验

| 校验项 | 方法 | 期望 |
| --- | --- | --- |
| 远端树不含禁传目录 | `git/trees/master?recursive=1` 后过滤路径 | `docs/`、`AGENTS.md`、`.workbuddy/`、`tests/` 均为 0 文件 |
| 关键文件到位 | 同上，检查 `README.md`、`native/src/main.rs`、`templates/webui/index.html` | 全部存在 |
| 文件内容一致 | `contents/<path>` 取 base64，与本地按行尾归一后比哈希 | 一致 |
| 提交可读 | `commits?per_page=3` | 最新提交信息与实际改动相符 |

校验结果写进 `docs/devlog.md` 当日条目（含远端提交号、文件数），这是本地记录，不上传。

## 7. 常见违规与处理

| 违规 | 处理 |
| --- | --- |
| 把 `docs/` 随本地 `master` 推送上去 | 立即在临时工作树里 `git rm -r docs AGENTS.md` 单独提交并推送，本地保留不动 |
| 账本或截图混入提交 | 立刻删除该文件并清理历史（`git filter-repo` 或重建提交），同时视为数据已泄露，评估影响 |
| 令牌写进 remote URL / 提交 | 撤销令牌、改写 URL、必要时清理历史 |
| 上传 `native/target` 或 `dist` | 删除并确认 `.gitignore` 生效 |
| 远端 README 被改成大段技术说明 | 改回最小简介版本，细节留在本地 `docs/` |

## 8. 边界

- 本规范管「进不进公开仓库」，不管本机提交粒度；本机仍按工程规范提交全部文档与测试。
- 公开仓库只需要三样东西：**能跑的代码、最小 README、可选的发行包**。其余一律留在本地。
- 远端当前仍跟踪 `tests/`（2 个文件），与本规范第 3 条冲突，待下一次推送时一并移除。
