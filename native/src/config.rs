//! 配置与内嵌资源：默认配置/价目/界面全部编进二进制，exe 同目录可放同名文件覆盖。

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 内嵌资源在构建期压成 zstd 单帧（见 `build.rs`），首次访问时解压并缓存。
///
/// 明文 `include_str!` 会让 87KB 资源全部堆在 `.rdata`；压成二十几 KB 后
/// exe 体积明确下降，解码成本只在启动时一次。
fn embedded(bytes: &'static [u8], cache: &'static OnceLock<String>, what: &str) -> &'static str {
    cache
        .get_or_init(|| {
            use std::io::Read;
            let mut dec = ruzstd::decoding::StreamingDecoder::new(bytes)
                .unwrap_or_else(|e| panic!("{what} 帧头损坏：{e}"));
            let mut text = String::new();
            dec.read_to_string(&mut text)
                .unwrap_or_else(|e| panic!("{what} 解压失败：{e}"));
            text
        })
        .as_str()
}

static CONFIG_CACHE: OnceLock<String> = OnceLock::new();
static PRICING_CACHE: OnceLock<String> = OnceLock::new();
static HTML_CACHE: OnceLock<String> = OnceLock::new();

fn default_config() -> &'static str {
    embedded(
        include_bytes!(concat!(env!("OUT_DIR"), "/app.config.zst")),
        &CONFIG_CACHE,
        "config.json",
    )
}

fn default_pricing() -> &'static str {
    embedded(
        include_bytes!(concat!(env!("OUT_DIR"), "/app.pricing.zst")),
        &PRICING_CACHE,
        "pricing.json",
    )
}

/// 界面 HTML：压缩内嵌，首次取用时解压。
pub fn app_html() -> &'static str {
    embedded(
        include_bytes!(concat!(env!("OUT_DIR"), "/app.html.zst")),
        &HTML_CACHE,
        "index.html",
    )
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|v| v.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 只读资源：优先 exe 同目录的外部文件，其次内嵌。
pub fn resource(name: &str) -> String {
    let external = exe_dir().join(name);
    if external.is_file() {
        if let Ok(text) = std::fs::read_to_string(&external) {
            return text;
        }
    }
    match name {
        "config.json" => default_config().to_string(),
        "pricing.json" => default_pricing().to_string(),
        _ => String::new(),
    }
}

pub fn expand_home(p: &str) -> PathBuf {
    let trimmed = p.trim();
    // `${APPDATA}` 这类环境变量占位：VS Code / Cursor 的 globalStorage 不在 `~` 下，
    // 只能靠环境变量定位；展开后再走 `~` 与相对路径处理。
    let expanded = if let Some(rest) = trimmed.strip_prefix("${") {
        match rest.find('}') {
            Some(idx) => match std::env::var(&rest[..idx]) {
                Ok(val) => format!("{}{}", val, &rest[idx + 1..]),
                Err(_) => trimmed.to_string(),
            },
            None => trimmed.to_string(),
        }
    } else {
        trimmed.to_string()
    };
    let trimmed = expanded.as_str();
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        if let Ok(home) = std::env::var("USERPROFILE") {
            return PathBuf::from(home).join(rest.replace('/', "\\"));
        }
    }
    if trimmed == "~" {
        if let Ok(home) = std::env::var("USERPROFILE") {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(trimmed)
}

#[derive(Clone, Debug)]
pub struct PlatformSpec {
    pub root: String,
    pub pattern: String,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub max_file_mb: u64,
    pub top_n: usize,
    pub refresh_seconds: f64,
    pub local_store: String,
    pub platforms: BTreeMap<String, PlatformSpec>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_file_mb: 200,
            top_n: 20,
            refresh_seconds: 2.0,
            local_store: "tokentally.jsonl".into(),
            platforms: BTreeMap::new(),
        }
    }
}

pub fn load_config() -> Config {
    let mut conf = Config::default();
    let raw = resource("config.json");
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return conf;
    };
    if let Some(n) = v.get("max_file_mb").and_then(|x| x.as_u64()) {
        conf.max_file_mb = n;
    }
    if let Some(n) = v.get("top_n").and_then(|x| x.as_u64()) {
        conf.top_n = n as usize;
    }
    if let Some(n) = v.get("refresh_seconds").and_then(|x| x.as_f64()) {
        conf.refresh_seconds = n.max(0.5);
    }
    conf.local_store = v
        .get("local_store")
        .or_else(|| v.get("database"))
        .and_then(|x| x.as_str())
        .unwrap_or("tokentally.jsonl")
        .to_string();
    if let Some(map) = v.get("platforms").and_then(|x| x.as_object()) {
        for (name, spec) in map {
            let root = spec.get("root").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let pattern = spec
                .get("pattern")
                .and_then(|x| x.as_str())
                .unwrap_or("*.jsonl")
                .to_string();
            let enabled = spec.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
            conf.platforms.insert(
                name.clone(),
                PlatformSpec { root, pattern, enabled },
            );
        }
    }
    conf
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Price {
    pub input: f64,
    pub cached_input: f64,
    pub output: f64,
}

/// 价目表：模型名 → 每百万 token 单价。
pub fn load_pricing() -> BTreeMap<String, Price> {
    let mut out = BTreeMap::new();
    let raw = resource("pricing.json");
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return out;
    };
    if let Some(models) = v.get("models").and_then(|x| x.as_object()) {
        for (name, p) in models {
            out.insert(
                name.clone(),
                Price {
                    input: p.get("input").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    cached_input: p.get("cached_input").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    output: p.get("output").and_then(|x| x.as_f64()).unwrap_or(0.0),
                },
            );
        }
    }
    out
}

pub fn db_path(conf: &Config, override_path: Option<&str>) -> PathBuf {
    match override_path {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => exe_dir().join(&conf.local_store),
    }
}

#[allow(dead_code)]
pub fn exists_dir(p: &Path) -> bool {
    p.is_dir()
}
