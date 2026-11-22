//! 界面偏好：与 Python 版同一份 settings.json，字段兼容。

use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Settings {
    pub alpha: f64,
    pub density: String,
    pub compact: bool,
    pub pos: Option<(i32, i32)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            alpha: 0.88,
            density: "compact".into(),
            compact: false,
            pos: None,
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
    let body = json!({
        "alpha": current.alpha,
        "density": current.density,
        "compact": current.compact,
        "pos": current.pos.map(|(x, y)| json!({"x": x, "y": y})),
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
    })
}
