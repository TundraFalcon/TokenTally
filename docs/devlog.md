# 开发日志（TokenTally）

> **文档卡**｜类型：LOG｜适用：TokenTally 当前文档体系
> **用途**：当前追加记录与历史开发证据
> **何时读**：接手或追溯过程时
> **何时别读**：路径与任务定位先读 `docs/AI工作流索引.md`
> **关键词**：日志 / 当前态 / 证据

## 2026-12-08

- 体积精简（同日追加）：exe 1.384 → 1.201 MB。三处改动：① 内嵌资源（HTML 75.5 KB + `pricing.json` 10.6 KB + `config.json` 1.3 KB = 87.4 KB）在 `build.rs` 里用 `ruzstd` 压成单帧写进 OUT_DIR，运行时首次取用解压并缓存在 `OnceLock`，`.rdata` 少了约 52 KB；② `ruzstd` 改 `default-features = false`，去掉帧校验用的 `twox-hash`；③ `opt-level` 回到 `z`。另把 WebView2 用户数据目录从 `<exe>.exe.WebView2` 挪到 `%LOCALAPPDATA%\TokenTally\WebView2`——实测启动后 exe 旁不再新建目录，`LOCALAPPDATA` 下首次运行约 10 MB，而此前 `dist` 里该缓存能涨到 49 MB（其中单个 `GrShaderCache/data_3` 就有 4.01 MB，用户看到的「4M 变大」就是它）。
- 代价：`z` 档全量扫描 287 ms，比 `s` 档 263 ms 慢约 9%；`s` 档体积 1.384 MB，比现在多 183 KB。取体积优先。
- v1.0.0 正式版：把五个 `测试` 档平台真正落地到面板——`file_status` 改为返回 (平台, 文件数, 档位)，`adapters::support_tier` 统一分档（Codex/WorkBuddy = 实测，Claude/Gemini/Qwen/Cline/Aider = 测试，其余 = 预留）。前端数据源行显示「平台（档位）文件数」，未发现文件的平台收进「未发现：…」，README 区补档位说明。
- 配置与价目：`pricing.json` 增加 22 个 Qwen、9 个 Kimi 模型（取自本机 cc-switch 价目表），总条目 94；`config.json` 七个平台全部启用。
- 验收：`cargo test` 23 项全通过（新增 `qwen_cline_aider_scan_end_to_end` 与 `multi_root_platform_collects_all`），其中端到端覆盖三个新平台的发现、解析、入库、去重与档位；Python `unittest` 22 过 1 修——`test_real_logs` 的 1e9 阈值因平台裁剪历史日志（现存 38 文件、4929 条、5.66 亿）改为 1e8，只防解析崩坏，不锁死体量。
- 已知：本机仍未安装 Qwen Code / Cline / Aider，`测试` 档口径未与真机 `/stats` 校准。

- 文档：详细 README 已上传公开仓库（远端曾再次出现 `6d90007 Delete README.md`）。截图从 `docs/images/` 移到 `assets/dashboard.png`，README 引用同步改 `assets/dashboard.png`，`版本` 章节去掉指向 `docs/CHANGELOG.md` 的死链；远端提交 `a51e58a docs: 恢复详细 README 并附图`，README 3476 字节与本地逐字节一致，图片 118,901 字节、raw 地址返回 200。仍遵守上传规范：`docs/`、`tests`、`AGENTS.md` 未进入公开仓库。
- 文档：按用户要求恢复原版详细 `README.md`（回滚 `faee7da` 的精简，取 `59e82fa` 版本，3540 字节，含功能、本地数据与迁移、技术栈、运行、隐私、目录结构、版本章节与脱敏截图）。远端 `master` 的 README 已是详版（3282 字节，无截图行与 `docs/CHANGELOG.md` 链接），无需再推送。纯文档改动，不升版本。
- 规范：新增 `docs/工程规范/GitHub上传规范.md`，明确公开仓库只收「程序本身 + 最小 README + 可选发行包」，`docs/`、`AGENTS.md`、`.workbuddy/`、`tests/`、账本与构建产物一律不上传；配套白名单/黑名单、上传前检查、隔离工作树推送流程、远端树校验与违规处理。索引总表与任务路由同步登记。纯文档改动，不上传、不升版本；远端仍跟踪 `tests/` 2 个文件，与本规范冲突，留待下次推送时移除。
- 文档：根 `README.md` 按用户要求精简为仅保留项目简介一段，删除功能、数据迁移、技术栈、运行、隐私、目录结构与版本等章节及截图引用；远端仓库同步为同一版本，`docs/` 仍不进入公开仓库。纯文档改动，不升版本。
- 文档：新增仓库根 `README.md` 与 `docs/images/dashboard.png` 演示截图，用于 GitHub 仓库首页说明。截图由当前 WebUI 渲染脱敏演示数据得到，不含真实用量；纯文档改动，不升版本。
- 修复 `launch_latest.bat`：MinGW binutils 改为自动探测（PATH → 常见安装目录 → `D:\AI_Tools\03_*` 通配，保持脚本 ASCII）；`rustc --print sysroot` 在 UTF-8 代码页下捕获，并把 8.3 短路径经 `RUSTFLAGS=--sysroot=` 传给链接器，绕开 GNU ld 无法解析中文目录的问题；构建改到关闭旧实例之前，失败时不再误杀正在运行的窗口。实测全量构建 1m52s、增量 0.47s，`--version` 与无参启动均正常。此改动只涉及开发入口，不升版本。
- 文档：README 首段与新增「本地数据与迁移」章节明确本地单文件 `tokentally.jsonl`、片段导出、分段（分离）导入、整库合并去重与清库保护；GitHub 仓库 About 简介同步为「本地优先的多 AI 平台用量与费用账本：数据存于单个 tokentally.jsonl，支持片段导出、整库合并、分段导入与自动去重」。纯文档改动，不升版本。
- 发行：v0.9.0 首次发布为 GitHub 正式版（非草案、非预发行），基线 `d619f9b`。复用 `dist/TokenTally-v0.9.0.zip`（574,115 bytes，SHA256 `132D89BB…09D3`）与同名版本目录 exe（1,169,920 bytes，SHA256 `FF28985D…BD626`），未重建、未覆盖 `dist` 根数据。
- 验收：`--version` 输出 `TokenTally v0.9.0`、`--selftest` 退出码 0；ZIP 仅 1 个 exe 且解压哈希与版本目录一致；隔离空目录运行解压 exe，8 秒内生成 `settings.json`、`tokentally.jsonl`（2,023,085 bytes）与状态文件，进程存活，未触碰开发库。窗口标题、首次提示与图表未做目视验收，已在打包记录登记为遗留项。
- 记录：新增 `docs/reports/打包记录-v0.9.0.md`，登记基线、双产物哈希、验收证据与边界；索引中「尚无此类记录」的临时说明同步失效。
- 未纳入：工作树既有未提交改动（`native/src/store.rs` 近 12 个月活动热力图后端与 4 项测试、`launch_latest.bat` 工具链探测加固、删除 `刷新用量面板.bat`）不属于 v0.9.0 基线，热力图前端尚未接入，本轮不提交、不发行。
- v0.10.0 平台扩展：用户要求「增加其他主流平台支持 deepseek gemini」并要求一并接 Claude。先做本机证据盘点：`~/.claude`、`~/.gemini` 均不存在；`~/.cc-switch/cc-switch.db` 的 `proxy_request_logs` 970 行全部是 `_codex_session` / `_workbuddy_session` 回灌，`providers` 虽登记 `claude-official` / `gemini-official` 但无请求记录；DeepSeek 无任何客户端目录或本地日志。据此确认三个平台都没有可实测数据。
- 口径：用户选择「按公开格式实现」与「DeepSeek 暂不做适配器，只补价目」，随后要求把「无真实日志不得标已支持」的旧规则改为三档状态，两个新平台直接标「已支持（测试）」。适配器按公开格式与第三方解析器实现（Claude `message.usage` 四计数器；Gemini `messages[].tokens` 五计数器、input 含 cached、同一轮次写两遍），本机无真机日志。
- 实现：`adapters.rs` 新增 `ClaudeState` / `GeminiState` 与 `parse_claude` / `parse_gemini`；`store.rs` 新增 `absorb()` 统一入库、Gemini 走整文档重解析（不能按字节偏移续读）、续扫只为 Codex/WorkBuddy 预置尾部回放游标；`config.json` 注册两个平台根目录；`pricing.json` 补 52 条 Claude / Gemini / DeepSeek 模型单价（取自本机 cc-switch `model_pricing` 表）。
- 验收：`cargo test --offline --locked` 18 项通过（新增 Claude 拆分/去重、Gemini 整文档、Gemini JSONL、扫描端到端 4 项）；端到端用例覆盖发现→解析→去重→追加增量。本机 root 无 `~/.claude`/`~/.gemini`，两个适配器在当前机器上不产生任何记录（`sources` 显示 0 文件）。
- 已知失败（非本次改动引入）：`python -m unittest discover -s tests` 23 项中 `test_real_logs` 失败，断言总量 > 1e9 而当前实际 5.44 亿；已用「去掉 Claude/Gemini 配置」的对照实验复现同样数值，说明是真实日志被裁剪到只剩 2026-12-04~12-08 的 38 个文件所致，与适配器无关。阈值是否放宽待定。


