//! 本地 HTTP 服务：只监听 127.0.0.1，无外部请求、无遥测。
//!
//! 同时承载界面与窗口控制接口（/api/ui/*），供内嵌 WebView 的精简窗调用。

use crate::config;
use crate::record::Record;
use crate::store::{append_records, load_db, Query, Shared};
use crate::timeutil;
use crate::ui::{Proxy, UserEvent};
use crate::ui_settings;
use crate::win32;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tao::window::ResizeDirection;

/// 导入的 JSONL 经过 JSON 转义会膨胀，给到 64MB；本地服务只监听 127.0.0.1。
const MAX_BODY: usize = 64 << 20;
/// 清空确认令牌的有效期（秒），避免误触后长时间仍可提交。
const CLEAR_TOKEN_TTL: f64 = 180.0;
static CLEAR_TOKEN: Mutex<Option<(String, f64)>> = Mutex::new(None);

/// 注入到内嵌 WebView 的桥接层：把 pywebview 的 api 形态映射到本地 HTTP。
const SHIM: &str = r#"<script>
(function(){
  function req(m,args){
    var q="",body=null,opt={method:"GET"};
    if(m==="enter_compact"){q="?w="+encodeURIComponent(args[0])+"&h="+encodeURIComponent(args[1]);opt.method="POST";}
    else if(m==="apply_alpha"){q="?v="+encodeURIComponent(args[0]);opt.method="POST";}
    else if(m==="save_settings"){opt.method="POST";body=JSON.stringify(args[0]||{});}
    else if(m==="open_workspaces"||m==="exit_compact"){opt.method="POST";}
    if(body!==null)opt.body=body;
    return fetch("/api/ui/"+m+q,opt).then(function(r){return r.json()})
      .catch(function(){return {ok:false}});
  }
  var api={};
  ["load_settings","save_settings","enter_compact","exit_compact","apply_alpha","open_workspaces"].forEach(function(m){
    api[m]=function(){return req(m,[].slice.call(arguments));};
  });
  window.pywebview={api:api};
  var fire=function(){window.dispatchEvent(new Event("pywebviewready"));};
  if(document.readyState==="loading"){
    document.addEventListener("DOMContentLoaded",fire);
  }else{fire();}
})();
</script>
"#;

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_map(query: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut it = pair.splitn(2, '=');
        let k = percent_decode(it.next().unwrap_or(""));
        let v = percent_decode(it.next().unwrap_or(""));
        map.insert(k, v);
    }
    map
}

struct Request {
    method: String,
    path: String,
    query: String,
    body: String,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };
    let mut content_length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 {
            break;
        }
        let trimmed = header.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = String::new();
    if content_length > 0 {
        let mut buf = vec![0u8; content_length.min(MAX_BODY)];
        let mut read = 0;
        while read < buf.len() {
            match reader.read(&mut buf[read..]) {
                Ok(0) => break,
                Ok(n) => read += n,
                Err(_) => break,
            }
        }
        body = String::from_utf8_lossy(&buf[..read]).to_string();
    }
    Some(Request { method, path, query, body })
}

fn respond(stream: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {} OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        code,
        ctype,
        body.len()
    );
    let mut out = head.into_bytes();
    out.extend_from_slice(body);
    let _ = stream.write_all(&out);
    let _ = stream.flush();
}

fn respond_json(stream: &mut TcpStream, code: u16, value: &Value) {
    let text = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    respond(stream, code, "application/json; charset=utf-8", text.as_bytes());
}

fn snapshot_of(shared: &Arc<Shared>, q: &std::collections::HashMap<String, String>) -> Value {
    let get = |k: &str, d: &str| q.get(k).cloned().unwrap_or_else(|| d.to_string());
    let query = Query {
        range: get("range", "all"),
        by: get("by", "model"),
        platform: get("platform", "all"),
        project: get("project", "all"),
        top: q.get("top").and_then(|v| v.parse::<usize>().ok()),
        effective: get("effective", "0") == "1",
        unit: get("unit", "token"),
        recent_limit: 8,
    };
    let live = shared.live.lock().unwrap();
    live.snapshot(&query)
}

