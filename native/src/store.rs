//! 本地库与增量扫描器。
//!
//! 库格式与 Python 版一致（单文件 JSONL，首行 _meta），只存归一化记录。
//! 增量策略：按字节偏移只读新增部分，残留半行留到下次补齐；文件被截断则重头解析。

use crate::adapters::{
    self, ClaudeState, CodexState, GeminiState, WbState, AIDER, CLAUDE, CLINE, CODEX, DSH, GEMINI,
    QWEN, WB,
};
use crate::config::{load_pricing, Config, PlatformSpec};
use crate::discover;
use crate::record::{self, Record, Summary};
use crate::timeutil;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const META_LINE: &str = "{\"_meta\": {\"schema_version\": \"1\"}}";

/// 汇总顺序受 HashMap 遍历次序影响，浮点尾差会让前后两次快照不一致；
/// 输出统一保留 6 位小数（远小于展示精度，仅用于消抖）。
fn r6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn r6o(x: Option<f64>) -> Option<f64> {
    x.map(r6)
}

/// 最近一整年的起点：去年同一天再往后一天，含今天共 365 天，
/// 区间跨到 2 月 29 日时自然变成 366 天。与前端 `hmYearStart` 同口径。
fn activity_start(today: &str) -> String {
    let (y, m, d) = timeutil::parse_date(today);
    // 去年可能没有 2 月 29 日，退到 28 日；结果再 +1 天，两种写法等价。
    let prev_day = if m == 2 && d == 29 { 28 } else { d };
    let base = format!("{:04}-{:02}-{:02}", y - 1, m, prev_day);
    timeutil::add_days(&base, 1)
}

// ---------------------------------------------------------------- 本地库

pub fn ensure_db(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let empty = fs::metadata(path).map(|m| m.len() == 0).unwrap_or(true);
    if empty {
        fs::write(path, format!("{}\n", META_LINE))?;
    }
    Ok(())
}

pub fn load_db(path: &Path) -> Vec<Record> {
    let Ok(f) = fs::File::open(path) else {
        return Vec::new();
    };
    let reader = BufReader::with_capacity(1 << 20, f);
    let mut out = Vec::new();
    for line in reader.lines() {
        let Ok(line) = line else { continue };
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.contains("\"_meta\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        out.push(Record::from_json(&v));
    }
    out
}

/// 追加写：JSONL 天然支持，不需要整文件重写（比 Python 版快得多）。
pub fn append_records(path: &Path, records: &[Record]) -> usize {
    if records.is_empty() {
        return 0;
    }
    let _ = ensure_db(path);
    let Ok(mut fh) = OpenOptions::new().append(true).create(true).open(path) else {
        return 0;
    };
    let mut buf = String::with_capacity(records.len() * 180);
    for r in records {
        r.write_json_line(&mut buf);
        buf.push('\n');
    }
    if fh.write_all(buf.as_bytes()).is_err() {
        return 0;
    }
    records.len()
}

pub fn delete_fingerprints(path: &Path, fps: &HashSet<String>) {
    if fps.is_empty() {
        return;
    }
    let rows = load_db(path);
    let keep: Vec<Record> = rows
        .into_iter()
        .filter(|r| !fps.contains(&r.fingerprint))
        .collect();
    let mut buf = String::from(META_LINE);
    buf.push('\n');
    for r in &keep {
        r.write_json_line(&mut buf);
        buf.push('\n');
    }
    let _ = fs::write(path, buf);
}

/// 游标状态文件：与本地库同目录、同名加 .state.json。
fn state_path(db: &Path) -> PathBuf {
    sidecar_path(db, "state.json")
}

/// 基准测试用：清掉库与全部旁挂状态，让下一次扫描回到冷启动全量。
pub fn bench_reset(db: &Path) {
    for p in [db.to_path_buf(), state_path(db), cutoff_path(db)] {
        let _ = fs::remove_file(p);
    }
}

fn sidecar_path(db: &Path, suffix: &str) -> PathBuf {
    let mut name = db.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    name.push('.');
    name.push_str(suffix);
    db.with_file_name(name)
}

fn mtime_secs(path: &str) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_state(db: &Path) -> Option<(usize, HashMap<String, (u64, i64, u64, u64)>)> {
    let text = std::fs::read_to_string(state_path(db)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let rows = v.get("records")?.as_u64()? as usize;
    let mut files = HashMap::new();
    if let Some(map) = v.get("files").and_then(|x| x.as_object()) {
        for (path, item) in map {
            let arr = item.as_array()?;
            files.insert(
                path.clone(),
                (
                    arr.first()?.as_u64()?,
                    arr.get(1)?.as_i64()?,
                    arr.get(2)?.as_u64()?,
                    arr.get(3)?.as_u64()?,
                ),
            );
        }
    }
    Some((rows, files))
}

fn save_state(db: &Path, rows: usize, files: &HashMap<String, (u64, i64, u64, u64)>) {
    let obj: serde_json::Map<String, Value> = files
        .iter()
        .map(|(k, v)| (k.clone(), json!([v.0, v.1, v.2, v.3])))
        .collect();
    let body = json!({"records": rows, "files": Value::Object(obj)});
    let _ = std::fs::write(state_path(db), body.to_string());
}

/// 清空标记：记录清空时刻，扫描器据此丢弃更早的日志行，避免「清空后又被扫回来」。
fn cutoff_path(db: &Path) -> PathBuf {
    sidecar_path(db, "cleared.json")
}

pub fn load_cutoff(db: &Path) -> f64 {
    let Ok(text) = fs::read_to_string(cutoff_path(db)) else { return 0.0 };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return 0.0 };
    v.get("cutoff").and_then(|x| x.as_f64()).unwrap_or(0.0)
}

fn save_cutoff(db: &Path, cutoff: f64) {
    let body = json!({"cutoff": cutoff, "at": timeutil::date_of(cutoff)});
    let _ = fs::write(cutoff_path(db), body.to_string());
}

pub fn row_count(path: &Path) -> usize {
    load_db(path).len()
}

// ---------------------------------------------------------------- 增量扫描

struct FileCursor {
    offset: u64,
    carry: Vec<u8>,
    lines: i64,
}

/// 首扫（还没有游标）的文件彼此独立：每个文件的状态都从空开始，
/// 因此可以按文件切分到多个线程并行解析，再回到主线程串行并库。
/// 去重顺序、落盘顺序与串行版本一致，只是把解析的 CPU 时间摊到多核。
struct ScanJob {
    path: String,
    platform: String,
    size: u64,
    whole: bool,
}

fn run_scan_job(job: &ScanJob) -> (Vec<Record>, Vec<u8>, i64) {
    let path = job.path.as_str();
    if job.whole {
        let parsed = if job.platform == DSH {
            match fs::read(path) {
                Ok(raw) => match adapters::decode_zstd_frames(&raw) {
                    Ok(bytes) => adapters::parse_dsh(path, &String::from_utf8_lossy(&bytes)),
                    Err(_) => Vec::new(),
                },
                Err(_) => Vec::new(),
            }
        } else {
            match fs::read_to_string(path) {
                Ok(text) => {
                    if job.platform == GEMINI {
                        adapters::parse_gemini(path, &text, &mut GeminiState::default())
                    } else if job.platform == QWEN {
                        adapters::parse_gemini_as(QWEN, path, &text, &mut GeminiState::default())
                    } else {
                        adapters::parse_cline(path, &text)
                    }
                }
                Err(_) => Vec::new(),
            }
        };
        return (parsed, Vec::new(), 0);
    }
    let Ok(mut fh) = fs::File::open(path) else {
        return (Vec::new(), Vec::new(), 0);
    };
    let mut data = Vec::with_capacity((job.size as usize).min(16 << 20));
    if fh.read_to_end(&mut data).is_err() {
        return (Vec::new(), Vec::new(), 0);
    }
    let cut = data.iter().rposition(|b| *b == b'\n');
    let mut carry: Vec<u8> = Vec::new();
    let head_end = match cut {
        Some(pos) => {
            carry.extend_from_slice(&data[pos + 1..]);
            pos + 1
        }
        None => 0,
    };
    if cut.is_none() {
        carry = std::mem::take(&mut data);
    }
    let head = String::from_utf8_lossy(&data[..head_end]);
    let lines: Vec<&str> = head.split('\n').filter(|s| !s.is_empty()).collect();
    let count = lines.len() as i64;
    let parsed = if job.platform == CODEX {
        adapters::parse_codex(path, &lines, &mut CodexState::default(), 1)
    } else if job.platform == CLAUDE {
        adapters::parse_claude(path, &lines, &mut ClaudeState::default(), 1)
    } else if job.platform == QWEN {
        adapters::parse_qwen(path, &lines, &mut ClaudeState::default(), 1)
    } else if job.platform == AIDER {
        let mut model: Option<String> = None;
        adapters::parse_aider(path, &lines, &mut model)
    } else {
        adapters::parse_workbuddy(path, &lines, &mut WbState::new(path), 1)
    };
    (parsed, carry, count)
}

/// 动态取任务的并行执行：按文件体积从大到小排队（最长任务优先），
/// 每个线程抢下一个未处理文件，避免大文件被排到最后一个线程上收尾。
fn run_jobs_parallel(jobs: &[ScanJob]) -> Vec<(Vec<Record>, Vec<u8>, i64)> {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16)
        .min(jobs.len().max(1));
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(jobs[i].size));
    let cursor = std::sync::atomic::AtomicUsize::new(0);
    let out: Mutex<Vec<Option<(Vec<Record>, Vec<u8>, i64)>>> = Mutex::new(vec![None; jobs.len()]);
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| loop {
                let i = cursor.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= order.len() {
                    break;
                }
                let idx = order[i];
                let res = run_scan_job(&jobs[idx]);
                if let Ok(mut slots) = out.lock() {
                    slots[idx] = Some(res);
                }
            });
        }
    });
    out.into_inner()
        .unwrap_or_default()
        .into_iter()
        .map(|x| x.unwrap_or((Vec::new(), Vec::new(), 0)))
        .collect()
}