- v0.11.0 第二批平台：用户澄清「新增支持的是其他主流 agent 开发平台，包括 CLI 版本」，并指定 Qwen Code、Kimi CLI、Cline、Aider 四个候选。本机全部未安装（无 `~/.qwen`/`~/.kimi`/`~/.aider`，`%APPDATA%` 下也没有 Code/Cursor），因此仍按「已支持（测试）」接入。
- 实现：`parse_qwen` 读 ChatRecord `usageMetadata`（prompt 含 cached 先做差、tool 计输入、thoughts 计输出），早期 `~/.qwen/tmp` 由 `parse_gemini_as` 复用；`parse_cline` 读 `ui_messages.json` 的 `api_req_started`，模型与 cwd 来自同任务 `api_conversation_history.json`；`parse_aider` 读 `~/.aider/analytics.jsonl` 的 `message_send`。扫描器新增 `is_known_platform` 白名单与 `absorb()` 之外的整文档平台分支。
- 配置：`platforms.root` 支持 `;` 多根目录（VS Code / Insiders / Cursor 各自 globalStorage 是并列目录），`expand_home` 支持 `${APPDATA}` 占位。
- 验收：`cargo test --offline --locked` 21 项通过（新增 Qwen / Cline / Aider 三项）。本机三个新平台均无数据，`sources` 0 文件。
- Kimi 未接：`context.jsonl` 的 `_usage` 只有输入侧 `token_count`，输出侧在 `wire.jsonl` 且格式未核实；只记输入会把费用低估数倍，等真实样本再议。Aider 只接 analytics.jsonl，不做 `.aider.chat.history.md` 正则兜底。
- v1.0.0 DSH 接入（实测）：用户追问 DeepSeek Harness 后确认 dsh 是真实平台，本地会话在 `$DSH_HOME/sessions/<projectKey>/<sessionId>/session.vN.jsonl.zstd`。本机原无 `~/.dsh`、无 npm 全局包、无桌面版，先装 Node 24（`D:\Tools\node24`，dsh 要求 ≥24.9，系统只有 22.23）与 dsh 0.2.2-rc.5（`D:\AI_Tools\04_AI工具链\dsh`，`DSH_HOME` 指同目录 `home`）。
- 实测：DeepSeek key 首跑报 `QUOTA: Insufficient Balance`（余额 0.00），充值后 `dsh headless` 正常返回并写出 `session-5ca57d5e`；两轮 usage 为 6472/0/2 与 210/6272/2，合计 12958 = 6474 + 6484，与 provider 直报 `totalTokens` 完全一致，据此确认 `inputTokens` 是未缓存输入、缓存命中单列在 `cacheReadTokens`。
- 实现：`adapters::decode_zstd_frames` 用 `ruzstd` 逐帧解压（`StreamingDecoder` 解完一帧即 EOF，靠 `into_inner()` 拿回尾部继续），`parse_dsh` 取 `assistant/message` 的 `data.usage`；`store.rs` 把 DSH 并入整文档重解析分支（二进制读 + 解帧，不走字节偏移）；`config.json` 注册 `${DSH_HOME}/sessions;~/.dsh/sessions`，`pattern` 为 `session*.jsonl.zstd`。
- 构建：非 ASCII 路径导致 GNU ld 找不到 sysroot 与 `dlltool`，创建 `D:\rsys` 指向工具链的 junction 并用 `RUSTFLAGS=--sysroot=D:\rsys`，再把 MinGW `bin` 加进 PATH 才编过；这是本机环境问题，不是代码问题。
- 验收：`cargo test --offline --locked` 25 项通过（新增 `dsh_usage_split_and_cache_hit`、`dsh_zstd_multi_frame_decode`）；Python `unittest` 23 项通过；真实扫描 `sources` 出现 `DeepSeek Harness 3 实测`，入库 2 条、合计 12958 token，`unpriced_models` 为 0（`deepseek-flash` 价目命中）。