// ---------------------------------------------------------------- 数据管理

#[derive(Default, Clone)]
struct DataFilter {
    range: String,
    start: String,
    end: String,
    platform: String,
    project: String,
    model: String,
}

impl DataFilter {
    fn from_query(q: &std::collections::HashMap<String, String>) -> DataFilter {
        let get = |k: &str| q.get(k).cloned().unwrap_or_default();
        let mut f = DataFilter {
            range: get("range"),
            start: get("start"),
            end: get("end"),
            platform: get("platform"),
            project: get("project"),
            model: get("model"),
        };
        let (today, weekday) = timeutil::today();
        match f.range.as_str() {
            "day" | "today" => {
                f.start = today.clone();
                f.end = today;
            }
            "week" => {
                f.start = timeutil::add_days(&today, -(weekday as i64));
                f.end = today;
            }
            "month" => {
                f.start = timeutil::month_start(&today);
                f.end = today;
            }
            "last7" => {
                f.start = timeutil::add_days(&today, -6);
                f.end = today;
            }
            "last30" => {
                f.start = timeutil::add_days(&today, -29);
                f.end = today;
            }
            "custom" => {}
            _ => {
                f.range = "all".into();
                f.start.clear();
                f.end.clear();
            }
        }
        if f.platform == "all" {
            f.platform.clear();
        }
        if f.project == "all" {
            f.project.clear();
        }
        f
    }

    fn matches(&self, r: &Record) -> bool {
        if !self.start.is_empty() && r.date.as_str() < self.start.as_str() {
            return false;
        }
        if !self.end.is_empty() && r.date.as_str() > self.end.as_str() {
            return false;
        }
        if !self.platform.is_empty() && r.platform != self.platform {
            return false;
        }
        if !self.project.is_empty() && r.project != self.project {
            return false;
        }
        if !self.model.is_empty()
            && !r.model.to_lowercase().contains(&self.model.to_lowercase())
        {
            return false;
        }
        true
    }

    fn tag(&self) -> String {
        let mut tag = if self.range.is_empty() {
            "all".to_string()
        } else {
            self.range.clone()
        };
        if !self.start.is_empty() {
            tag.push('-');
            tag.push_str(&self.start.replace('-', ""));
        }
        if !self.end.is_empty() {
            tag.push('-');
            tag.push_str(&self.end.replace('-', ""));
        }
        tag.chars().take(60).collect()
    }
}

fn archive_dir() -> PathBuf {
    let configured = ui_settings::load().archive_dir;
    if configured.trim().is_empty() {
        crate::config::exe_dir().join("archives")
    } else {
        crate::config::expand_home(&configured)
    }
}

fn file_stamp() -> String {
    let (y, m, d, h, mi, s) = timeutil::local_parts(timeutil::now());
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", y, m, d, h, mi, s)
}

fn unique_path(dir: &PathBuf, stem: &str) -> PathBuf {
    let mut path = dir.join(format!("{}.jsonl", stem));
    for i in 2..1000 {
        if !path.exists() {
            break;
        }
        path = dir.join(format!("{}-{}.jsonl", stem, i));
    }
    path
}

fn to_jsonl(rows: &[&Record], meta: &Value) -> String {
    let mut buf = format!("{{\"_meta\": {}}}\n", meta);
    for r in rows {
        buf.push_str(&serde_json::to_string(&r.to_json()).unwrap_or_default());
        buf.push('\n');
    }
    buf
}

/// 导入容错：跳过 _meta、坏行与无指纹行；同时兼容 JSON 数组（网页版手写导出）。
fn parse_import(text: &str) -> (Vec<Record>, usize) {
    let mut out = Vec::new();
    let mut bad = 0usize;
    let trimmed = text.trim();
    let values: Vec<Value> = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<Value>>(trimmed).unwrap_or_default()
    } else {
        Vec::new()
    };
    let feed = |v: Value, out: &mut Vec<Record>, bad: &mut usize| {
        let fp = v.get("fingerprint").and_then(|x| x.as_str()).unwrap_or("");
        if fp.is_empty() {
            *bad += 1;
            return;
        }
        out.push(Record::from_json(&v));
    };
    if !values.is_empty() {
        for v in values {
            feed(v, &mut out, &mut bad);
        }
    } else {
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.contains("\"_meta\"") {
                continue;
            }
            match serde_json::from_str::<Value>(t) {
                Ok(v) => feed(v, &mut out, &mut bad),
                Err(_) => bad += 1,
            }
        }
    }
    (out, bad)
}

