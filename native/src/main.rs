//! TokenTally 原生版入口：单一 exe，无 Python 运行时、无解包。
//!
//! 用法与 Python 版一致：
//!   TokenTally.exe                 打开面板
//!   TokenTally.exe --compact       以精简窗开场
//!   TokenTally.exe --port 8765     指定端口
//!   TokenTally.exe --web           只起服务并打开浏览器
//!   TokenTally.exe --selftest      打包自检
//!   TokenTally.exe --dbinfo        本地库概览
//!   TokenTally.exe --merge <文件>  合并另一台电脑的库

#![windows_subsystem = "windows"]

mod adapters;
mod config;
mod discover;
mod record;
mod server;
mod store;
mod timeutil;
mod ui;
mod ui_settings;
mod webview2;
mod win32;

use record::Record;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use store::{Live, Query, Shared};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const NORMAL_W: i32 = 1180;
const NORMAL_H: i32 = 820;

extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
    fn ShellExecuteW(
        hwnd: isize,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 启动失败时落盘，避免窗口版没有控制台看不到原因。
fn write_log(text: &str) {
    let dir = config::exe_dir();
    let stamp = format!("[{}] {}\n", VERSION, text);
    let _ = std::fs::write(dir.join("tokentally-crash.log"), stamp.as_bytes());
    let _ = std::fs::write(std::env::temp_dir().join("tokentally-crash.log"), stamp.as_bytes());
}

fn notify(title: &str, text: &str) {
    let t = wide(text);
    let c = wide(title);
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), 0x40) };
}

fn open_browser(url: &str) {
    let op = wide("open");
    let file = wide(url);
    unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
}

fn db_summary(path: &PathBuf) -> Value {
    let rows: Vec<Record> = store::load_db(path);
    let mut models = std::collections::BTreeSet::new();
    let mut projects = std::collections::BTreeSet::new();
    let mut dates: Vec<String> = Vec::new();
    let mut tokens = 0i64;
    let mut credit = 0.0f64;
    let mut logged = 0.0f64;
    for r in &rows {
        models.insert(r.model.clone());
        projects.insert(r.project.clone());
        if !r.date.is_empty() {
            dates.push(r.date.clone());
        }
        tokens += r.total();
        credit += r.credit;
        logged += r.logged_usd;
    }
    dates.sort();
    json!({
        "records": rows.len(),
        "models": models.len(),
        "projects": projects.len(),
        "first_date": dates.first().cloned(),
        "last_date": dates.last().cloned(),
        "tokens": tokens,
        "credit": credit,
        "logged_usd": logged,
    })
}

fn cmd_dbinfo() -> i32 {
    let conf = config::load_config();
    let db = selected_database_path(&conf);
    let s = db_summary(&db);
    let text = format!(
        "本地库：{}\n记录 {} 条 · 模型 {} · 项目 {}\n日期 {} ~ {}\nToken {} · 积分 {:.2}",
        db.display(),
        s["records"],
        s["models"],
        s["projects"],
        s["first_date"].as_str().unwrap_or("-"),
        s["last_date"].as_str().unwrap_or("-"),
        s["tokens"],
        s["credit"].as_f64().unwrap_or(0.0)
    );
    notify("TokenTally 本地库", &text);
    0
}

fn cmd_merge(source: &str) -> i32 {
    let conf = config::load_config();
    let target = selected_database_path(&conf);
    let src = PathBuf::from(source);
    if !src.is_file() {
        notify("TokenTally 合并失败", &format!("源库不存在：{}", source));
        return 1;
    }
    let rows = store::load_db(&src);
    if rows.is_empty() {
        notify("TokenTally 合并失败", "源库没有可合并的记录");
        return 1;
    }
    let existing: std::collections::HashSet<String> = store::load_db(&target)
        .into_iter()
        .map(|r| r.fingerprint)
        .collect();
    let fresh: Vec<Record> = rows
        .iter()
        .filter(|r| !existing.contains(&r.fingerprint))
        .cloned()
        .collect();
    if !fresh.is_empty() {
        store::append_records(&target, &fresh);
    }
    notify(
        "TokenTally 合并完成",
        &format!(
            "已合并：{}\n新增 {} 条，跳过重复 {} 条\n目标库：{}",
            src.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            fresh.len(),
            rows.len() - fresh.len(),
            target.display()
        ),
    );
    0
}