- 目标：真机日志长到 93 MB / 5300 条，冷启动扫描 618 ms，面板首屏偏慢。先加 `--bench N` 分段计时（冷扫/增量/落盘/快照/热启动），避免凭感觉改代码。
- 结论与改动：① 落盘序列化 187 ms 是最大单点——`append_records` 先 `to_json()` 建 Value 树再序列化，改为 `Record::write_json_line` 直接拼字节（键序与 BTreeMap 一致、转义与 serde_json 一致），并加逐字节等价比对测试；② 解析阶段 `payload`/`message`/`providerData` 的 `.cloned()` 都是整棵子树深拷贝，改成借用；③ 扫描的行切片从「每行 `to_string` 再取 `&str`」改为直接借用缓冲区，省 22k 次分配；④ 首扫按文件并行（文件间无共享状态，state 从空开始即正确），按体积降序动态取任务，`available_parallelism` 上限 16；⑤ `opt-level` 从 `z` 调 `s`——实测冷扫 339 → 263 ms，exe 1.25 → 1.38 MB，换 22% 速度只多 138 KB，值。
- 边界：落盘 125 ms 已接近磁盘下界（同目录写 14 MB 裸测 487 ms），再优化只能改格式，会破坏 Python 版兼容，不做。增量扫描 10 ms、热启动 32 ms、面板快照 8 ms 都在可接受范围。
- 验收：`cargo test --release` 26 项全过（新增 `json_line_matches_value_serialisation` 逐字节比对）；Python 23 项全过；并行与串行（`TOKENTALLY_SERIAL=1`）同批日志结果完全一致（5312 条 / 612,131,607 token）；真机 `--dump` 八平台档位正常，带 `DSH_HOME` 时 DSH 3 文件 2 条 12958 token 不变。

## 2026-11-24

- v0.9.0：首次桌面启动先确保本地库可用并扫描，之后一次性弹窗展示新增条数与实际路径；默认库位于 exe 同级。设置内新增完整 `.jsonl` 路径切换与恢复默认；已有目标按 fingerprint 合并，原库及其数据保留。`GET /api/ui/load_settings` 与 `/api/data/info` 回报当前实际路径。
- 发行：新增 `tools/package_native.ps1`，依据 Cargo 版本离线锁定构建，先验收 `--version` 和 `--selftest`，再创建仅含 exe 的版本目录与 ZIP；拒绝覆盖同版本产物，不触碰 `dist` 根目录现有数据库、设置和 WebView2 数据。
- 文档：更新硬规范、使用迁移、设计、项目指南、测试口径、版本对照与阶段总结；明确 Rust 原生版为桌面交付主线，Python 兼容实现非发行构建路径。
- 验收：Rust 12 项、Python 23 项通过；内联 JS 语法检查与 `git diff --check` 通过。release exe `--version` 为 v0.9.0、`--selftest` 退出码 0；目录与 ZIP 均 1 个文件。exe 1,169,920 bytes，SHA256 `FF28985D35728B623A419A480332C197513884F2BF45680B57BCBD1B49EBD626`；ZIP 574,115 bytes，SHA256 `132D89BB078B010FD5236333E48844DEE625602A6048FD7EEF1F2E61B73109D3`。本机未安装 rustfmt，格式化检查不可用。
- 保护观察：打包前后均有既有 `dist\\TokenTally.exe --web --port 8899` 实例运行；发行脚本未清理/收集 `dist` 根数据，但该实例扫描器在构建期间更新了根库（13,039,768 → 13,056,706 bytes）及状态文件。新版未在真实窗口中人工验收，后续须用隔离目录验证首次启动提示与路径切换。

- v0.8.2：日期柱形图与日期标签按相同网格整体水平居中，保留固定条宽和列对齐；Rust / Python 回归待补证。