fn selected(shared: &Arc<Shared>, f: &DataFilter) -> Vec<Record> {
    let live = shared.live.lock().unwrap();
    live.records()
        .into_iter()
        .filter(|r| f.matches(r))
        .cloned()
        .collect()
}

fn data_info(shared: &Arc<Shared>) -> Value {
    let live = shared.live.lock().unwrap();
    let rows = live.records();
    let mut platforms: Vec<String> = Vec::new();
    let mut projects: Vec<String> = Vec::new();
    let mut first = String::new();
    let mut last = String::new();
    for r in &rows {
        if !platforms.iter().any(|x| x == &r.platform) {
            platforms.push(r.platform.clone());
        }
        if !projects.iter().any(|x| x == &r.project) {
            projects.push(r.project.clone());
        }
        if first.is_empty() || r.date < first {
            first = r.date.clone();
        }
        if last.is_empty() || r.date > last {
            last = r.date.clone();
        }
    }
    platforms.sort();
    projects.sort();
    let dir = archive_dir();
    json!({
        "ok": true,
        "db_path": live.db_path.to_string_lossy().to_string(),
        "db_name": live.db_path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(),
        "records": rows.len(),
        "archive_dir": dir.to_string_lossy().to_string(),
        "archive_exists": dir.is_dir(),
        "cutoff": live.cutoff,
        "platforms": platforms,
        "projects": projects,
        "first_date": first,
        "last_date": last,
    })
}

fn data_preview(shared: &Arc<Shared>, f: &DataFilter) -> Value {
    let rows = selected(shared, f);
    let refs: Vec<&Record> = rows.iter().collect();
    let sum = crate::record::summarize(&refs);
    let mut first = String::new();
    let mut last = String::new();
    for r in &rows {
        if first.is_empty() || r.date < first {
            first = r.date.clone();
        }
        if last.is_empty() || r.date > last {
            last = r.date.clone();
        }
    }
    json!({
        "ok": true,
        "records": rows.len(),
        "tokens": sum.total(),
        "requests": sum.requests,
        "first_date": first,
        "last_date": last,
        "filter": {
            "range": f.range, "start": f.start, "end": f.end,
            "platform": f.platform, "project": f.project, "model": f.model,
        }
    })
}

fn data_export(shared: &Arc<Shared>, f: &DataFilter) -> Result<Value, String> {
    let rows = selected(shared, f);
    if rows.is_empty() {
        return Err("所选范围内没有记录，未生成导出文件".to_string());
    }
    let dir = archive_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("存档目录不可创建：{}", e))?;
    let sum = crate::record::summarize(&rows.iter().collect::<Vec<_>>());
    let meta = json!({
        "schema_version": "1",
        "exported_at": timeutil::hms_of(timeutil::now()),
        "export_date": timeutil::today().0,
        "records": rows.len(),
        "tokens": sum.total(),
        "filter": {
            "range": f.range, "start": f.start, "end": f.end,
            "platform": f.platform, "project": f.project, "model": f.model,
        }
    });
    let text = to_jsonl(&rows.iter().collect::<Vec<_>>(), &meta);
    let path = unique_path(&dir, &format!("tokentally-{}", f.tag()));
    std::fs::write(&path, text.as_bytes()).map_err(|e| format!("写入导出文件失败：{}", e))?;
    Ok(json!({
        "ok": true,
        "path": path.to_string_lossy().to_string(),
        "name": path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(),
        "records": rows.len(),
        "tokens": sum.total(),
        "bytes": text.len(),
    }))
}