fn selected_database_path(conf: &config::Config) -> PathBuf {
    let configured = ui_settings::load().database_path;
    if configured.trim().is_empty() {
        return config::db_path(conf, None);
    }
    let path = config::expand_home(&configured);
    if path.is_absolute() {
        path
    } else {
        config::exe_dir().join(path)
    }
}

#[cfg(test)]
mod database_path_tests {
    use super::*;

    #[test]
    fn configured_database_path_preserves_absolute_path_and_anchors_relative_path() {
        let conf = config::load_config();
        let dir = config::exe_dir();
        let abs = if cfg!(windows) {
            r"C:\\TokenTallyData\\main.jsonl"
        } else {
            "/tmp/tokentally/main.jsonl"
        };
        let saved = ui_settings::save(&json!({"database_path": abs}));
        assert!(saved.is_some());
        assert_eq!(selected_database_path(&conf), PathBuf::from(abs));
        let saved = ui_settings::save(&json!({"database_path": "nested/main.jsonl"}));
        assert!(saved.is_some());
        assert_eq!(selected_database_path(&conf), dir.join("nested/main.jsonl"));
        let saved = ui_settings::save(&json!({"database_path": ""}));
        assert!(saved.is_some());
    }
}

/// 扫描性能基准：每轮清空本地库与旁挂状态，做一次冷启动全量扫描，
/// 紧接着再做一次增量扫描。结果同时写文件（GUI 子系统下 stdout 不可见）。
fn cmd_bench(rounds: usize, db: PathBuf) -> i32 {
    let rounds = rounds.max(1);
    let out_path = db.with_extension("bench.json");
    let mut full: Vec<f64> = Vec::with_capacity(rounds);
    let mut incr: Vec<f64> = Vec::with_capacity(rounds);
    let mut append_ms: Vec<f64> = Vec::with_capacity(rounds);
    let mut snap_ms: Vec<f64> = Vec::with_capacity(rounds);
    let mut records = 0usize;
    let mut files = 0usize;
    let mut tokens = 0i64;
    for _ in 0..rounds {
        store::bench_reset(&db);
        let conf = config::load_config();
        let mut live = Live::new(conf, db.clone());
        let t0 = std::time::Instant::now();
        let (added, _removed) = live.scan();
        full.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t1 = std::time::Instant::now();
        let _ = live.scan();
        incr.push(t1.elapsed().as_secs_f64() * 1000.0);
        // 面板快照（含筛选、分桶、12 个月热力图）：每次前端刷新都要跑一遍
        let t_snap = std::time::Instant::now();
        let _ = live.snapshot(&Query::default());
        snap_ms.push(t_snap.elapsed().as_secs_f64() * 1000.0);
        records = live.record_count();
        files = live.file_status().iter().map(|(_, n, _)| n).sum();
        tokens = live.records().iter().map(|r| r.total()).sum();
        // 落盘序列化单独计时：相当于把内存表重新写一遍
        let rows: Vec<Record> = live.records().into_iter().cloned().collect();
        let tmp = db.with_extension("append.jsonl");
        let _ = std::fs::remove_file(&tmp);
        let t2 = std::time::Instant::now();
        store::append_records(&tmp, &rows);
        append_ms.push(t2.elapsed().as_secs_f64() * 1000.0);
        let _ = std::fs::remove_file(&tmp);
        if added < 0 {
            records = 0;
        }
    }
    // 热启动：库已存在时的加载耗时
    let t3 = std::time::Instant::now();
    let warm = Live::new(config::load_config(), db.clone());
    let warm_ms = t3.elapsed().as_secs_f64() * 1000.0;
    let warm_records = warm.record_count();
    let median = |v: &mut Vec<f64>| -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if v.is_empty() {
            0.0
        } else {
            v[v.len() / 2]
        }
    };
    let report = json!({
        "version": VERSION,
        "rounds": rounds,
        "records": records,
        "files": files,
        "tokens": tokens,
        "full_ms": full,
        "incr_ms": incr,
        "append_ms": append_ms,
        "snapshot_ms": snap_ms,
        "median_full_ms": median(&mut full.clone()),
        "median_incr_ms": median(&mut incr.clone()),
        "median_append_ms": median(&mut append_ms.clone()),
        "median_snapshot_ms": median(&mut snap_ms.clone()),
        "min_full_ms": full.iter().cloned().fold(f64::MAX, f64::min),
        "warm_ms": warm_ms,
        "warm_records": warm_records,
        "records_per_sec": if full.is_empty() || full[0] <= 0.0 { 0.0 } else {
            (records as f64) / (full[0] / 1000.0)
        },
    });
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    let _ = std::fs::write(&out_path, &text);
    println!("{}", text);
    let _ = std::fs::remove_file(&db);
    store::bench_reset(&db);
    0
}