- v0.8.0：把 README 与数据操作全部收进主界面设置。用户要求「将 readme 加到主界面设置里，并且在设置里加入导出和导入数据功能；导入支持合并导入，导出也支持导出特定段数据；界面要简洁合理，可以设置存档地址最好全部都整合在应用中；此外加入一键清除记录数据功能但是要加入二次确认警告」。
- 后端：`server.rs` 新增 `/api/data/info|preview|export|import|clear/prepare|clear`。导出按 `range`+起止日期+平台+项目+模型名过滤，`preview` 与 `export` 共用 `DataFilter::matches`，保证预览条数与实际导出一致；导出写 JSONL 到 `archive_dir`（默认 exe 同目录 `archives\`），首行 `_meta` 记条件。导入按指纹三重去重（现有库、批次内、坏行），追加写后 `reload()`，请求体上限从 4 MB 提到 64 MB。
- 清库：只做 UI 二次确认不够，服务端再加 180 秒令牌 + 输入「清空」，令牌一次性。清空前 `fs::copy` 备份到存档目录，随后写 `<db>.cleared.json` 的 `cutoff` 并截断库；`Live` 扫描器丢弃早于 `cutoff` 的记录，游标状态照常保存，所以重启后旧日志不会重新入库。踩坑：第一次实现把返回值写成 `clear_all()` 后的 `record_count()`，导致响应里 `cleared` 恒为 0；改为直接取 `clear_all()` 返回值。
- 前端：设置面板新增折叠 README、存档目录、导出筛选（条数预览 + 导出）、文件导入、危险操作区；清库弹窗显示条数/备份目录/有效期，输入「清空」前确认按钮禁用。网页版通过 fetch 直接调接口，`savePrefs` 在无桥接时也能 POST 设置。
- 验收：隔离目录实测导出近 7 天 Codex 2025 条、回导 0 新增 / 2025 重复，造新指纹导入 +1、再导同条 0 新增；清空返回 `cleared: 30383` 并生成备份，重启后仅剩时间戳晚于 cutoff 的新记录，导入旧备份可恢复 30383 条。真实 WebView 截图确认设置面板分区整齐、弹窗警示与默认禁用状态正确。Rust 8 项、Python 23 项测试通过。
- 提交：`b4f3357 feat(v0.8.0)`

- v0.8.1：日期柱形图不再强行拉宽，同时继续压缩单文件体积。用户要求「日期柱形图不要强行拉宽，同时进一步压缩体积」。
- 前端：每日用量从 `flex:1` 改为 CSS Grid 固定列（宽屏柱宽 8px / 间隔 4px，窄屏 5px / 2px），日期标签按同一组列占位；不再把 30 根柱均分到整个面板。真实浏览器注入 30 个统计日实测：681px 容器内 30 根柱均为 8px、无溢出；窄屏实测柱宽 5px、无溢出，截图确认标签与柱列对齐。
- 体积：`tools/make_icon.py` 改为输出七档 PNG 压缩 ICO 并同步写入 `native/assets/app.ico`，ICO 372,526 → 5,477 字节；`windres` 实测可把 PNG 图标嵌进 PE 资源。Cargo 关闭 wry 未使用的 `drag-drop` / `protocol` / `objc-exception` 默认特性；exe 1,523,200 → 1,156,096 字节（-24.1%），`.rsrc` 段从 0x5b338 降到 0x1988。
- 版本：`native/src/main.rs` 的 `VERSION` 改为 `env!("CARGO_PKG_VERSION")`，`--version` 与 `/health` 不再依赖手写常量；此前升 Cargo 版本后 exe 仍输出旧号，已修复。
- 验收：`node --check` 通过，Rust 8 项 / Python 23 项测试通过；最终 exe `--selftest` 正常、`--version` 输出 v0.8.1，发行目录 SHA256 `b5fe78e1979fc035783426d359fdc6f219333e7f25384e77b2d553ccd1d77490`。
- 提交：`dae3035 fix(v0.8.1)`

## 2026-11-23

- v0.5.6：精简窗整窗缩放 + 可调半透明 + 界面密度。用户要求「精简窗口要整个窗口一起缩小」「背景要有半透明度可以在设置里调节」「UI 紧凑一点」。
- 先做可行性探针：pywebview 的 `transparent=True` 在带边框窗口下只让客户区变浅灰（WebView2 的 DefaultBackgroundColor 透明只到 WinForms 背景），CSS `backdrop-filter` 也无法穿透到桌面；对同一窗口加 `WS_EX_LAYERED` + `SetLayeredWindowAttributes(LWA_ALPHA,120)` 后截图能看到桌面透过，确认整窗 alpha 是唯一可行路径。
- 实现：新增 `src/ui_settings.py`（偏好落盘，exe 目录不可写时回退 `%LOCALAPPDATA%\TokenTally`）；`src/desktop.py` 新增 `UiBridge`（`enter_compact`/`exit_compact`/`apply_alpha`/`load_settings`/`save_settings`）与 `set_window_alpha()`；模板新增设置面板（不透明度滑块 55%–100%、紧凑/舒适密度）、`body.oswin` 桌面版铺满布局、`body.cozy` 还原宽松间距。
- 踩坑一：页面在启动时调缩窗，撞上窗口尚未显示的时序，`SetWindowPos` 把窗口压成系统最小跟踪尺寸 160×28，之后所有 resize 都失效。改为窗口尺寸由 `run_desktop` 创建时决定（读 `settings.json` 的 `compact`），地址带 `?oswin=1` 让页面先按桌面布局渲染，启动期不再缩窗。
- 踩坑二：`pywebviewready` 可能早于本脚本注册，且早期注入的 `window.pywebview.api` 可能还没挂方法，`load_settings` 取不到就被静默跳过，设置永远不生效。桥接就绪判据改为「`api.load_settings` 是函数」，并 50ms 轮询兜底 6 秒。
- 验收（真实 WebView 窗口，脚本驱动点击 + 截图）：1180×820 ↔ 320×470（客户区 304×431）；最大化 1936×1096 ↔ 320×470 ↔ 恢复最大化；分层样式实测置位；滑块 88%→55% 实时生效并落盘 `settings.json`；小窗启动首屏即 `body="oswin compact"` 且铺满；静态图 10 行、实时统计 8 行四列不截断。23 项测试通过。
- 提交：`ae76d66 feat(v0.5.6)`

- v0.6.0：Rust 原生内核 + 启动提速 + 实时列表对齐。用户要求「体积太大了精简化 底层使用 rust 层进行加速并压缩体积」「同时实时统计位置列表产生错位各行对应没有对齐」。
- 移植范围：`native/` 用 Rust 重写解析、增量扫描、本地库、内置 HTTP 与窗口控制，`wry`/`tao` 承载 WebView2，命令行参数与 JSON 快照契约逐字段对齐 Python 版。parity 实测：`--check` 与 Python 同为 29,567 条、总量 4,205,371,410、10 根柱、22 个统计日、项目列表一致；快照逐字段比对除浮点尾数外完全相同。
- 体积：单文件 exe 13.2 MB → 1.44 MB（release 用 `opt-level=z` + LTO + `codegen-units=1` + `panic=abort` + `strip`）；图标/版本资源 372 KB，其中 256px 为未压缩 DIB。
- 启动：新增 `*.state.json` 扫描游标快照，二次启动只回放文件尾部 256 KB 重建适配器上下文，实测 5.14 s → 1.21 s；冷启（无快照）仍走全量。校验方式：把同一份库复制两份，一份带快照一份不带，两次 `--check` 得到完全相同的 records/total/bars/daily，说明续扫没有算错模型归属。
- 踩坑一：`wry` 0.47 的 API 与旧文档不同（`WebViewBuilder::new().with_url(..).build(&window)`），另需 `tao` 建窗口；gnu 目标链接要 MSYS2 `dlltool`，且 `$PATH` 必须写 POSIX 路径，Windows 风格路径 GNU 工具链不认。
- 踩坑二：一开始把 `WebView2Loader.dll` 依赖当成可以甩掉——自己的加载器去 `GetProcAddress("CreateCoreWebView2EnvironmentWithOptions")`，而 `EmbeddedBrowserWebView.dll` 只导出 `CreateWebViewEnvironmentWithOptionsInternal`，exe 直接 127 退出。改回官方 loader：`include_bytes!` 内联、运行时释放到 `%LOCALAPPDATA%\TokenTally\`、并导出一个同名转发函数供 rustc 生成的导入表解析，最终 PE 导入表里不再有 WebView2 相关 DLL。
- 踩坑三：`build.rs` 调 windres 一直静默失败，原因是本机只有 binutils 没有 gcc，windres 默认要用 `gcc -E` 预处理 rc。最终用 rustc 现编一个极简预处理器（`tools/pp.rs`，忽略选项、原样输出 rc）交给 `--preprocessor`，并把 rc 里的图标路径改成正斜杠（反斜杠被当转义）。
- 踩坑四：实时统计表头堆叠成竖排三行——`--req-cols` 只定义在 `.reqs` 上，而表头 `.reqhead` 是它的兄弟节点，变量解析失败导致 `grid-template-columns` 整条失效退化成单列。改为 `.reqhead,.reqs` 同时定义，窄屏媒体查询与 `.c-proj` 隐藏也同步到两者。
- 验收（真实 WebView 窗口，PrintWindow 截图）：主窗 1200×1320 下表头单行、六列与数据严格同线，Token 列完整显示「总 96.7K · 缓 95.9K · 出 608」；精简窗 320×470 「实时统计」四列表头对齐、无横向滚动条。Python 23 项测试、Rust 5 项单元测试通过；干净目录单文件启动实测：窗口出现、`/health` 返回 v0.6.0、加载器释放在 `%LOCALAPPDATA%\TokenTally`。
- 提交：`b5a6305 feat(v0.6.0)`

- 新增根目录 `launch_latest.bat`：以后启动「最新未打包版本」统一走这个入口。脚本先结束旧实例，再从当前工作树增量编译 `native/target/release`，最后启动该 exe 并原样透传参数；完全不读 `dist\` 的成品。实测无改动时编译 0.67 s，`--selftest` 自检 ok；顺手清掉 7 条编译警告，启动输出只剩一行 `Finished`。同步更新项目指南的运行命令与工作流索引的工具清单。此改动只涉及开发入口，不改变已交付 exe 功能，不升版本。

- v0.7.0：按用户所选工作地址文件夹分类 + 独立工作区子页。用户要求「项目主要针对用户选择的工作地址文件夹进行分类，然后设置单独一个子页面进行分离」，确认口径为「文件夹优先、未命中回退原项目名」，子页用独立弹窗，路径在设置面板增删。
- 后端：`Record` 新增 `cwd`（Codex 取 `turn_context.cwd`，WorkBuddy 取项目目录名），`to_json/from_json` 兼容旧库；指纹公式保持不变，实测旧库可直接读取。`ui_settings` 新增 `workspaces`（去重、斜杠归一、上限 50）；`store::workspace_view` 做前缀/末段名匹配与分组聚合；新增 `GET/POST /api/workspaces`。
- 窗口：tao 换成带 `UserEvent` 的事件循环，HTTP 线程通过 proxy 请求主线程弹窗；踩坑是弹窗 `Window` 句柄在事件分支末尾被 drop，导致窗口创建后立刻消失——改为和 WebView 一起存进 `child` 保活；已验证关闭后能再次打开。
- 前端：设置面板增加路径增删（chip 带 ×），`savePrefs` 增加 `state.ready` 闸门——之前启动时的 `setCompact(false)` 会在桥接读盘前用 localStorage 的空偏好覆盖 `settings.json`，导致已配置的工作文件夹丢失；修复后用真实 UI 点击实测添加、删除、打开子页均生效。
- 验收：设置两个文件夹后接口中 DevShield / token totaly 标为命中，其余 8 组沿用项目名；子页截图显示卡片指标、徽标与平台/模型明细均正常。Rust 7 项、Python 23 项测试通过。
- 提交：`d672b69 feat(v0.7.0)`

## 2026-11-22

- v0.5.5：图标校准。用户引用最初的「TokenTally 简约图标方案」widget 说「换这一版的第一个」，要求严格用第一稿的三柱递降，而非 v0.5.4 我自行发挥的偏暗蓝（#185FA5）与不同布局。从会话记录还原该 widget 原始 SVG：蓝底 `#2563eb`、圆角 22；三条白条 (x22,y26,56×14)/(x22,y45,40×14)/(x22,y64,24×14)，条自身圆角 7，100×100 画布。
- 更新 `tools/make_icon.py` 的 BG/RADIUS/BAR_RADIUS/BARS 参数并让横条带圆角，重生成七档 ICO 与 PNG。像素实测：底 (37,99,235)、三条白条位置正确；成图与 widget 第一稿一致。重建 EXE 内嵌新图标。
- 重建与验收：exe（12.58 MB，SHA256 `75122cdfa16c7f5f9185365aaf3ea3af8977ca378077807414a3079b18b28593`）`--selftest` 退出码 0（28,774 条记录），PE 资源含 RT_ICON/RT_GROUP_ICON，`/health` 返回 v0.5.5；23 项测试通过。中途因旧面板占用 exe 导致首次复制 WinError 32，停止旧实例后重建成功。
- 提交：`d1036ac fix(v0.5.5)`