fn data_import(shared: &Arc<Shared>, body: &str) -> Result<Value, String> {
    let parsed: Value = serde_json::from_str(body).map_err(|_| "请求格式错误".to_string())?;
    let content = match parsed.get("path").and_then(|x| x.as_str()) {
        Some(p) if !p.is_empty() => std::fs::read_to_string(p)
            .map_err(|e| format!("读取导入文件失败：{}", e))?,
        _ => parsed
            .get("content")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
    };
    if content.trim().is_empty() {
        return Err("导入内容为空".to_string());
    }
    if content.len() > MAX_BODY {
        return Err("文件过大（上限 64MB），请按时间段分段导出后再导入".to_string());
    }
    let (rows, bad) = parse_import(&content);
    if rows.is_empty() {
        return Err("没有找到可导入的记录（需为 JSONL，每行含 fingerprint）".to_string());
    }
    let total_rows = rows.len();
    let mut live = shared.live.lock().unwrap();
    let existing = live.all_fingerprints();
    let mut seen = std::collections::HashSet::new();
    let fresh: Vec<Record> = rows
        .into_iter()
        .filter(|r| {
            !existing.contains(&r.fingerprint) && seen.insert(r.fingerprint.clone())
        })
        .collect();
    let added = fresh.len();
    let duplicates = total_rows - added;
    if !fresh.is_empty() {
        append_records(&live.db_path, &fresh);
    }
    live.reload();
    Ok(json!({
        "ok": true,
        "source": parsed.get("path").and_then(|x| x.as_str()).unwrap_or("上传文件"),
        "total": total_rows,
        "added": added,
        "duplicates": duplicates,
        "invalid": bad,
        "skipped": duplicates + bad,
        "records": live.record_count(),
    }))
}