pub struct Live {
    conf: Config,
    pub db_path: PathBuf,
    files: BTreeMap<String, Vec<String>>,
    files_at: f64,
    cursors: HashMap<String, FileCursor>,
    codex_states: HashMap<String, CodexState>,
    wb_states: HashMap<String, WbState>,
    claude_states: HashMap<String, ClaudeState>,
    gemini_states: HashMap<String, GeminiState>,
    qwen_states: HashMap<String, ClaudeState>,
    /// Aider 的 analytics 里模型名只在 cli session 事件出现，按文件记住上一次
    aider_models: HashMap<String, Option<String>>,
    by_file: HashMap<String, HashSet<String>>,
    /// 上次退出时的扫描游标（path -> 偏移/行数/大小/修改时间），用于秒开
    resume: HashMap<String, (u64, i64, u64, u64)>,
    records: HashMap<String, Record>,
    pub duplicates: i64,
    pub revision: i64,
    pub last_scan: f64,
    pub last_added: i64,
    pub last_removed: i64,
    pub last_error: Option<String>,
    /// 清空数据的时间界线：早于此刻的日志记录不再被扫描器重新入库。
    pub cutoff: f64,
}

pub struct Query {
    pub range: String,
    pub by: String,
    pub platform: String,
    pub project: String,
    pub top: Option<usize>,
    pub effective: bool,
    pub unit: String,
    pub recent_limit: usize,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            range: "all".into(),
            by: "model".into(),
            platform: "all".into(),
            project: "all".into(),
            top: None,
            effective: false,
            unit: "token".into(),
            recent_limit: 8,
        }
    }
}

impl Live {
    pub fn new(conf: Config, db_path: PathBuf) -> Live {
        let _ = ensure_db(&db_path);
        let mut records = HashMap::new();
        let mut by_file: HashMap<String, HashSet<String>> = HashMap::new();
        let state = load_state(&db_path);
        for rec in load_db(&db_path) {
            by_file
                .entry(rec.source_file.clone())
                .or_default()
                .insert(rec.fingerprint.clone());
            records.insert(rec.fingerprint.clone(), rec);
        }
        let resume = match state {
            Some((saved_rows, files)) if saved_rows == records.len() => files,
            _ => HashMap::new(),
        };
        let cutoff = load_cutoff(&db_path);
        Live {
            conf,
            db_path,
            resume,
            files: BTreeMap::new(),
            files_at: 0.0,
            cursors: HashMap::new(),
            codex_states: HashMap::new(),
            wb_states: HashMap::new(),
            claude_states: HashMap::new(),
            gemini_states: HashMap::new(),
            qwen_states: HashMap::new(),
            aider_models: HashMap::new(),
            by_file,
            records,
            duplicates: 0,
            revision: 0,
            last_scan: 0.0,
            last_added: 0,
            last_removed: 0,
            last_error: None,
            cutoff,
        }
    }

    /// 切换本地库文件时保留当前记录；目标库已存在时按 fingerprint 合并。
    /// 原文件保留为备份，游标随新库一起恢复或在后台重新建立。
    pub fn switch_database(&mut self, target: PathBuf) -> Result<(), String> {
        if target == self.db_path {
            return Ok(());
        }
        if target.is_dir() {
            return Err("数据库路径必须是 .jsonl 文件，不能是文件夹".into());
        }
        if target.extension().and_then(|x| x.to_str()) != Some("jsonl") {
            return Err("数据库文件名必须以 .jsonl 结尾".into());
        }
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| "数据库路径缺少所在文件夹".to_string())?;
        fs::create_dir_all(parent).map_err(|e| format!("无法创建数据库文件夹：{}", e))?;

        let source_key = fs::canonicalize(&self.db_path).unwrap_or_else(|_| self.db_path.clone());
        let target_key = if target.exists() {
            fs::canonicalize(&target).unwrap_or_else(|_| target.clone())
        } else {
            target.clone()
        };
        if source_key == target_key {
            self.db_path = target;
            return Ok(());
        }

        let source_rows = load_db(&self.db_path);
        if target.exists() {
            ensure_db(&target).map_err(|e| format!("无法打开目标数据库：{}", e))?;
            let known: HashSet<String> = load_db(&target)
                .into_iter()
                .map(|r| r.fingerprint)
                .collect();
            let fresh: Vec<Record> = source_rows
                .into_iter()
                .filter(|r| !known.contains(&r.fingerprint))
                .collect();
            if !fresh.is_empty() && append_records(&target, &fresh) != fresh.len() {
                return Err("无法将现有记录合并到目标数据库".into());
            }
            let cutoff = load_cutoff(&target).max(self.cutoff);
            if cutoff > 0.0 {
                save_cutoff(&target, cutoff);
            }
        } else {
            fs::copy(&self.db_path, &target)
                .map_err(|e| format!("复制现有数据库失败：{}", e))?;
            for suffix in ["state.json", "cleared.json"] {
                let source = sidecar_path(&self.db_path, suffix);
                if source.is_file() {
                    let dest = sidecar_path(&target, suffix);
                    fs::copy(source, dest)
                        .map_err(|e| format!("复制数据库状态文件失败：{}", e))?;
                }
            }
        }