- v0.5.4：新增软件图标。用户先要求改图标，「给我方案」「简约一点」「软件图标」，看了六款柱状变体后说「不好，改动再大一点，不局限柱状，同样简约风格」；展示六个新方向（正字计数/环形计量/上升折线/对话气泡/计数筹码/T 与等式）后，用户最终选回第一版的三柱递降。
- 设计规格：数字介质 RGB；蓝色圆角方底（#185FA5，圆角为边长的 22%）+ 三条左对齐递降白条，呼应面板横向柱状图；白蓝对比度约 6.4:1，高于无障碍 3:1 底线。
- 实现：`tools/make_icon.py` 纯标准库（无 Pillow 依赖）——4 倍超采样逐子像素覆盖率抗锯齿，编码 16/24/32/48/64/128/256 七档 ICO；首版 PNG 压缩条目改为传统 32bpp DIB（自下而上 BGRA + AND 掩码），兼容资源管理器与 PyInstaller 写 PE 资源。产出 `assets/TokenTally.ico`（七档 DIB 头校验通过）与 `assets/TokenTally-256.png`。
- 接入：`tools/build_exe.py` 加 `--icon`；本版 pywebview 无 `window_icon` 参数，Windows 窗口标题栏/任务栏默认取 exe 内嵌图标，故一处 `--icon` 统一资源管理器、任务栏、标题栏三处；网页标签图标按约定不变。
- 重建与验收：exe（12.58 MB，SHA256 `dc865bc04c1be9d86b7281464a548ce5b5d6a330f0441b7bece49dad9c550a77`）`--selftest` 退出码 0（28,694 条记录），构建日志含 `Copying icon to EXE`；PE 资源目录实测含 RT_ICON 与 RT_GROUP_ICON。23 项测试通过。
- 应用户要求回归检查实时更新与切换同步：真实 headless Edge + CDP 在打包版上验证——首屏 1,112ms 出 10 柱；range 日/周/月/全部分别 153/155/156/154ms 切好（日 65.42M/3 柱、周 1.34B/7 柱、月与全部 4.04B/10 柱）；by 项目/平台/模型 154/156/152ms（平台 2 柱）；unit 美元/Token 310/154ms（$112.18 ↔ 4.04B）；心跳 5 秒内从 18:43:50 推进到 18:43:55 且柱数保持；精简窗实时 8 行、柱状 10 柱；按项目默认折叠 0 展开、点击后 1 展开。全部即时生效。
- 提交：`c524d6a feat(v0.5.4)`

- v0.5.3：新增项目下钻。用户要求「项目的话点击可以展示该项目都用了哪些模型 占比多少 默认折叠 token 美元 分别不同显示」。后端在 `by=project/platform` 时为每个柱生成 children（各模型 token 分项、费用、share_token/share_usd），「其他」合并柱同样带明细；按模型视图不生成，保持 payload 精简。
- 修复既有缺陷：聚合视图柱费用原用项目名查价目表，恒为 `--`；改为按组内模型费用求和，与顶部 total_usd 口径一致（实测各柱和 $110.1167 = 总费用），$ 视图按费用降序（其他项固定末尾）。
- 前端：`barsHtml` / `compactBarsHtml` 生成 `.rowwrap` 与默认折叠的 `.subrows`，点击柱切换 `state.expanded`（按 by+key 隔离）；Token 视图显示模型 token 与 token 占比，$ 视图显示费用与美元占比，占比条与百分比跟随单位；展开状态跨轮询重绘保持。
- 验证：23 项测试（新增 1 项下钻回归）与 JS 语法通过。CDP 真实浏览器点击：按项目默认折叠（caret ▸ / display none）、展开后 10 个子行、Token 占比 32.8% / 24.6%，切美元后占比 64.3% / 28.5% 且数值变 $64.22 / $28.42、再点击折叠；主面板强制刷新与 5 秒轮询后展开状态保持；精简窗点击可展开。
- 重建与验收：exe（12.28 MB，SHA256 `7f564cfee248659e17b9e1ad37d5509c7f5ea37c388e2f2a5d16ea20541a3960`）`--selftest` 退出码 0（28,517 条记录）；打包版 CDP 验证：按项目默认折叠、展开 10 个子行、Token 占比 32.8% / 24.6%，切美元后 64.3% / 28.5% 与 $64.22 / $28.42，精简窗展开 10 行。
- 提交：`0d28df1 feat(v0.5.3)`

