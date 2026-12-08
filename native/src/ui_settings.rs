//! 界面偏好：与 Python 版同一份 settings.json，字段兼容。

use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Settings {
    pub alpha: f64,
    pub density: String,
    pub compact: bool,
    pub pos: Option<(i32, i32)>,
    /// 用户指定为「工作地址」的文件夹；记录按这些文件夹优先分类。
    pub workspaces: Vec<String>,
    /// 导出文件与清空前备份的默认目录；为空时落在 exe 同目录的 archives\。
    pub archive_dir: String,
    /// 本地 JSONL 数据库完整路径；为空时使用 exe 同目录的配置文件名。
    pub database_path: String,
    /// 首次桌面启动提示数据库位置后置为 true。
    pub database_notice_shown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            alpha: 0.95,
            density: "compact".into(),
            compact: false,
            pos: None,
            workspaces: Vec::new(),
            archive_dir: String::new(),
            database_path: String::new(),
            database_notice_shown: false,
        }
    }
}

fn candidates() -> Vec<PathBuf> {
    let mut out = vec![crate::config::exe_dir().join("settings.json")];
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
        std::env::temp_dir().to_string_lossy().to_string()
    });
    out.push(PathBuf::from(base).join("TokenTally").join("settings.json"));
    out
}

pub fn sanitize(v: &Value) -> Settings {
    let mut s = Settings::default();
    if let Some(a) = v.get("alpha") {
        let a = a
            .as_f64()
            .or_else(|| a.as_str().and_then(|t| t.parse().ok()))
            .unwrap_or(s.alpha);
        s.alpha = (a.clamp(0.55, 1.0) * 100.0).round() / 100.0;
    }
    if let Some(d) = v.get("density").and_then(|x| x.as_str()) {
        if d == "compact" || d == "cozy" {
            s.density = d.to_string();
        }
    }
    s.compact = v.get("compact").and_then(|x| x.as_bool()).unwrap_or(false);
    if let Some(arr) = v.get("workspaces").and_then(|x| x.as_array()) {
        for item in arr {
            let Some(text) = item.as_str() else { continue };
            let path = text.trim().replace('/', "\\");
            if path.is_empty() || s.workspaces.iter().any(|x| x.eq_ignore_ascii_case(&path)) {
                continue;
            }
            s.workspaces.push(path);
            if s.workspaces.len() >= 50 {
                break;
            }
        }
    }
    if let Some(a) = v.get("archive_dir").and_then(|x| x.as_str()) {
        let a = a.trim().replace('/', "\\");
        s.archive_dir = a.trim_end_matches('\\').chars().take(260).collect();
    }
    if let Some(path) = v.get("database_path").and_then(|x| x.as_str()) {
        s.database_path = path.trim().chars().take(1024).collect();
    }
    s.database_notice_shown = v
        .get("database_notice_shown")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    if let Some(p) = v.get("pos").filter(|x| x.is_object()) {
        if let (Some(x), Some(y)) = (
            p.get("x").and_then(|v| v.as_i64()),
            p.get("y").and_then(|v| v.as_i64()),
        ) {
            s.pos = Some((x as i32, y as i32));
        }
    }
    s
}

pub fn load() -> Settings {
    for path in candidates() {
        if path.is_file() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    return sanitize(&v);
                }
            }
            break;
        }
    }
    Settings::default()
}

/// 返回实际落盘路径；不可写时按候选顺序回退。
pub fn save(patch: &Value) -> Option<PathBuf> {
    let mut current = load();
    if let Some(a) = patch.get("alpha").and_then(|x| x.as_f64()) {
        current.alpha = a;
    }
    if let Some(d) = patch.get("density").and_then(|x| x.as_str()) {
        current.density = d.to_string();
    }
    if let Some(c) = patch.get("compact").and_then(|x| x.as_bool()) {
        current.compact = c;
    }
    if let Some(arr) = patch.get("workspaces").and_then(|x| x.as_array()) {
        let merged = json!({"workspaces": arr});
        current.workspaces = sanitize(&merged).workspaces;
    }
    if patch.get("archive_dir").is_some() {
        let merged = json!({"archive_dir": patch.get("archive_dir").cloned().unwrap_or(Value::Null)});
        current.archive_dir = sanitize(&merged).archive_dir;
    }
    if let Some(path) = patch.get("database_path").and_then(|x| x.as_str()) {
        current.database_path = path.trim().chars().take(1024).collect();
    }
    if let Some(shown) = patch.get("database_notice_shown").and_then(|x| x.as_bool()) {
        current.database_notice_shown = shown;
    }
    let body = json!({
        "alpha": current.alpha,
        "density": current.density,
        "compact": current.compact,
        "pos": current.pos.map(|(x, y)| json!({"x": x, "y": y})),
        "workspaces": current.workspaces,
        "archive_dir": current.archive_dir,
        "database_path": current.database_path,
        "database_notice_shown": current.database_notice_shown,
    });
    let text = serde_json::to_string_pretty(&body).unwrap_or_default();
    for path in candidates() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&path, text.as_bytes()).is_ok() {
            return Some(path);
        }
    }
    None
}

pub fn to_json(s: &Settings) -> Value {
    json!({
        "alpha": s.alpha,
        "density": s.density,
        "compact": s.compact,
        "pos": s.pos.map(|(x, y)| json!({"x": x, "y": y})),
        "workspaces": s.workspaces,
        "archive_dir": s.archive_dir,
        "database_path": s.database_path,
        "database_notice_shown": s.database_notice_shown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_settings_round_trip_through_sanitizer() {
        let settings = sanitize(&json!({
            "database_path": "D:/Usage/tokentally.jsonl",
            "database_notice_shown": true,
        }));
        assert_eq!(settings.database_path, "D:/Usage/tokentally.jsonl");
        assert!(settings.database_notice_shown);
        assert_eq!(sanitize(&json!({})).database_path, "");
    }
}