        let conf = self.conf.clone();
        *self = Live::new(conf, target);
        Ok(())
    }

    #[allow(dead_code)]
    pub fn platform_names(&self) -> Vec<String> {
        self.conf.platforms.keys().cloned().collect()
    }

    fn ensure_files(&mut self, force: bool) {
        let now = timeutil::now();
        if force || self.files.is_empty() || now - self.files_at > 30.0 {
            self.files = discover::discover(&self.conf);
            self.files_at = now;
        }
    }

    #[allow(dead_code)]
    fn specs(&self) -> &BTreeMap<String, PlatformSpec> {
        &self.conf.platforms
    }

    /// 把一批解析结果并入内存表与待落盘队列。清空时间界线之前的历史行、
    /// 以及与现有记录同 fingerprint 的行都跳过（不重复入库）。
    fn absorb(&mut self, path: &str, parsed: Vec<Record>, fresh: &mut Vec<Record>, added: &mut i64) {
        // 命中已存在的 key 时不再分配路径字符串（扫描中每个文件只会新建一次）
        if !self.by_file.contains_key(path) {
            self.by_file.insert(path.to_string(), HashSet::new());
        }
        let known = self.by_file.get_mut(path).unwrap();
        for rec in parsed {
            if self.cutoff > 0.0 && rec.timestamp < self.cutoff {
                continue;
            }
            if self.records.contains_key(&rec.fingerprint) {
                self.duplicates += 1;
                continue;
            }
            let fp = rec.fingerprint.clone();
            known.insert(fp.clone());
            // 内存表与待落盘队列各需一份；指纹串只再克隆一次
            self.records.insert(fp, rec.clone());
            fresh.push(rec);
            *added += 1;
        }
    }

    /// 一次增量扫描，返回 (新增, 移除)。
    pub fn scan(&mut self) -> (i64, i64) {
        self.ensure_files(false);
        let mut added = 0i64;
        let mut removed = 0i64;
        let mut fresh: Vec<Record> = Vec::new();
        let specs = self.conf.platforms.clone();
        let files = self.files.clone();

        // 命中上次的游标：只回放文件尾部窗口重建适配器上下文（模型/项目归属），
        // 不重读历史，启动时几乎零扫描开销。
        let resume = std::mem::take(&mut self.resume);
        for (path, (offset, lines, size, mtime)) in resume {
            if offset == 0 {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else { continue };
            if meta.len() != size || mtime_secs(&path) != mtime {
                continue;
            }
            let platform = files.iter().find_map(|(name, list)| {
                if list.iter().any(|p| p == &path) {
                    Some(name.clone())
                } else {
                    None
                }
            });
            let Some(platform) = platform else { continue };
            // 只有 Codex 需要靠尾部回放重建模型/项目上下文。Claude 每行自带模型与
            // cwd，Gemini 是整文档解析，两者都不能在这里预置游标（否则首扫会被跳过）。
            if platform != CODEX && platform != WB {
                continue;
            }
            let tail_len = offset.min(256 * 1024);
            let start = offset - tail_len;
            let Ok(mut fh) = fs::File::open(&path) else { continue };
            if fh.seek(SeekFrom::Start(start)).is_err() {
                continue;
            }
            let mut buf = Vec::new();
            if fh.take(offset - start).read_to_end(&mut buf).is_err() {
                continue;
            }
            // 窗口起点多半落在某行中间，先丢掉这段残片
            let body_start = if start > 0 {
                match buf.iter().position(|b| *b == b'\n') {
                    Some(p) => p + 1,
                    None => buf.len(),
                }
            } else {
                0
            };
            let body = &buf[body_start..];
            let newlines = body.iter().filter(|b| **b == b'\n').count() as i64;
            let start_line = (lines - newlines + 1).max(1);
            let text = String::from_utf8_lossy(body);
            let parts: Vec<&str> = text.split('\n').filter(|s| !s.is_empty()).collect();
            if platform == CODEX {
                let st = self.codex_states.entry(path.clone()).or_default();
                let _ = adapters::parse_codex(&path, &parts, st, start_line);
            } else if platform == WB {
                let st = self
                    .wb_states
                    .entry(path.clone())
                    .or_insert_with(|| WbState::new(&path));
                let _ = adapters::parse_workbuddy(&path, &parts, st, start_line);
            }
            // 残留半行（offset 之后到文件末尾）留到下次补齐
            let mut carry = Vec::new();
            if size > offset {
                if let Ok(mut fh2) = fs::File::open(&path) {
                    if fh2.seek(SeekFrom::Start(offset)).is_ok() {
                        let _ = fh2.take(size - offset).read_to_end(&mut carry);
                    }
                }
            }
            // 尾部窗口里没有 turn_context 时模型上下文不可信，放弃续扫，
            // 让下面按全量路径重头解析这个文件（指纹去重，不会重复入库）。
            if platform == CODEX {
                let seeded = self
                    .codex_states
                    .get(&path)
                    .map(|s| s.is_seeded())
                    .unwrap_or(false);
                if !seeded {
                    self.codex_states.remove(&path);
                    continue;
                }
            }
            self.cursors.insert(
                path,
                FileCursor {
                    offset,
                    carry,
                    lines,
                },
            );
        }

        // 首扫文件并行解析：冷启动时几十个文件逐个读+解析是主要耗时，
        // 文件之间没有共享状态，按文件分片到多核能直接压缩墙钟时间。
        let mut jobs: Vec<ScanJob> = Vec::new();
        for (platform, paths) in &files {
            if !specs.contains_key(platform) || !adapters::is_known_platform(platform) {
                continue;
            }
            for path in paths {
                if self.cursors.contains_key(path) {
                    continue;
                }
                let Ok(meta) = fs::metadata(path) else { continue };
                let size = meta.len();
                if size == 0 {
                    continue;
                }
                let whole = platform == GEMINI
                    || platform == CLINE
                    || platform == DSH
                    || (platform == QWEN && path.ends_with(".json"));
                jobs.push(ScanJob {
                    path: path.clone(),
                    platform: platform.clone(),
                    size,
                    whole,
                });
            }
        }
        let mut done: HashSet<String> = HashSet::new();
        // 排障开关：设 TOKENTALLY_SERIAL=1 强制单线程解析，便于对比结果与定位差异
        let parallel = std::env::var_os("TOKENTALLY_SERIAL").is_none();
        if parallel && jobs.len() >= 2 {
            let results = run_jobs_parallel(&jobs);
            for (job, (parsed, carry, lines)) in jobs.iter().zip(results) {
                self.cursors.insert(
                    job.path.clone(),
                    FileCursor {
                        offset: job.size,
                        carry,
                        lines,
                    },
                );
                done.insert(job.path.clone());
                self.absorb(&job.path, parsed, &mut fresh, &mut added);
            }
        }

        for (platform, paths) in &files {
            let Some(spec) = specs.get(platform) else {
                continue;
            };
            let _ = spec;
            if !adapters::is_known_platform(platform) {
                continue;
            }
            for path in paths {
                if done.contains(path) {
                    continue;
                }
                let Ok(meta) = fs::metadata(path) else { continue };
                let size = meta.len();
                let cursor = self.cursors.entry(path.clone()).or_insert(FileCursor {
                    offset: 0,
                    carry: Vec::new(),
                    lines: 0,
                });
                if size < cursor.offset {
                    let fps = self.by_file.remove(path).unwrap_or_default();
                    let mut drop_n = 0;
                    for fp in &fps {
                        if self.records.remove(fp).is_some() {
                            drop_n += 1;
                        }
                    }
                    if drop_n > 0 {
                        delete_fingerprints(&self.db_path, &fps);
                        removed += drop_n;
                    }
                    self.cursors.remove(path);
                    self.codex_states.remove(path);
                    self.wb_states.remove(path);
                    self.claude_states.remove(path);
                    self.gemini_states.remove(path);
                    self.qwen_states.remove(path);
                    self.aider_models.remove(path);
                    continue;
                }
                if size == cursor.offset && cursor.carry.is_empty() {
                    continue;
                }
                // 整文档型日志（Gemini 会话、Cline 任务、Qwen 早期 session.json、DSH 压缩会话）
                // 不能按字节偏移续读，只会拿到半截 JSON 或半截压缩帧；内容一变就整份
                // 重解析，靠 fingerprint 去重。
                let whole_file = platform == GEMINI
                    || platform == CLINE
                    || platform == DSH
                    || (platform == QWEN && path.ends_with(".json"));
                if whole_file {
                    let parsed = if platform == DSH {
                        let Ok(raw) = fs::read(path) else { continue };
                        let Ok(bytes) = adapters::decode_zstd_frames(&raw) else {
                            continue;
                        };
                        let text = String::from_utf8_lossy(&bytes);
                        adapters::parse_dsh(path, &text)
                    } else {
                        let Ok(text) = fs::read_to_string(path) else { continue };
                        if platform == GEMINI {
                            let st = self
                                .gemini_states
                                .entry(path.clone())
                                .or_insert_with(GeminiState::default);
                            adapters::parse_gemini(path, &text, st)
                        } else if platform == QWEN {
                            let st = self
                                .gemini_states
                                .entry(path.clone())
                                .or_insert_with(GeminiState::default);
                            adapters::parse_gemini_as(QWEN, path, &text, st)
                        } else {
                            adapters::parse_cline(path, &text)
                        }
                    };
                    if let Some(cur) = self.cursors.get_mut(path) {
                        cur.offset = size;
                        cur.lines = 0;
                        cur.carry.clear();
                    }
                    self.absorb(path, parsed, &mut fresh, &mut added);
                    continue;
                }
                let Ok(mut fh) = fs::File::open(path) else { continue };
                if fh.seek(SeekFrom::Start(cursor.offset)).is_err() {
                    continue;
                }
                // 预分配到位，避免大文件 read_to_end 反复扩容拷贝（上限 16MB，更大交给自动增长）
                let need = (size - cursor.offset) as usize;
                let mut chunk = Vec::with_capacity(need.min(16 << 20));
                if fh.take(size - cursor.offset).read_to_end(&mut chunk).is_err() {
                    continue;
                }
                let mut data = std::mem::take(&mut cursor.carry);
                data.extend_from_slice(&chunk);
                // 行切片直接借用原始缓冲区，不再逐行 to_string 复制
                let cut = data.iter().rposition(|b| *b == b'\n');
                let mut new_carry: Vec<u8> = Vec::new();
                let head_end = match cut {
                    Some(pos) => {
                        new_carry.extend_from_slice(&data[pos + 1..]);
                        pos + 1
                    }
                    None => 0,
                };
                if cut.is_none() {
                    new_carry = std::mem::take(&mut data);
                }
                let head = String::from_utf8_lossy(&data[..head_end]);
                let line_refs: Vec<&str> = head.split('\n').filter(|s| !s.is_empty()).collect();
                let start_line = cursor.lines + 1;
                let parsed = if platform == CODEX {
                    let st = self.codex_states.entry(path.clone()).or_default();
                    adapters::parse_codex(path, &line_refs, st, start_line)
                } else if platform == CLAUDE {
                    let st = self.claude_states.entry(path.clone()).or_default();
                    adapters::parse_claude(path, &line_refs, st, start_line)
                } else if platform == QWEN {
                    let st = self.qwen_states.entry(path.clone()).or_default();
                    adapters::parse_qwen(path, &line_refs, st, start_line)
                } else if platform == AIDER {
                    let model = self.aider_models.entry(path.clone()).or_insert(None);
                    adapters::parse_aider(path, &line_refs, model)
                } else {
                    let st = self
                        .wb_states
                        .entry(path.clone())
                        .or_insert_with(|| WbState::new(path));
                    adapters::parse_workbuddy(path, &line_refs, st, start_line)
                };
                let count = line_refs.len() as i64;
                let cursor = self.cursors.get_mut(path).unwrap();
                cursor.lines = start_line - 1 + count;
                cursor.offset = size;
                cursor.carry = new_carry;
                self.absorb(path, parsed, &mut fresh, &mut added);
            }
        }
        if !fresh.is_empty() {
            append_records(&self.db_path, &fresh);
        }
        let mut state_map: HashMap<String, (u64, i64, u64, u64)> = HashMap::new();
        for (path, cur) in &self.cursors {
            if let Ok(meta) = fs::metadata(path) {
                state_map.insert(
                    path.clone(),
                    (cur.offset, cur.lines, meta.len(), mtime_secs(path)),
                );
            }
        }
        save_state(&self.db_path, self.records.len(), &state_map);

        self.last_scan = timeutil::now();
        self.last_added = added;
        self.last_removed = removed;
        if added > 0 || removed > 0 {
            self.revision += 1;
            self.last_error = None;
        }
        (added, removed)
    }

    pub fn reload(&mut self) -> usize {
        self.records.clear();
        self.by_file.clear();
        for rec in load_db(&self.db_path) {
            self.by_file
                .entry(rec.source_file.clone())
                .or_default()
                .insert(rec.fingerprint.clone());
            self.records.insert(rec.fingerprint.clone(), rec);
        }
        self.revision += 1;
        self.records.len()
    }

    /// 清空本地库并写入时间界线；保留扫描游标，避免重启后把旧日志重新扫回来。
    /// 调用方负责先做备份。
    pub fn clear_all(&mut self, cutoff: f64) -> usize {
        let cleared = self.records.len();
        let _ = fs::write(&self.db_path, format!("{}\n", META_LINE));
        save_cutoff(&self.db_path, cutoff);
        self.records.clear();
        self.by_file.clear();
        self.cutoff = cutoff;
        self.duplicates = 0;
        self.last_added = 0;
        self.last_removed = 0;
        self.last_scan = timeutil::now();
        self.revision += 1;
        let mut state_map: HashMap<String, (u64, i64, u64, u64)> = HashMap::new();
        for (path, cur) in &self.cursors {
            if let Ok(meta) = fs::metadata(path) {
                state_map.insert(
                    path.clone(),
                    (cur.offset, cur.lines, meta.len(), mtime_secs(path)),
                );
            }
        }
        save_state(&self.db_path, 0, &state_map);
        cleared
    }

    pub fn records(&self) -> Vec<&Record> {
        self.records.values().collect()
    }

    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    pub fn all_fingerprints(&self) -> HashSet<String> {
        self.records.keys().cloned().collect()
    }

    /// 数据源状态：平台名、发现到的文件数、支持档位（实测 / 测试 / 预留）。
    pub fn file_status(&self) -> Vec<(String, usize, &'static str)> {
        let mut out = Vec::new();
        for name in self.conf.platforms.keys() {
            out.push((
                name.clone(),
                self.files.get(name).map(|v| v.len()).unwrap_or(0),
                adapters::support_tier(name),
            ));
        }
        out
    }

    #[allow(dead_code)]
    pub fn stats(&self) -> BTreeMap<String, (i64, usize)> {
        let mut out = BTreeMap::new();
        for name in self.conf.platforms.keys() {
            let n = self
                .records
                .values()
                .filter(|r| &r.platform == name)
                .count();
            let files = self.files.get(name).map(|v| v.len()).unwrap_or(0);
            out.insert(name.clone(), (files as i64, n));
        }
        out
    }

    // ------------------------------------------------------------ 快照

    /// 最近 12 个自然月的按日活动。跟随平台/项目/有效口径筛选，但不受上方
    /// 日/周/月范围选择影响——热力图固定展示全年，空白日由前端补齐。
    fn activity(&self, rows: &[&Record], effective: bool, today: &str) -> Value {
        #[derive(Default)]
        struct Day {
            total: i64,
            uncached_in: i64,
            cached_in: i64,
            out: i64,
            requests: i64,
            records: i64,
        }
        let start = activity_start(today);
        let mut by_day: BTreeMap<&str, Day> = BTreeMap::new();
        for r in rows {
            if r.date.as_str() < start.as_str() || r.date.as_str() > today {
                continue;
            }
            let cached = if effective { 0 } else { r.cached_in };
            let e = by_day.entry(r.date.as_str()).or_default();
            e.uncached_in += r.uncached_in;
            e.cached_in += cached;
            e.out += r.out;
            e.total += r.uncached_in + cached + r.out;
            e.requests += r.requests;
            e.records += 1;
        }
        let days: Vec<Value> = by_day
            .into_iter()
            .map(|(date, d)| {
                json!({
                    "date": date,
                    "total": d.total,
                    "uncached_in": d.uncached_in,
                    "cached_in": d.cached_in,
                    "out": d.out,
                    "requests": d.requests,
                    "records": d.records,
                })
            })
            .collect();
        json!({ "start": start, "end": today, "days": days })
    }

    pub fn snapshot(&self, q: &Query) -> Value {
        let top_n = q.top.unwrap_or(self.conf.top_n);
        let pricing = crate::config::load_pricing();
        let all = self.records();

        let valid_platforms: BTreeSet<&str> = all.iter().map(|r| r.platform.as_str()).collect();
        let valid_projects: BTreeSet<&str> = all.iter().map(|r| r.project.as_str()).collect();

        let mut rows: Vec<&Record> = all;
        if q.platform != "all" && valid_platforms.contains(q.platform.as_str()) {
            rows.retain(|r| r.platform == q.platform);
        }
        if q.project != "all" && valid_projects.contains(q.project.as_str()) {
            rows.retain(|r| r.project == q.project);
        }
        let (today, weekday) = timeutil::today();
        let activity = self.activity(&rows, q.effective, &today);
        let start = match q.range.as_str() {
            "day" => Some(today.clone()),
            "week" => Some(timeutil::add_days(&today, -(weekday as i64))),
            "month" => Some(timeutil::month_start(&today)),
            _ => None,
        };
        if let Some(s) = &start {
            rows.retain(|r| r.date.as_str() >= s.as_str());
        }

        let mut total = record::summarize(&rows);
        if q.effective {
            total.cached_in = 0;
        }

        let drill = q.by == "project" || q.by == "platform";
        let mut key_to_rows: HashMap<String, Vec<&Record>> = HashMap::new();
        if drill {
            for r in &rows {
                let key = if q.by == "project" {
                    r.project.clone()
                } else {
                    r.platform.clone()
                };
                key_to_rows.entry(key).or_default().push(r);
            }
        }

        let model_children = |subrows: &[&Record]| -> Vec<Value> {
            let mut by_model: HashMap<String, Vec<&Record>> = HashMap::new();
            for r in subrows {
                by_model.entry(r.model.clone()).or_default().push(r);
            }
            let mut items: Vec<Value> = Vec::new();
            let mut tok_sum = 0i64;
            let mut usd_sum = 0.0f64;
            let mut prepared: Vec<(String, Summary, f64, Option<f64>)> = Vec::new();
            for (model, mrows) in by_model {
                let mut ms = record::summarize(&mrows);
                if q.effective {
                    ms.cached_in = 0;
                }
                let total_v = ms.uncached_in + ms.cached_in + ms.out;
                if total_v <= 0 {
                    continue;
                }
                let c = record::cost(
                    &model,
                    ms.uncached_in,
                    ms.cached_in,
                    ms.out,
                    ms.logged_usd,
                    &pricing,
                );
                prepared.push((model, ms, total_v as f64, c));
            }
            if q.unit == "usd" {
                prepared.sort_by(|a, b| {
                    b.3.unwrap_or(-1.0)
                        .partial_cmp(&a.3.unwrap_or(-1.0))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            } else {
                prepared.sort_by(|a, b| {
                    b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            for (_, _ms, tv, c) in &prepared {
                tok_sum += *tv as i64;
                if let Some(v) = c {
                    usd_sum += v;
                }
            }
            for (model, ms, tv, c) in prepared {
                let share_token = if tok_sum > 0 {
                    tv / tok_sum as f64
                } else {
                    0.0
                };
                let share_usd = match c {
                    Some(v) if usd_sum != 0.0 => v / usd_sum,
                    _ => 0.0,
                };
                items.push(json!({
                    "key": model,
                    "total": tv as i64,
                    "uncached_in": ms.uncached_in,
                    "cached_in": ms.cached_in,
                    "out": ms.out,
                    "requests": ms.requests,
                    "usd": r6o(c),
                    "credit": r6(ms.credit),
                    "share_token": share_token,
                    "share_usd": share_usd,
                }));
            }
            items
        };

        // 按维度分组
        let mut grouped: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
        for r in &rows {
            let key = match q.by.as_str() {
                "project" => r.project.clone(),
                "platform" => r.platform.clone(),
                _ => r.model.clone(),
            };
            grouped.entry(key).or_default().push(r);
        }
        let mut groups: Vec<(String, Summary)> = Vec::new();
        for (key, grows) in grouped {
            let mut s = record::summarize(&grows);
            if q.effective {
                s.cached_in = 0;
                if s.uncached_in + s.out <= 0 {
                    continue;
                }
            }
            if s.total() <= 0 {
                continue;
            }
            groups.push((key, s));
        }

        let mut children_cache: HashMap<String, Vec<Value>> = HashMap::new();
        if drill {
            for (k, sub) in &key_to_rows {
                children_cache.insert(k.clone(), model_children(sub));
            }
        }
        let group_cost = |key: &str, s: &Summary| -> Option<f64> {
            if q.by == "model" {
                return record::cost(
                    key,
                    s.uncached_in,
                    s.cached_in,
                    s.out,
                    s.logged_usd,
                    &pricing,
                );
            }
            let Some(kids) = children_cache.get(key) else {
                return None;
            };
            let vals: Vec<f64> = kids
                .iter()
                .filter_map(|c| c.get("usd").and_then(|x| x.as_f64()))
                .collect();
            if vals.is_empty() {
                None
            } else {
                Some(vals.iter().sum())
            }
        };

        // 排序：$ 单位按费用降序，未定价排最后
        let mut keyed: Vec<(String, Summary, f64, Option<f64>)> = groups
            .into_iter()
            .map(|(k, s)| {
                let c = group_cost(&k, &s);
                let metric = if q.unit == "usd" {
                    c.unwrap_or(-1.0)
                } else {
                    s.total() as f64
                };
                (k, s, metric, c)
            })
            .collect();
        keyed.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

        let mut bars: Vec<Value> = Vec::new();
        let head_len = keyed.len().min(top_n);
        let (head, tail) = keyed.split_at(head_len);
        for (k, s, _, c) in head {
            let mut bar = json!({
                "key": k,
                "total": s.total(),
                "uncached_in": s.uncached_in,
                "cached_in": s.cached_in,
                "out": s.out,
                "requests": s.requests,
                "hit_rate": s.hit_rate(),
                "usd": r6o(*c),
                "credit": r6(s.credit),
                "logged_usd": r6(s.logged_usd),
            });
            if drill {
                if let Some(kids) = children_cache.get(k) {
                    bar["children"] = Value::Array(kids.clone());
                } else {
                    bar["children"] = Value::Array(Vec::new());
                }
            }
            bars.push(bar);
        }
        if !tail.is_empty() {
            let mut merged = Summary::default();
            for (_, s, _, _) in tail {
                merged.requests += s.requests;
                merged.uncached_in += s.uncached_in;
                merged.cached_in += s.cached_in;
                merged.out += s.out;
                merged.credit += s.credit;
                merged.logged_usd += s.logged_usd;
            }
            let mut merged_usd: Option<f64> = None;
            let mut children: Option<Vec<Value>> = None;
            if drill {
                let mut other_rows: Vec<&Record> = Vec::new();
                for (k, _, _, _) in tail {
                    if let Some(v) = key_to_rows.get(k) {
                        other_rows.extend(v.iter().copied());
                    }
                }
                let kids = model_children(&other_rows);
                let vals: Vec<f64> = kids
                    .iter()
                    .filter_map(|c| c.get("usd").and_then(|x| x.as_f64()))
                    .collect();
                if !vals.is_empty() {
                    merged_usd = Some(vals.iter().sum());
                }
                children = Some(kids);
            } else {
                let mut sum = 0.0;
                let mut all_priced = true;
                for (k, s, _, _) in tail {
                    match record::cost(
                        k,
                        s.uncached_in,
                        s.cached_in,
                        s.out,
                        s.logged_usd,
                        &pricing,
                    ) {
                        Some(v) => sum += v,
                        None => all_priced = false,
                    }
                }
                if all_priced && !tail.is_empty() {
                    merged_usd = Some(sum);
                }
            }
            let mut bar = json!({
                "key": format!("其他（{} 项）", tail.len()),
                "total": merged.total(),
                "uncached_in": merged.uncached_in,
                "cached_in": merged.cached_in,
                "out": merged.out,
                "requests": merged.requests,
                "hit_rate": merged.hit_rate(),
                "usd": r6o(merged_usd),
                "credit": r6(merged.credit),
                "logged_usd": r6(merged.logged_usd),
            });
            if let Some(kids) = children {
                bar["children"] = Value::Array(kids);
            }
            bars.push(bar);
        }

        // 每日趋势（最近 30 天）
        let mut by_day: BTreeMap<String, (i64, i64, i64, BTreeMap<String, i64>)> = BTreeMap::new();
        for r in &rows {
            let e = by_day
                .entry(r.date.clone())
                .or_insert((0, 0, 0, BTreeMap::new()));
            e.0 += r.uncached_in;
            if !q.effective {
                e.1 += r.cached_in;
            }
            e.2 += r.out;
            *e.3.entry(r.model.clone()).or_insert(0) += r.total();
        }
        let mut day_list: Vec<(&String, &(i64, i64, i64, BTreeMap<String, i64>))> =
            by_day.iter().collect();
        if day_list.len() > 30 {
            let cut = day_list.len() - 30;
            day_list.drain(..cut);
        }
        let daily: Vec<Value> = day_list
            .into_iter()
            .map(|(date, (uncached, cached, out, models))| {
                json!({
                    "date": date,
                    "total": uncached + cached + out,
                    "uncached_in": uncached,
                    "cached_in": cached,
                    "out": out,
                    "models": models,
                })
            })
            .collect();

        let mut projects: Vec<String> = self
            .records
            .values()
            .map(|r| r.project.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut platforms: Vec<String> = self
            .records
            .values()
            .map(|r| r.platform.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        projects.sort();
        platforms.sort();

        let mut total_usd = 0.0;
        let mut unpriced = 0i64;
        for r in &rows {
            let c = record::cost(
                &r.model,
                r.uncached_in,
                if q.effective { 0 } else { r.cached_in },
                r.out,
                r.logged_usd,
                &pricing,
            );
            match c {
                Some(v) => total_usd += v,
                None => unpriced += 1,
            }
        }

        let mut recent_rows: Vec<&Record> = rows.clone();
        recent_rows.sort_by(|a, b| {
            b.timestamp
                .partial_cmp(&a.timestamp)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.line_no.cmp(&a.line_no))
        });
        let recent: Vec<Value> = recent_rows
            .iter()
            .take(q.recent_limit)
            .map(|r| {
                let c = record::cost(
                    &r.model,
                    r.uncached_in,
                    r.cached_in,
                    r.out,
                    r.logged_usd,
                    &pricing,
                );
                json!({
                    "time": if r.timestamp > 0.0 { timeutil::hms_of(r.timestamp) } else { "--:--:--".to_string() },
                    "platform": r.platform,
                    "model": r.model,
                    "project": r.project,
                    "total": r.total(),
                    "uncached_in": r.uncached_in,
                    "cached_in": r.cached_in,
                    "out": r.out,
                    "credit": r.credit,
                    "usd": r6o(c),
                    "source_file": r.source_file,
                    "line_no": r.line_no,
                })
            })
            .collect();

        json!({
            "version": crate::VERSION,
            "db_path": self.db_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            "revision": self.revision,
            "generated_at": if self.last_scan > 0.0 { timeutil::hms_of(self.last_scan) } else { "--:--:--".to_string() },
            "last_scan": self.last_scan,
            "last_added": self.last_added,
            "last_removed": self.last_removed,
            "last_error": self.last_error.clone(),
            "interval": self.conf.refresh_seconds,
            "range": q.range.clone(),
            "by": q.by.clone(),
            "unit": q.unit.clone(),
            "effective_only": q.effective,
            "platform_filter": if q.platform.is_empty() { "all".to_string() } else { q.platform.clone() },
            "project_filter": if q.project.is_empty() { "all".to_string() } else { q.project.clone() },
            "total": total.to_json(),
            "total_usd": r6(total_usd),
            "unpriced_models": unpriced,
            "total_credit": total.credit,
            "priced_models": pricing.len(),
            "records": rows.len(),
            "duplicates": self.duplicates,
            "bars": bars,
            "recent": recent,
            "daily": daily,
            "activity": activity,
            "projects": projects,
            "platforms": platforms,
            "sources": self.file_status().iter().map(|(k, v, t)| json!([k, v, t])).collect::<Vec<_>>(),
        })
    }

    /// 按用户指定的工作地址文件夹优先分类；未命中的沿用原项目名。
    pub fn workspace_view(&self, folders: &[String]) -> Value {
        #[derive(Default)]
        struct Agg {
            name: String,
            path: String,
            matched: bool,
            sum: Summary,
            usd: f64,
            platforms: BTreeMap<String, i64>,
            models: BTreeMap<String, (i64, f64)>,
        }
        let pricing = load_pricing();
        let mut groups: BTreeMap<String, Agg> = BTreeMap::new();
        for r in self.records.values() {
            let hit = match_folder(r, folders);
            let key = hit
                .map(|f| f.trim_end_matches(['\\', '/']).to_string())
                .unwrap_or_else(|| {
                    if r.project.is_empty() {
                        "未归类".to_string()
                    } else {
                        r.project.clone()
                    }
                });
            let e = groups.entry(key.clone()).or_insert_with(|| Agg {
                name: display_name(&key),
                path: hit.cloned().unwrap_or_default(),
                matched: hit.is_some(),
                ..Default::default()
            });
            e.sum.add(r);
            *e.platforms.entry(r.platform.clone()).or_default() += 1;
            if let Some(c) = record::cost(
                &r.model,
                r.uncached_in,
                r.cached_in,
                r.out,
                r.logged_usd,
                &pricing,
            ) {
                e.usd += c;
            }
            let m = e.models.entry(r.model.clone()).or_default();
            m.0 += r.total();
            if let Some(c) = record::cost(
                &r.model,
                r.uncached_in,
                r.cached_in,
                r.out,
                r.logged_usd,
                &pricing,
            ) {
                m.1 += c;
            }
        }
        let mut list: Vec<&Agg> = groups.values().collect();
        list.sort_by(|a, b| b.sum.total().cmp(&a.sum.total()));
        let items: Vec<Value> = list
            .into_iter()
            .map(|g| {
                let mut models: Vec<Value> = g
                    .models
                    .iter()
                    .map(|(k, (tok, usd))| {
                        json!({"key": k, "total": *tok, "usd": r6(*usd)})
                    })
                    .collect();
                models.sort_by(|a, b| b["total"].as_i64().unwrap_or(0).cmp(&a["total"].as_i64().unwrap_or(0)));
                models.truncate(5);
                json!({
                    "key": g.name,
                    "path": g.path,
                    "matched": g.matched,
                    "requests": g.sum.requests,
                    "total": g.sum.total(),
                    "uncached_in": g.sum.uncached_in,
                    "cached_in": g.sum.cached_in,
                    "out": g.sum.out,
                    "hit_rate": g.sum.hit_rate(),
                    "credit": r6(g.sum.credit),
                    "usd": r6(g.usd),
                    "platforms": g.platforms,
                    "models": models,
                })
            })
            .collect();
        json!({
            "ok": true,
            "version": crate::VERSION,
            "generated_at": if self.last_scan > 0.0 { timeutil::hms_of(self.last_scan) } else { "--:--:--".to_string() },
            "records": self.records.len(),
            "folders": folders.iter().map(|f| json!({"path": f, "name": display_name(f)})).collect::<Vec<_>>(),
            "workspaces": items,
        })
    }
}

fn norm_path(p: &str) -> String {
    p.trim().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase()
}

fn display_name(p: &str) -> String {
    p.trim_end_matches(['\\', '/'])
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(p)
        .to_string()
}

fn match_folder<'a>(r: &Record, folders: &'a [String]) -> Option<&'a String> {
    let cwd = if r.cwd.is_empty() { &r.project } else { &r.cwd };
    let n = norm_path(cwd);
    let base = norm_path(&display_name(cwd));
    folders.iter().find(|f| {
        let nf = norm_path(f);
        if n == nf || n.starts_with(&format!("{}\\", nf)) {
            return true;
        }
        !base.is_empty() && base == norm_path(&display_name(f))
    })
}

/// 全局共享状态：HTTP 线程与扫描线程共用。
pub struct Shared {
    pub live: Mutex<Live>,
    pub hwnd: Mutex<isize>,
    pub normal: Mutex<Option<(i32, i32, i32, i32)>>,
    pub was_max: Mutex<bool>,
    pub compact: Mutex<bool>,
    /// 本地服务根地址，供 HTTP 线程请求主线程弹出工作区窗口时使用。
    pub base_url: Mutex<String>,
}

impl Shared {
    pub fn new(live: Live) -> Shared {
        Shared {
            live: Mutex::new(live),
            hwnd: Mutex::new(0),
            normal: Mutex::new(None),
            was_max: Mutex::new(false),
            compact: Mutex::new(false),
            base_url: Mutex::new(String::new()),
        }
    }
}

/// 后台扫描线程。
pub fn spawn_scanner(shared: std::sync::Arc<Shared>) {
    std::thread::spawn(move || loop {
        let interval = {
            let mut live = match shared.live.lock() {
                Ok(v) => v,
                Err(p) => p.into_inner(),
            };
            live.scan();
            live.conf.refresh_seconds
        };
        std::thread::sleep(std::time::Duration::from_secs_f64(interval.max(0.5)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(cwd: &str, project: &str) -> Record {
        Record {
            cwd: cwd.to_string(),
            project: project.to_string(),
            ..Default::default()
        }
    }

    fn test_dir(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "tokentally-{}-{}-{}",
            label,
            std::process::id(),
            (timeutil::now() * 1e6) as u64
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn row(fingerprint: &str) -> Record {
        Record { fingerprint: fingerprint.into(), model: "test".into(), ..Default::default() }
    }

    #[test]
    fn switching_database_copies_records_and_cutoff_without_removing_source() {
        let dir = test_dir("db-copy");
        let source = dir.join("source.jsonl");
        let target = dir.join("nested").join("target.jsonl");
        ensure_db(&source).unwrap();
        append_records(&source, &[row("one"), row("two")]);
        fs::write(cutoff_path(&source), r#"{"cutoff":123.0}"#).unwrap();

        let mut live = Live::new(Config::default(), source.clone());
        live.switch_database(target.clone()).unwrap();

        assert_eq!(row_count(&source), 2);
        assert_eq!(row_count(&target), 2);
        assert_eq!(live.record_count(), 2);
        assert_eq!(live.cutoff, 123.0);
        assert!(cutoff_path(&target).is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn switching_to_existing_database_merges_by_fingerprint() {
        let dir = test_dir("db-merge");
        let source = dir.join("source.jsonl");
        let target = dir.join("target.jsonl");
        ensure_db(&source).unwrap();
        ensure_db(&target).unwrap();
        append_records(&source, &[row("one"), row("two")]);
        append_records(&target, &[row("one"), row("three")]);

        let mut live = Live::new(Config::default(), source.clone());
        live.switch_database(target.clone()).unwrap();

        assert_eq!(row_count(&source), 2);
        assert_eq!(row_count(&target), 3);
        assert_eq!(live.record_count(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_match_prefix_and_basename() {
        let folders = vec![r"H:/DevShield".to_string(), r"H:/token totaly".to_string()];
        // 子目录命中前缀
        assert_eq!(match_folder(&rec(r"H:/DevShield/src/ui", "别的名字"), &folders).map(String::as_str), Some(r"H:/DevShield"));
        // WorkBuddy 只留下目录名，按 basename 命中（不区分大小写）
        assert_eq!(match_folder(&rec("devshield", "devshield"), &folders).map(String::as_str), Some(r"H:/DevShield"));
        // 旧库没有 cwd 时用 project 兜底匹配
        assert_eq!(match_folder(&rec("", "token totaly"), &folders).map(String::as_str), Some(r"H:/token totaly"));
        // 未命中返回 None，由调用方回退原项目名
        assert!(match_folder(&rec(r"C:/Other", "Claw"), &folders).is_none());
    }

    #[test]
    fn path_display_and_case() {
        assert_eq!(display_name(r"H:/DevShield/"), "DevShield");
        assert_eq!(norm_path("H:/Token Totaly/"), r"h:\token totaly");
    }

    #[test]
    fn activity_start_covers_one_year() {
        assert_eq!(activity_start("2026-12-08"), "2025-12-09");
        assert_eq!(activity_start("2026-02-28"), "2025-03-01");
        // 区间跨到 2 月 29 日时为 366 天：2027-03-02 → 2028-03-01。
        assert_eq!(activity_start("2028-03-01"), "2027-03-02");
    }

    #[test]
    fn activity_sums_are_stable_and_ignore_date_range_filter() {
        let dir = test_dir("activity");
        let db = dir.join("db.jsonl");
        ensure_db(&db).unwrap();
        let today = timeutil::today().0;
        let yesterday = timeutil::add_days(&today, -1);
        let rows = [
            Record {
                fingerprint: "a".into(), date: today.clone(), model: "m".into(),
                uncached_in: 10, cached_in: 5, out: 2, requests: 1, ..Default::default()
            },
            Record {
                fingerprint: "b".into(), date: yesterday, model: "m".into(),
                uncached_in: 20, cached_in: 8, out: 4, requests: 2, ..Default::default()
            },
        ];
        append_records(&db, &rows);
        let live = Live::new(Config::default(), db);
        let mut q = Query::default();
        q.range = "day".into();
        let snap = live.snapshot(&q);
        let act = &snap["activity"];

        assert_eq!(act["start"], json!(activity_start(&today)));
        assert_eq!(act["end"], json!(today));
        let days = act["days"].as_array().unwrap();
        assert_eq!(days.len(), 2);
        let total: i64 = days.iter().map(|d| d["total"].as_i64().unwrap()).sum();
        let cached: i64 = days.iter().map(|d| d["cached_in"].as_i64().unwrap()).sum();
        let requests: i64 = days.iter().map(|d| d["requests"].as_i64().unwrap()).sum();
        assert_eq!(total, 49);
        assert_eq!(cached, 13);
        assert_eq!(requests, 3);
        // 日期范围缩到「今天」时，原柱状图只剩一天，活动热力图仍保留全年数据。
        assert_eq!(snap["daily"].as_array().unwrap().len(), 1);

        q.effective = true;
        let effective = live.snapshot(&q);
        let days = effective["activity"]["days"].as_array().unwrap();
        let total: i64 = days.iter().map(|d| d["total"].as_i64().unwrap()).sum();
        assert_eq!(total, 36);
        let _ = fs::remove_dir_all(&dir);
    }

    /// 端到端：Claude / Gemini 适配器接进扫描流程后能被发现、解析并跨批去重。
    /// 样本按两平台的公开日志格式构造（本机无真实日志，标未实测）。
    #[test]
    fn claude_and_gemini_scan_end_to_end() {
        let dir = test_dir("platforms");
        let claude_dir = dir.join("claude").join("projects").join("H--TokenTally");
        fs::create_dir_all(&claude_dir).unwrap();
        let claude_file = claude_dir.join("sess.jsonl");
        let head = r#"{"type":"user","timestamp":"2026-12-08T02:00:00.000Z","cwd":"H:\\TokenTally","message":{"role":"user"}}"#;
        let turn = r#"{"type":"assistant","timestamp":"2026-12-08T02:00:05.000Z","cwd":"H:\\TokenTally","message":{"id":"msg_a","model":"claude-sonnet-5-5","usage":{"input_tokens":12,"output_tokens":345,"cache_read_input_tokens":6789,"cache_creation_input_tokens":1000}}}"#;
        fs::write(&claude_file, format!("{}\n{}\n", head, turn)).unwrap();

        let ghash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let gem_dir = dir.join("gemini").join("tmp").join(ghash).join("chats");
        fs::create_dir_all(&gem_dir).unwrap();
        let gem_file = gem_dir.join("session-2026-12-08T03-00.json");
        let doc = r#"{"sessionId":"g1","projectHash":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","messages":[{"id":"m1","timestamp":"2026-12-08T03:00:01.000Z","type":"user"},{"id":"m2","timestamp":"2026-12-08T03:00:05.000Z","type":"gemini","model":"gemini-3.8-flash","tokens":{"input":1000,"output":200,"cached":600,"thoughts":50,"tool":20,"total":1270}}]}"#;
        fs::write(&gem_file, doc).unwrap();

        let mut conf = Config::default();
        conf.platforms.insert(
            CLAUDE.to_string(),
            PlatformSpec {
                root: dir.join("claude").join("projects").to_string_lossy().to_string(),
                pattern: "*.jsonl".into(),
                enabled: true,
            },
        );
        conf.platforms.insert(
            GEMINI.to_string(),
            PlatformSpec {
                root: dir.join("gemini").join("tmp").to_string_lossy().to_string(),
                pattern: "session-*.json*".into(),
                enabled: true,
            },
        );
        let db = dir.join("db.jsonl");
        let mut live = Live::new(conf, db);

        let (added, _) = live.scan();
        assert_eq!(added, 2, "Claude 一条 + Gemini 一条");
        let recs = live.records();
        let claude = recs.iter().find(|r| r.platform == CLAUDE).unwrap();
        assert_eq!(claude.project, "TokenTally");
        assert_eq!(claude.uncached_in, 1012);
        assert_eq!(claude.cached_in, 6789);
        let gemini = recs.iter().find(|r| r.platform == GEMINI).unwrap();
        assert_eq!(gemini.uncached_in, 420);
        assert_eq!(gemini.out, 250);

        // 未变化的文件不重复解析，也不产生重复记录
        let (again, _) = live.scan();
        assert_eq!(again, 0);
        assert_eq!(live.record_count(), 2);

        // 追加一行后只补这一条
        let mut body = fs::read_to_string(&claude_file).unwrap();
        body.push_str(r#"{"type":"assistant","timestamp":"2026-12-08T05:00:00.000Z","cwd":"H:\\TokenTally","message":{"id":"msg_c","model":"claude-haiku-5-5","usage":{"input_tokens":5,"output_tokens":60,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}"#);
        body.push('\n');
        fs::write(&claude_file, body).unwrap();
        let (more, _) = live.scan();
        assert_eq!(more, 1);
        assert_eq!(live.record_count(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    /// 端到端：Qwen Code / Cline / Aider 三个第二批平台能被发现并入库。
    /// 样本按公开格式构造（本机未安装），标「测试」档。
    #[test]
    fn qwen_cline_aider_scan_end_to_end() {
        let dir = test_dir("platforms2");

        let qwen_dir = dir.join("qwen").join("projects").join("h-TokenTally").join("chats");
        fs::create_dir_all(&qwen_dir).unwrap();
        let qwen_file = qwen_dir.join("sess.jsonl");
        let qwen = concat!(
            r#"{"uuid":"q1","timestamp":"2026-12-08T06:00:00.000Z","type":"user","cwd":"H://TokenTally","message":{"role":"user"}}"#,
            "\n",
            r#"{"uuid":"q2","timestamp":"2026-12-08T06:00:05.000Z","type":"assistant","cwd":"H://TokenTally","model":"qwen3-coder-plus","message":{"role":"model"},"usageMetadata":{"promptTokenCount":1200,"cachedContentTokenCount":800,"candidatesTokenCount":300,"thoughtsTokenCount":50,"toolUsePromptTokenCount":20}}"#,
            "\n"
        );
        fs::write(&qwen_file, qwen).unwrap();

        let cline_task = dir.join("cline").join("tasks").join("1717000000000");
        fs::create_dir_all(&cline_task).unwrap();
        fs::write(
            cline_task.join("api_conversation_history.json"),
            r##"[{"role":"user","content":[{"type":"text","text":"# Current Working Directory (H://Consul) Files"}]},{"role":"assistant","model":"claude-sonnet-5-5","content":[]}]"##,
        )
        .unwrap();
        let payload = r#"{"tokensIn":500,"tokensOut":80,"cacheReads":200,"cacheWrites":100,"cost":0.0123}"#;
        let ui = format!(
            r#"[{{"ts":1717000000000,"type":"say","say":"api_req_started","text":{}}}]"#,
            serde_json::to_string(payload).unwrap()
        );
        let cline_file = cline_task.join("ui_messages.json");
        fs::write(&cline_file, &ui).unwrap();

        let aider_dir = dir.join("aider");
        fs::create_dir_all(&aider_dir).unwrap();
        let aider_file = aider_dir.join("analytics.jsonl");
        let aider = concat!(
            r#"{"event":"cli session","properties":{"main_model":"gpt-5.6-sol"},"time":1796440000}"#,
            "\n",
            r#"{"event":"message_send","properties":{"prompt_tokens":1200,"completion_tokens":340,"cost":0.02},"time":1796440100}"#,
            "\n"
        );
        fs::write(&aider_file, aider).unwrap();

        let mut conf = Config::default();
        let spec = |root: std::path::PathBuf, pattern: &str| PlatformSpec {
            root: root.to_string_lossy().to_string(),
            pattern: pattern.into(),
            enabled: true,
        };
        conf.platforms.insert(QWEN.to_string(), spec(dir.join("qwen"), "*.json*"));
        conf.platforms.insert(CLINE.to_string(), spec(dir.join("cline"), "ui_messages.json"));
        conf.platforms.insert(AIDER.to_string(), spec(aider_dir.clone(), "analytics.jsonl"));

        let db = dir.join("db.jsonl");
        let mut live = Live::new(conf, db);
        let (added, _) = live.scan();
        assert_eq!(added, 3, "三个平台各一条");

        let recs = live.records();
        let q = recs.iter().find(|r| r.platform == QWEN).unwrap();
        assert_eq!(q.project, "TokenTally");
        assert_eq!(q.uncached_in, 420);
        assert_eq!(q.cached_in, 800);
        assert_eq!(q.out, 350);
        let c = recs.iter().find(|r| r.platform == CLINE).unwrap();
        assert_eq!(c.model, "claude-sonnet-5-5");
        assert_eq!(c.project, "Consul");
        assert_eq!(c.out, 80);
        let a = recs.iter().find(|r| r.platform == AIDER).unwrap();
        assert_eq!(a.model, "gpt-5.6-sol");
        assert_eq!(a.uncached_in, 1200);

        // 三个平台在数据源状态里各自带档位
        let status = live.file_status();
        let tier = |name: &str| {
            status
                .iter()
                .find(|(k, _, _)| k == name)
                .map(|(_, _, t)| *t)
                .unwrap()
        };
        assert_eq!(tier(QWEN), "测试");
        assert_eq!(tier(CLINE), "测试");
        assert_eq!(tier(AIDER), "测试");

        // 整文档型（Cline）内容变化后整份重解析但不重复入库
        fs::write(&cline_file, &ui).unwrap();
        let (again, _) = live.scan();
        assert_eq!(again, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
