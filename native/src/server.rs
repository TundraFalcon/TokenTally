//! 本地 HTTP 服务：只监听 127.0.0.1，无外部请求、无遥测。
//!
//! 同时承载界面与窗口控制接口（/api/ui/*），供内嵌 WebView 的精简窗调用。

use crate::config::APP_HTML;
use crate::store::{append_records, load_db, Query, Shared};
use crate::ui::{Proxy, UserEvent};
use crate::ui_settings;
use crate::win32;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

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
        let mut buf = vec![0u8; content_length.min(4 << 20)];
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

fn handle(shared: &Arc<Shared>, proxy: &Proxy, req: &Request, stream: &mut TcpStream) {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            let q = query_map(&req.query);
            // 只有内嵌 WebView（带 oswin=1）才注入桥接；网页版保持纯卡片模式
            let html = if q.contains_key("oswin") {
                APP_HTML.replacen("</head>", &format!("{}</head>", SHIM), 1)
            } else {
                APP_HTML.to_string()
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
        ("GET", "/api/ui/load_settings") => {
            let mut v = ui_settings::to_json(&ui_settings::load());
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
            let v = q.get("v").and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.88);
            let hwnd = *shared.hwnd.lock().unwrap();
            let ok = win32::set_alpha(hwnd, v);
            respond_json(stream, 200, &json!({"ok": ok, "alpha": v}));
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