fn handle(shared: &Arc<Shared>, proxy: &Proxy, req: &Request, stream: &mut TcpStream) {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            let q = query_map(&req.query);
            // 只有内嵌 WebView（带 oswin=1）才注入桥接；网页版保持纯卡片模式
            let html = if q.contains_key("oswin") {
                config::app_html().replacen("</head>", &format!("{}</head>", SHIM), 1)
            } else {
                config::app_html().to_string()
            };
            respond(stream, 200, "text/html; charset=utf-8", html.as_bytes());
        }
        ("GET", "/health") => {
            respond_json(stream, 200, &json!({"ok": true, "version": crate::VERSION}));
        }
        ("GET", "/api/snapshot") => {
            let q = query_map(&req.query);
            let snap = snapshot_of(shared, &q);
            respond_json(stream, 200, &snap);
        }
        ("GET", "/api/workspaces") | ("POST", "/api/workspaces") => {
            if req.method == "POST" {
                let mut live = shared.live.lock().unwrap();
                live.scan();
            }
            let folders = ui_settings::load().workspaces;
            let live = shared.live.lock().unwrap();
            respond_json(stream, 200, &live.workspace_view(&folders));
        }
        ("POST", "/api/refresh") => {
            {
                let mut live = shared.live.lock().unwrap();
                live.scan();
            }
            let q = query_map(&req.query);
            let snap = snapshot_of(shared, &q);
            respond_json(stream, 200, &snap);
        }
        ("POST", "/api/reload") => {
            {
                let mut live = shared.live.lock().unwrap();
                live.reload();
            }
            let q = query_map(&req.query);
            let snap = snapshot_of(shared, &q);
            respond_json(stream, 200, &snap);
        }
        ("POST", "/api/merge") => {
            let parsed: Value = serde_json::from_str(&req.body).unwrap_or(Value::Null);
            let source = parsed
                .get("source")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let result = merge_db(shared, &source);
            match result {
                Ok(mut v) => {
                    let q = query_map(&req.query);
                    v["snapshot"] = snapshot_of(shared, &q);
                    respond_json(stream, 200, &v);
                }
                Err(e) => respond_json(stream, 400, &json!({"error": e})),
            }
        }
        ("GET", "/api/data/info") => {
            respond_json(stream, 200, &data_info(shared));
        }
        ("GET", "/api/data/preview") | ("GET", "/api/data/export") => {
            let q = query_map(&req.query);
            let f = DataFilter::from_query(&q);
            if req.path.ends_with("preview") {
                respond_json(stream, 200, &data_preview(shared, &f));
            } else {
                match data_export(shared, &f) {
                    Ok(v) => respond_json(stream, 200, &v),
                    Err(e) => respond_json(stream, 400, &json!({"ok": false, "error": e})),
                }
            }
        }
        ("POST", "/api/data/import") => {
            match data_import(shared, &req.body) {
                Ok(v) => respond_json(stream, 200, &v),
                Err(e) => respond_json(stream, 400, &json!({"ok": false, "error": e})),
            }
        }
        ("POST", "/api/data/clear/prepare") => {
            let now = timeutil::now();
            let token = format!("{:x}{:x}", now as u64, (now.fract() * 1e9) as u64);
            if let Ok(mut g) = CLEAR_TOKEN.lock() {
                *g = Some((token.clone(), now));
            }
            let info = data_info(shared);
            respond_json(
                stream,
                200,
                &json!({
                    "ok": true,
                    "token": token,
                    "records": info["records"],
                    "archive_dir": info["archive_dir"],
                    "expires_in": CLEAR_TOKEN_TTL as i64,
                    "warning": "清空后本地库只保留新产生的请求；旧日志不会因下次扫描重新入库。清空前会自动备份到存档目录。",
                }),
            );
        }
        ("POST", "/api/data/clear") => {
            let parsed: Value = serde_json::from_str(&req.body).unwrap_or(Value::Null);
            let phrase = parsed.get("phrase").and_then(|x| x.as_str()).unwrap_or("");
            let token = parsed.get("token").and_then(|x| x.as_str()).unwrap_or("");
            if phrase.trim() != "清空" {
                respond_json(stream, 400, &json!({"ok": false, "error": "确认文字不正确，请输入「清空」"}));
                return;
            }
            let now = timeutil::now();
            let valid = match CLEAR_TOKEN.lock() {
                Ok(mut g) => match g.as_ref() {
                    Some((t, at)) if t == token && now - *at <= CLEAR_TOKEN_TTL => {
                        *g = None;
                        true
                    }
                    _ => false,
                },
                Err(p) => match p.into_inner().as_ref() {
                    Some((t, at)) if t == token && now - *at <= CLEAR_TOKEN_TTL => true,
                    _ => false,
                },
            };
            if !valid {
                respond_json(stream, 400, &json!({"ok": false, "error": "确认已失效，请重新点击「清空全部记录」"}));
                return;
            }
            let dir = archive_dir();
            let _ = std::fs::create_dir_all(&dir);
            let backup = {
                let live = shared.live.lock().unwrap();
                if live.db_path.is_file() && live.record_count() > 0 {
                    let p = unique_path(&dir, &format!("tokentally-backup-{}", file_stamp()));
                    match std::fs::copy(&live.db_path, &p) {
                        Ok(_) => Some(p.to_string_lossy().to_string()),
                        Err(_) => None,
                    }
                } else {
                    None
                }
            };
            let cleared = {
                let mut live = shared.live.lock().unwrap();
                live.clear_all(now)
            };
            respond_json(
                stream,
                200,
                &json!({"ok": true, "cleared": cleared, "backup": backup, "cutoff": now}),
            );
        }
        ("GET", "/api/ui/load_settings") => {
            let mut v = ui_settings::to_json(&ui_settings::load());
            v["database_path"] = json!(shared
                .live
                .lock()
                .unwrap()
                .db_path
                .to_string_lossy()
                .to_string());
            v["ok"] = json!(true);
            respond_json(stream, 200, &v);
        }
        ("POST", "/api/ui/save_settings") => {
            let patch: Value = serde_json::from_str(&req.body).unwrap_or(Value::Null);
            let saved = ui_settings::save(&patch);
            respond_json(
                stream,
                200,
                &json!({"ok": saved.is_some(), "path": saved.map(|p| p.to_string_lossy().to_string())}),
            );
        }
        ("POST", "/api/ui/database_path") => {
            let patch: Value = serde_json::from_str(&req.body).unwrap_or(Value::Null);
            let raw = patch.get("path").and_then(|x| x.as_str()).unwrap_or("").trim();
            let conf = config::load_config();
            let target = if raw.is_empty() {
                config::db_path(&conf, None)
            } else {
                let path = config::expand_home(raw);
                if path.is_absolute() { path } else { config::exe_dir().join(path) }
            };
            let mut live = shared.live.lock().unwrap();
            let previous = live.db_path.clone();
            if let Err(e) = live.switch_database(target) {
                respond_json(stream, 400, &json!({"ok": false, "error": e}));
                return;
            }
            let current = live.db_path.to_string_lossy().to_string();
            if ui_settings::save(&json!({"database_path": if raw.is_empty() { "" } else { &current }})).is_none() {
                let _ = live.switch_database(previous);
                respond_json(stream, 500, &json!({"ok": false, "error": "设置无法保存；数据库位置已恢复"}));
                return;
            }
            respond_json(stream, 200, &json!({"ok": true, "database_path": current}));
        }
        ("POST", "/api/ui/open_workspaces") | ("GET", "/api/ui/open_workspaces") => {
            let sent = proxy.send_event(UserEvent::OpenWorkspace).is_ok();
            respond_json(stream, 200, &json!({"ok": sent}));
        }
        ("POST", "/api/ui/enter_compact") | ("GET", "/api/ui/enter_compact") => {
            let q = query_map(&req.query);
            let w = q.get("w").and_then(|v| v.parse().ok()).unwrap_or(320);
            let h = q.get("h").and_then(|v| v.parse().ok()).unwrap_or(470);
            let alpha = ui_settings::load().alpha;
            let ok = win32::enter_compact(shared, w, h, alpha);
            respond_json(
                stream,
                200,
                &json!({"ok": ok, "width": w, "height": h, "alpha": alpha}),
            );
        }
        ("POST", "/api/ui/exit_compact") | ("GET", "/api/ui/exit_compact") => {
            let (w, h) = win32::exit_compact(shared);
            respond_json(stream, 200, &json!({"ok": true, "width": w, "height": h}));
        }
        ("POST", "/api/ui/apply_alpha") | ("GET", "/api/ui/apply_alpha") => {
            let q = query_map(&req.query);
            let v = q.get("v").and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.95);
            let hwnd = *shared.hwnd.lock().unwrap();
            let ok = win32::set_alpha(hwnd, v);
            respond_json(stream, 200, &json!({"ok": ok, "alpha": v}));
        }
        // 拖动与缩放经 Tao 主事件循环执行，不在 HTTP 工作线程上操作主窗口。
        ("POST", "/api/ui/drag") | ("GET", "/api/ui/drag") => {
            let sent = proxy.send_event(UserEvent::DragWindow).is_ok();
            respond_json(stream, if sent { 200 } else { 503 }, &json!({"ok": sent}));
        }
        ("POST", "/api/ui/minimize") | ("GET", "/api/ui/minimize") => {
            let sent = proxy.send_event(UserEvent::MinimizeWindow).is_ok();
            respond_json(stream, if sent { 200 } else { 503 }, &json!({"ok": sent}));
        }
        ("POST", "/api/ui/toggle_maximize") | ("GET", "/api/ui/toggle_maximize") => {
            let sent = proxy.send_event(UserEvent::ToggleMaximizeWindow).is_ok();
            respond_json(stream, if sent { 200 } else { 503 }, &json!({"ok": sent}));
        }
        ("GET", "/api/ui/window_state") => {
            let hwnd = *shared.hwnd.lock().unwrap();
            respond_json(
                stream,
                200,
                &json!({
                    "maximized": win32::is_maximized(hwnd),
                    "minimized": win32::is_minimized(hwnd),
                    "compact": *shared.compact.lock().unwrap(),
                }),
            );
        }
        ("POST", "/api/ui/resize") | ("GET", "/api/ui/resize") => {
            let q = query_map(&req.query);
            let dir = q.get("d").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            let direction = match dir {
                10 => Some(ResizeDirection::West),
                11 => Some(ResizeDirection::East),
                12 => Some(ResizeDirection::North),
                13 => Some(ResizeDirection::NorthWest),
                14 => Some(ResizeDirection::NorthEast),
                15 => Some(ResizeDirection::South),
                16 => Some(ResizeDirection::SouthWest),
                17 => Some(ResizeDirection::SouthEast),
                _ => None,
            };
            let sent = direction.map(|d| proxy.send_event(UserEvent::ResizeWindow(d)).is_ok()).unwrap_or(false);
            respond_json(stream, if sent { 200 } else { 400 }, &json!({"ok": sent, "dir": dir}));
        }
        ("POST", "/api/ui/close") | ("GET", "/api/ui/close") => {
            let hwnd = *shared.hwnd.lock().unwrap();
            win32::close(hwnd);
            respond_json(stream, 200, &json!({"ok": true}));
        }
        _ => respond(stream, 404, "text/plain; charset=utf-8", b"not found"),
    }
}