- v0.5.2：修复切换筛选后图表不立即更新。用户反馈「要实时更新，切换也要实时更新」。用 Node 复现 `changed` 判断缺陷：切换时 state 已更新为新筛选值，服务端返回的 s 同值，`s.range!==state.range` 为 false，加上 revision 未变 → `changed=false` → 不重绘，图表停留在旧视图。另发现轮询中的切换会被 `if(state.busy)return` 丢弃；精简窗切「实时统计」只用缓存 `state.last` 不拉新数据。
- 修复：`load(manual,force)` 增加 force 标志，切换/精简窗换视图时强制重绘；忙碌时记 `state.pending`，本轮结束立即补发；精简窗切视图时触发 `load(true,true)` 即时拉取。所有筛选事件（range/by/unit/platform/project/effective）与刷新按钮均传 force。
- 验证：22 项测试与 JS 语法通过。用原生 CDP（Node 22 全局 WebSocket）驱动真实 headless Edge 点击验证：首屏 261ms；点「日」221ms 内从 4.01B/10 柱切到 31.42M/2 柱；点「全部」715ms 恢复；按项目、$ 美元、精简窗切实时统计（8 行请求流）与切回（10 柱）均即时生效。
- 重建与验收：exe（12.28 MB，SHA256 `75c24e8956250b43ec141206a8f954fffb25ef2b35a5505d9f0106e6ade2b3de`）`--selftest` 退出码 0（28,456 条记录）；对打包版再次 CDP 点击验证：日 35.13M/2 柱、全部 4.01B/10 柱、按项目标题切换、美元 $110.12、精简窗实时 8 行/柱状 10 柱，全部即时生效。
- 提交：`8959efb fix(v0.5.2)`

- v0.5.1：修复柱状图偶尔空白。用户反馈「没有有效数据」；真实 headless Edge 抓取网络日志发现，第二次起请求为 `platform=undefined&project=undefined`，后端把字符串 `undefined` 当作合法平台过滤，records 归 0、图表空白。首次请求正常，故表现为「时有时无」。
- 修复：前端 `q()` 与 `load()` 用 `norm()` 把 undefined/空值回退为 `all`；后端 `snapshot()` 仅当筛选值在合法集合内才过滤，否则不过滤。用真实库 28,371 条实测：undefined/空串/不存在的平台与项目均回退为全量，合法 Codex 筛选正常（1,990 条）。新增 1 项非法筛选值回归测试，22 项测试与 JS 语法检查通过。
- 重建与验收：exe（12.28 MB，SHA256 `93c81194…64e0d1f`）`--selftest` 退出码 0（28,396 条记录）；真实 headless Edge 连续 5 次渲染全部有 10 个柱体、总量 4.00B、无空提示；网络日志仅见 `platform=all&project=all`，不再出现 `undefined`。
- 提交：`fc72181 fix(v0.5.1)`

- 重新构建单文件 exe：用最终版 `app.py`（含崩溃日志落盘）重建 `dist/TokenTally.exe`，12.28 MB，SHA256 `dd149457…c1b19`。上次自检 180 秒超时未复现。
- 验证：exe `--selftest` 退出码 0、无崩溃日志，内嵌模板 26,766 字节、10 个价目模型、28,289 条记录 / 3,992,267,264 tokens；真实启动窗口标题 `TokenTally v0.5.0 · 实时用量账本`，`/health` 返回 v0.5.0，`/` 返回 27,698 字节。
- 测试：`tests/test_all.py` 11 项 + `tests/test_live.py` 10 项 = 21 项全部通过；WebUI 内嵌 JS `node --check` 通过；无新增解析错误条目。
- 提交：`1357454 feat(v0.5.0)`

## 2026-11-21

- 目录更名完成：2026-11-21 将 `H:\token totaly` 更名为 `H:\TokenTally`；账户已有修改权限，本次直接重试成功，未提升权限或更改 ACL。同步当前路径、启动命令和阶段状态，保留历史样例与在途功能改动；版本仍为 v0.5.0，不重打包、不重启。

- 文档迁移核验：16 份活文档链接与占位符检查通过；15 份归档与原 Git 内容逐字节一致；65 个非文档文件哈希未变。未重跑运行测试、未构建或重启。

- 文档结构迁移：按用户提供模板建立根入口、工程规范、工作流索引、项目指南、阶段总结、ADR 与冷归档；设计文档移出工程制度。11 份规范底稿和 4 份历史报告原文归档。纯文档不升版本、不重启；既存 v0.5.0 功能改动保留。目录更名尝试被 Windows 拒绝，真实路径仍为 `H:\token totaly`，目标为 `H:\TokenTally`。

- v0.5.0：单文件 exe。新增 `src/paths.py`（frozen 可写/资源路径）、`src/desktop.py`（pywebview 承载 + 本地 HTTP 线程）、`app.py`（入口与 `--selftest`）、`tools/build_exe.py`（版本资源、临时盘构建、SHA256）。`config.py` / `pricing.py` / `server.py` 改为通过 `resource_path()` 读取，支持 exe 同目录外置覆盖；本地库仍写到 exe 同目录。
- 构建实测：PyInstaller 6.22.3 + pywebview 6.2.1 + pythonnet 3.2.1；直接在 H: 盘构建会在 `EndUpdateResource` 报 WinError 64，改为在 `%TEMP%\tokentally-build` 构建后复制回 `dist/`。产物 12.27 MB，SHA256 `dff080bc…522ec32c`。
- 验证：`TokenTally.exe --selftest` 退出码 0，内嵌模板 26,766 字节、10 个价目模型、27,882 条记录 / 3,938,045,527 tokens；真实启动后窗口标题 `TokenTally v0.5.0 · 实时用量账本`，`/health` 返回 v0.5.0；测试结束后清理 `dist/tokentally.jsonl*`，发行目录文件数 = 1。
- 界面：`.daily` 与 `.days` 增加 16px 左右内边距，每日柱状图不再贴满面板；`#compactRows` 增加 3px 内缩。
- 提交：`1357454 feat(v0.5.0)`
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