fn cmd_selftest() -> i32 {
    let html = config::app_html();
    let mut checks = serde_json::Map::new();
    checks.insert(
        "html".into(),
        json!({
            "bytes": html.len(),
            "has_compact": html.contains("compactWin"),
            "has_tabs": html.contains("compactTabs"),
            "no_external": !html.contains("http://") && !html.contains("https://"),
        }),
    );
    let pricing = config::load_pricing();
    checks.insert("pricing".into(), json!({"models": pricing.len()}));

    let tmp = std::env::temp_dir().join(format!("tokentally-selftest-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let db = tmp.join("selftest.jsonl");
    let mut conf = config::load_config();
    conf.max_file_mb = 5;
    let mut live = Live::new(conf, db.clone());
    let (added, _removed) = live.scan();
    let snap = live.snapshot(&Query {
        top: Some(5),
        ..Default::default()
    });
    checks.insert(
        "scan".into(),
        json!({
            "added": added,
            "records": live.record_count(),
            "total": snap["total"]["total"],
            "bars": snap["bars"].as_array().map(|v| v.len()).unwrap_or(0),
            "error": snap["last_error"],
        }),
    );
    let rows = store::row_count(&db);
    checks.insert(
        "db".into(),
        json!({
            "path": db.to_string_lossy(),
            "rows": rows,
            "bytes": std::fs::metadata(&db).map(|m| m.len()).unwrap_or(0),
        }),
    );
    let ok = checks["html"]["has_compact"].as_bool().unwrap_or(false)
        && checks["html"]["no_external"].as_bool().unwrap_or(false)
        && checks["scan"]["records"].as_i64().unwrap_or(0) > 0
        && rows > 0;
    let _ = std::fs::remove_file(&db);
    let _ = std::fs::remove_dir(&tmp);

    let result = json!({
        "version": VERSION,
        "ok": ok,
        "checks": Value::Object(checks),
    });
    let out = std::env::var("TOKENTALLY_SELFTEST_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("tokentally-selftest.json"));
    let text = serde_json::to_string_pretty(&result).unwrap_or_default();
    let _ = std::fs::write(out, text);
    if ok {
        0
    } else {
        1
    }
}

fn run_desktop(port: u16, compact_arg: bool) -> i32 {
    let conf = config::load_config();
    let settings = ui_settings::load();
    let db = selected_database_path(&conf);
    if let Err(e) = store::ensure_db(&db) {
        notify("TokenTally 数据库创建失败", &format!("无法在以下位置创建本地数据库：\n{}\n\n{}", db.display(), e));
        return 1;
    }
    let mut live = Live::new(conf, db);
    let (first_added, _) = live.scan();
    if !settings.database_notice_shown {
        let _ = ui_settings::save(&json!({"database_notice_shown": true}));
        notify(
            "TokenTally 本地数据库",
            &format!(
                "已完成启动扫描，新增 {} 条记录。\n\n本地数据库路径：\n{}\n\n可在「设置 → 本地数据库」中更改存储位置。",
                first_added,
                live.db_path.display()
            ),
        );
    }
    let shared = Arc::new(Shared::new(live));
    let event_loop = ui::new_event_loop();
    let proxy = event_loop.create_proxy();
    let actual = server::start(shared.clone(), port, proxy.clone());
    *shared.base_url.lock().unwrap() = format!("http://127.0.0.1:{}", actual);
    store::spawn_scanner(shared.clone());

    let settings = ui_settings::load();
    let compact = compact_arg || settings.compact;
    let view = std::env::args()
        .skip(1)
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[0] == "--view")
        .map(|w| w[1].clone())
        .unwrap_or_default();
    let view_q = if view == "recent" { "&view=recent" } else { "" };
    let url = if compact {
        format!("http://127.0.0.1:{}/?oswin=1&compact=1{}", actual, view_q)
    } else {
        format!("http://127.0.0.1:{}/?oswin=1{}", actual, view_q)
    };
    let (w, h) = if compact {
        (320, 470)
    } else {
        (NORMAL_W, NORMAL_H)
    };
    let workspace_url = format!("http://127.0.0.1:{}/?oswin=1&workspace=1", actual);
    match ui::run(shared, url, workspace_url, compact, w, h, event_loop, proxy) {
        Ok(()) => 0,
        Err(e) => {
            write_log(&e);
            notify("TokenTally 启动失败", &e);
            1
        }
    }
}

fn run_web(port: u16) -> i32 {
    let conf = config::load_config();
    let db = selected_database_path(&conf);
    let mut live = Live::new(conf, db);
    live.scan();
    let shared = Arc::new(Shared::new(live));
    let _event_loop = ui::new_event_loop();
    let proxy = _event_loop.create_proxy();
    let actual = server::start(shared.clone(), port, proxy);
    store::spawn_scanner(shared.clone());
    let url = format!("http://127.0.0.1:{}/", actual);
    println!("TokenTally v{} 实时面板已启动：{}", VERSION, url);
    open_browser(&url);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value_of =
        |flag: &str| -> Option<String> { args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned()) };

    if has("--version") || has("-V") {
        println!("TokenTally v{}", VERSION);
        return;
    }
    if has("--selftest") {
        std::process::exit(cmd_selftest());
    }
    if has("--bench") {
        let rounds = args
            .iter()
            .position(|a| a == "--bench")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(5);
        let db = value_of("--database").map(PathBuf::from).unwrap_or_else(|| {
            std::env::temp_dir().join(format!("tt-bench-{}.jsonl", std::process::id()))
        });
        std::process::exit(cmd_bench(rounds, db));
    }
    if has("--check") || has("--dump") {
        let conf = config::load_config();
        let db = value_of("--database")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join(format!("tt-check-{}.jsonl", std::process::id())));
        let mut live = Live::new(conf, db.clone());
        let (added, removed) = live.scan();
        let snap = live.snapshot(&Query::default());
        let sources = live.file_status();
        if let Some(out) = value_of("--dump") {
            let text = serde_json::to_string_pretty(&snap).unwrap_or_default();
            let _ = std::fs::write(out, text);
        }
        if value_of("--database").is_none() {
            let _ = std::fs::remove_file(&db);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "version": VERSION,
                "added": added,
                "removed": removed,
                "records": live.record_count(),
                "total": snap["total"]["total"],
                "bars": snap["bars"].as_array().map(|v| v.len()).unwrap_or(0),
                "recent": snap["recent"].as_array().map(|v| v.len()).unwrap_or(0),
                "daily": snap["daily"].as_array().map(|v| v.len()).unwrap_or(0),
                "projects": snap["projects"],
                "platforms": snap["platforms"],
                "sources": sources
                    .iter()
                    .map(|(k, v, t)| json!([k, v, t]))
                    .collect::<Vec<_>>(),
                "error": snap["last_error"],
            }))
            .unwrap_or_default()
        );
        return;
    }
    if has("--dbinfo") {
        std::process::exit(cmd_dbinfo());
    }
    if let Some(src) = value_of("--merge") {
        std::process::exit(cmd_merge(&src));
    }
    // 把 .jsonl 直接拖到 exe 图标上时，等同于 --merge
    if args.len() == 1 && args[0].to_lowercase().ends_with(".jsonl") {
        let p = args[0].clone();
        std::process::exit(cmd_merge(&p));
    }
    if has("--web") {
        let port = value_of("--port").and_then(|v| v.parse().ok()).unwrap_or(8765);
        std::process::exit(run_web(port));
    }
    let port = value_of("--port").and_then(|v| v.parse().ok()).unwrap_or(0);
    std::process::exit(run_desktop(port, has("--compact")));
}