fn merge_db(shared: &Arc<Shared>, source: &str) -> Result<Value, String> {
    let path = std::path::Path::new(source);
    if !path.is_file() {
        return Err(format!("源库不存在：{}", source));
    }
    let mut head = [0u8; 16];
    if let Ok(mut fh) = std::fs::File::open(path) {
        use std::io::Read as _;
        let _ = fh.read(&mut head);
    }
    if &head == b"SQLite format 3\0" {
        return Err("源库是旧版 SQLite 格式，请导出后重新导入".to_string());
    }
    let rows = load_db(path);
    if rows.is_empty() {
        return Err("源库没有可合并的记录".to_string());
    }
    let mut live = shared.live.lock().unwrap();
    let existing = live.all_fingerprints();
    let fresh: Vec<_> = rows
        .iter()
        .filter(|r| !existing.contains(&r.fingerprint))
        .cloned()
        .collect();
    let total = rows.len();
    let added = fresh.len();
    if !fresh.is_empty() {
        let db = live.db_path.clone();
        append_records(&db, &fresh);
    }
    live.reload();
    let target = live.db_path.to_string_lossy().to_string();
    Ok(json!({
        "source": source,
        "target": target,
        "source_records": total,
        "added": added,
        "skipped": total - added,
    }))
}

/// 启动 HTTP 服务，返回实际监听端口。
pub fn start(shared: Arc<Shared>, port: u16, proxy: Proxy) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 8765)))
        .expect("无法绑定本地端口");
    let actual = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let shared = shared.clone();
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                if let Some(req) = read_request(&mut stream) {
                    handle(&shared, &proxy, &req, &mut stream);
                }
            });
        }
    });
    actual
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(date: &str, platform: &str, project: &str, model: &str) -> Record {
        Record {
            date: date.to_string(),
            platform: platform.to_string(),
            project: project.to_string(),
            model: model.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn data_filter_combines_range_platform_and_model() {
        let rows = [
            rec("2026-11-20", "Codex", "A", "gpt-5"),
            rec("2026-11-24", "WorkBuddy", "B", "hy4-flash"),
        ];
        let mut q = std::collections::HashMap::new();
        q.insert("range".into(), "custom".into());
        q.insert("start".into(), "2026-11-21".into());
        q.insert("end".into(), "2026-11-25".into());
        q.insert("platform".into(), "WorkBuddy".into());
        let f = DataFilter::from_query(&q);
        let got: Vec<&Record> = rows.iter().filter(|r| f.matches(r)).collect();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].project, "B");

        let mut q2 = std::collections::HashMap::new();
        q2.insert("range".into(), "all".into());
        q2.insert("model".into(), "HY4".into());
        let f2 = DataFilter::from_query(&q2);
        let got2: Vec<&Record> = rows.iter().filter(|r| f2.matches(r)).collect();
        assert_eq!(got2.len(), 1);
        assert_eq!(got2[0].date, "2026-11-24");
    }
}