### §16 为什么扫描并行以「文件」为最小粒度、以「体积降序」排队

扫描的瓶颈不是「一条日志一行」，而是「一个文件一份独立上下文」。同一个文件内部，Codex 依赖 `turn_context` 给出的模型与项目、WorkBuddy 依赖文件级项目名、Aider 依赖前序 `cli session` 事件，行与行之间有先后依赖，拆行块并行就必须复制这些上下文并在合并时重新去重，容易把「同一条请求记两次」的坑重新引入。文件之间则完全没有共享状态：每个文件的 state 独立、指纹包含文件绝对路径，天然可以并行。

于是并行只在「首扫」发生——此时所有文件的 state 都从空开始，串行版本也是从空开始，结果必然一致。增量扫描继续走串行路径，因为一次增量往往只涉及一两个文件，并行反而多付线程创建成本。

调度上按文件体积从大到小排序后让线程动态抢任务。日志文件体积分布极不均匀（本机最大的 WorkBuddy 会话 27 MB，其余多在 1 MB 上下），静态切分会让收到大文件的那个线程成为唯一的关键路径；降序 + 动态取任务相当于最长任务优先（LPT）调度，实测冷扫从 362 ms 降到 294 ms（落盘优化前）。

保留 `TOKENTALLY_SERIAL=1` 降级开关：出现「并行结果与串行不一致」的怀疑时，一条命令就能做 A/B，不用重新编译。

### §15 为何 DSH 日志必须逐帧解压

dsh 的会话文件是**多个独立 zstd 帧首尾相接**，不是一条连续的 zstd 流。常规解压入口（`zlib.zstdDecompressSync`、`ruzstd::decoding::StreamingDecoder`）遇到第一个帧结束就返回 EOF，于是对整份文件解压只会拿到首行 header（约 300 字节），看起来就像「整个会话只有一行 header」，很容易被误判成空会话或损坏数据而做出错误处置。DSH 自己的会话迁移插件在 README 里专门警示过这个坑。
正确做法是按帧循环：解一帧 → `into_inner()` 取回未消费的尾部 → 继续解下一帧，直到尾部为空或推进不动。尾部撕裂（进程被杀时最后一帧没写完）直接停下并保留已解内容，因为 DSH 下次启动会自行修复该尾帧。另一个诱惑是用帧魔数 `28 B5 2F FD` 扫描切帧，但魔数可能偶然出现在压缩数据内部；用「解码器实际消费了多少字节」定边界才是准确且不依赖启发式的。

### §13 为什么 Claude / Gemini 标「已支持（测试）」而不是「已实测」

三个平台在本机都没有可读数据：没有 `~/.claude` 与 `~/.gemini`，DeepSeek 连客户端都没有；`cc-switch` 的代理表里 970 行全是 codex/workbuddy 的回灌记录，`providers` 里登记了 claude/gemini 却从未跑过请求。没有真实日志就无法验证字段口径——比如 Claude 的 `input_tokens` 不含缓存、Gemini 的 `input` 含缓存，这两条是从公开格式与第三方解析器相互印证得来的，不是从本机样本抄出来的。按用户 2026-12-08 的决定，硬规则改为三档：`已支持（实测）` / `已支持（测试）` / `预留`（工程规范 §2 H）。于是这两个平台写成 `已支持（测试）`：有可运行适配器与测试覆盖，但字段口径未经真机校准；只有发现到文件时才出现在面板里，拿到真实日志并按平台 `/stats` 核对总量后才升级为 `已支持（实测）`。

实现上还有两个非显然点。第一，Gemini 的会话文件是整份 JSON 文档（或首行元数据 + 逐行轮次），按字节偏移续读只会拿到半截 JSON，所以它走「内容一变就整份重解析 + fingerprint 去重」；Claude 与 Codex 一样是追加型的 JSONL，可以按偏移续读。第二，续扫（resume）时只会为 Codex / WorkBuddy 回放尾部窗口重建模型上下文——Claude 每行自带 model 与 cwd，Gemini 整份自洽，如果在续扫里给它们预置游标，首次扫描会被直接跳过，表现为「装了新平台却一条记录都没有」。

DeepSeek 不做适配器的理由更直接：它只有网页与 API 侧用量，本机不落盘；能接的只有账单导出或第三方客户端本地库，都属于新数据源工程。本轮只把模型单价补进 `pricing.json`，模型名一旦从其他来源进入账本就能计价。

### §14 为什么 Cline 的扫描要开多根目录、Aider 只认 analytics 日志

Cline 是 VS Code 扩展，数据不在 `~` 下的独立目录，而在编辑器自己的 globalStorage 里：VS Code 稳定版、Insiders、Cursor 三套并列目录，路径差异只在编辑器名。原来的 `platforms.root` 只支持一个根，为了不改配置结构，让 root 支持 `;` 分隔多根并加 `${APPDATA}` 展开——比给每个编辑器单独建平台条目更省事，也不会把「同一个 Cline」拆成三个平台。任务目录里的 `ui_messages.json` 是整份 JSON 数组，追加时整份重写，所以走整文档重解析而不是按字节偏移续读。

Aider 有两条路：仓库里 `.aider.chat.history.md` 打印的 `Tokens: 12k sent, 1.2k received`，或者 `--analytics-log` 写的结构化 JSONL。前者要正则解析人类可读文本、每仓库一份、格式随版本漂移；后者是 `message_send` 事件带 `prompt_tokens/completion_tokens/cost`。本轮只接后者，明确写「未开启 analytics 就没有数据」——宁可少一个数据源，也不给一个随时会静默出错的数字。

Kimi CLI 的情况相反：它有 `context.jsonl` 的 `_usage.token_count`，但只记输入侧；输出侧在 `wire.jsonl`，格式没有可靠样本。只记输入会让费用低估数倍，不如不接。

### §12 首次扫描与数据库迁移为什么要保留来源库

首次启动提示必须发生在数据库创建和本轮扫描之后，才能展示实际路径与扫描新增量；因此它属于桌面 `run_desktop` 流程，不挂在通用 HTTP 启动或 `--web` 路径上。数据库切换不能只改设置字符串：内存中的 `Live`、数据库文件与扫描侧车必须一起切换。目标不存在时复制库和 sidecar，目标存在则将来源记录按 fingerprint 合并到目标，成功后重载 `Live`；设置保存失败会尝试切回来源库。原库始终保留，便于回退和人工备份。

发行也与开发数据隔离：脚本只写入版本化子目录和版本 ZIP，不清空整个 `dist`，也不从运行目录收集文件。打包复用前先拒绝已有同版本目标，避免隐式覆盖发行物。

### §11 日期柱为何固定窄条，图标为何改回 PNG

每日柱形图原来用 `flex:1` 把 30 天均分到整个面板，窗口越宽单根柱越宽，视觉上像被横向拉长；现在改为固定列宽（宽屏 8px / 窄屏 5px），日期标签与柱共用同一组 `--day-count` / `--day-gap`，既保留「每天一根」的节奏，也不会因面板变宽而变形。实测 681px 容器内 30 根柱均为 8px、无溢出，窄屏为 5px、无溢出。

§6 的 DIB 结论只适用于当时的 PyInstaller 路径；Rust 构建由 `windres` 直接读取 `native/assets/app.ico`，实测七档 PNG 条目可写成 `RT_ICON` 与 `RT_GROUP_ICON`，`RT_VERSION` 也仍在。图标是纯色圆角方 + 三条白条，PNG 压缩后 ICO 从 372 KB 降到 5.5 KB，是本次体积下降的主要来源；关闭 wry 未用默认特性更偏清理依赖面，对 Windows `.text` 段大小基本无影响。

### §10 为什么清空记录要用时间界线而不是删完就算

直接截断 `tokentally.jsonl` 只是「看起来清空」：扫描器下次仍会从头读日志、按原指纹把历史请求全部加回来。把已清记录的指纹存成墓碑列表也要面对库迁移与体积膨胀。这里选择写一条 `cutoff`（epoch 秒）到 `<db>.cleared.json`，扫描器在 `scan()` 里丢弃 `timestamp < cutoff` 的解析结果；游标状态照常保存，重启后继续从原偏移扫描，只有清空之后产生的新请求会入库。用户主动导入旧备份不受影响（`reload()` 不按 cutoff 过滤），所以数据仍可恢复。清空前强制备份 + UI 输入「清空」+ 服务端一次性令牌，构成三重防误触。

### §9 工作区分类为何不把文件夹写进指纹

按用户所选文件夹分类时，最省事的做法是把文件夹名塞进指纹重新算一遍——但那会让库里所有旧记录在下次启动时「变成新记录」，历史数据要么重复要么被清空。这里选择只把原始 `cwd` 作为记录了段，指纹公式一个字不动：新解析的记录照旧能与旧库按指纹去重，旧记录没有 `cwd` 就用原 `project` 参与匹配。代价是用户改了文件夹配置后，历史记录不会自动重新归属——但分类发生在读取时（`workspace_view` 每次现算），改完设置刷新即可生效，不需要重写本地库。

### §8 为何秒开靠「尾部回放」而不是缓存全量状态

启动慢的根因不是读库，而是每次都要把 130 个日志文件从头解析一遍重建适配器上下文（模型名、项目归属、去重集合）。全量状态缓存会把状态体积做成与日志行数同阶，序列化代价反而更高。尾部回放只读每个文件最后 256 KB，重新喂给同一个 `parse_*`，用「同一套解析逻辑」自然重建上下文；游标（偏移/行数/大小/修改时间）单独存成 `*.state.json`，任何一项不匹配就放弃续扫。行数必须从快照里取而不是重算——指纹含 `line_no`，行数错一位就会让后续所有记录变成重复项。

### §7 精简窗为何改用 Win32 分层窗口而非 CSS 透明

目标是「整扇窗口缩小 + 背景半透明可调」。CSS 侧两条路都试过：`transparent=True` 在 Windows 带边框窗口下只把 WebView2 背景设为透明，露出的是 WinForms 窗体背景（实测客户区为不透明浅灰），桌面并不会透出来；`backdrop-filter: blur()` 只能模糊同一合成层里的内容，无法穿透到桌面。窗口级 alpha 才是可调半透明的正解：`GetWindowLongW(GWL_EXSTYLE)` 上加 `WS_EX_LAYERED`，再用 `SetLayeredWindowAttributes(hwnd, 0, a*255, LWA_ALPHA)` 设整体透明度，滑块直接改这个字节。分层样式一旦加上就保留（退出时置 255），避免反复增删样式导致闪烁与重新合成。

### §6 为何用 DIB 而非 PNG 压缩 ICO

ICO 条目可用 PNG（Vista+ 支持）或传统 BMP/DIB。PNG 体积更小，但 PyInstaller 写 PE 图标资源时按 DIB 解析更稳；且七档 ICO 总大小约 364 KB，体积不是约束，故选 DIB 换取最大兼容性。

### §5 聚合视图费用为何恒为 --
`pricing.cost()` 以行的 `key` 当模型名查价目表。`by=model` 时 key 是模型名，正确；`by=project/platform` 时 key 是项目/平台名，查不到单价，费用恒为 `--`，$ 视图排序也失效。修复为在聚合视图下按组内各模型分别计费再求和，口径与顶部 total_usd（逐条计费求和）一致；未定价模型跳过并计入 unpriced 统计，个别模型未定价不会让整柱变成 `--`。

### §1 项目分类提取的两种模式

WorkBuddy 的目录名有两种形态：`h-token totaly` / `h-DevShield` 这类直接编码项目路径，以及 `c-Users-hp-WorkBuddy-2026-11-03-23-12-04` 这类带时间戳的临时会话。最初统一按 `-` 取末段，导致时间戳目录被切成 `28` / `06` 等无意义数字。修正为先用正则剥掉末尾的 `YYYY-MM-DD-HH-MM-SS` 时间戳，再取业务末段，时间戳型目录统一归为 `WorkBuddy`。

### §4 切换筛选为何不重绘

前端 `state` 与服务端快照 `s` 在切换后是同一个新值，`changed` 用 `s.range!==state.range` 这类比较判断「是否需要重绘」必然为 false；只有 revision 变化时才会偶然重绘。解决方式是显式传入 force 标志——切换是用户主动动作，必须无条件重绘，不能依赖字段差分。轮询中用 pending 队列补发被 busy 门控挡掉的切换，避免操作丢失。精简窗的实时统计视图要主动拉新数据，而非复用缓存快照。

### §3 筛选值 undefined 为何导致空图表

`options()` 重建 `<select>` 的 option 后，读 `el.value` 的时序在某些环境（真实 WebView 的二次轮询）下会得到 `undefined`；`encodeURIComponent(undefined)` 变成字符串 `"undefined"`，随后写回 `state.platform`。后端 `if platform and platform != "all"` 对字符串 `undefined` 成立，于是按平台名筛选，零命中。修复采取前端规范化 + 后端白名单双重保险，任一层都能独立挡住脏值。

### §2 初版统计口径与旧脚本的差异

旧 `generate.py` 按 (日期, 平台, 模型) 聚合，总量 3.73B / 70 条；初版草稿按每条 usage 事件记一条记录，总量约 3.78B / 26743 条。差异来自记录粒度不同，不是解析错误。后续版本需要明确「请求数」与「记录数」的口径并统一到一处。
