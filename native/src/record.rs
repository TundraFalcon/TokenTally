//! 统一记录模型与汇总口径（与 Python 版一一对应）。

use crate::config::Price;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// 求和顺序取决于 HashMap 遍历次序，浮点尾差会让快照抖动；
/// 统一保留 6 位小数，展示口径不变但输出稳定可复现。
fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

#[derive(Clone, Debug, Default)]
pub struct Record {
    pub date: String,
    pub platform: String,
    pub model: String,
    pub project: String,
    /// 日志里的原始工作目录；仅用于按用户所选文件夹归类，不参与指纹。
    pub cwd: String,
    pub requests: i64,
    pub uncached_in: i64,
    pub cached_in: i64,
    pub out: i64,
    pub source_file: String,
    pub line_no: i64,
    pub fingerprint: String,
    pub timestamp: f64,
    pub credit: f64,
    pub logged_usd: f64,
}

impl Record {
    pub fn total(&self) -> i64 {
        self.uncached_in + self.cached_in + self.out
    }

    pub fn to_json(&self) -> Value {
        json!({
            "fingerprint": self.fingerprint,
            "date": self.date,
            "timestamp": self.timestamp,
            "platform": self.platform,
            "model": self.model,
            "project": self.project,
            "cwd": self.cwd,
            "requests": self.requests,
            "uncached_in": self.uncached_in,
            "cached_in": self.cached_in,
            "out": self.out,
            "credit": self.credit,
            "logged_usd": self.logged_usd,
            "source_file": self.source_file,
            "line_no": self.line_no,
        })
    }

    pub fn from_json(v: &Value) -> Record {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let i = |k: &str| v.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
        let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
        Record {
            date: s("date"),
            platform: s("platform"),
            model: s("model"),
            project: {
                let p = s("project");
                if p.is_empty() {
                    "未归类".to_string()
                } else {
                    p
                }
            },
            // 旧库没有 cwd 字段：回退到项目名，保证历史数据也能参与文件夹归类
            cwd: s("cwd"),
            requests: i("requests"),
            uncached_in: i("uncached_in"),
            cached_in: i("cached_in"),
            out: i("out"),
            source_file: s("source_file"),
            line_no: i("line_no"),
            fingerprint: s("fingerprint"),
            timestamp: f("timestamp"),
            credit: f("credit"),
            logged_usd: f("logged_usd"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Summary {
    pub requests: i64,
    pub uncached_in: i64,
    pub cached_in: i64,
    pub out: i64,
    pub credit: f64,
    pub logged_usd: f64,
}

impl Summary {
    pub fn total(&self) -> i64 {
        self.uncached_in + self.cached_in + self.out
    }

    pub fn hit_rate(&self) -> f64 {
        let denom = self.cached_in + self.uncached_in;
        if denom > 0 {
            self.cached_in as f64 / denom as f64
        } else {
            0.0
        }
    }

    pub fn add(&mut self, r: &Record) {
        self.requests += r.requests;
        self.uncached_in += r.uncached_in;
        self.cached_in += r.cached_in;
        self.out += r.out;
        self.credit += r.credit;
        self.logged_usd += r.logged_usd;
    }

    pub fn to_json(&self) -> Value {
        json!({
            "requests": self.requests,
            "uncached_in": self.uncached_in,
            "cached_in": self.cached_in,
            "out": self.out,
            "total": self.total(),
            "hit_rate": self.hit_rate(),
            "credit": round6(self.credit),
            "logged_usd": round6(self.logged_usd),
        })
    }
}

pub fn summarize(rows: &[&Record]) -> Summary {
    let mut s = Summary::default();
    for r in rows {
        s.add(r);
    }
    s
}

/// 费用：日志自带真实美元成本时优先，否则按价目表估算；未定价返回 None。
pub fn cost(
    key: &str,
    uncached: i64,
    cached: i64,
    out: i64,
    logged_usd: f64,
    models: &BTreeMap<String, Price>,
) -> Option<f64> {
    if logged_usd != 0.0 {
        return Some(logged_usd);
    }
    let p = models.get(key)?;
    Some(
        uncached as f64 / 1e6 * p.input
            + cached as f64 / 1e6 * p.cached_input
            + out as f64 / 1e6 * p.output,
    )
}

#[allow(dead_code)]
pub fn fmt_compact(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.2}B", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.2}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1}K", n / 1e3)
    } else {
        format!("{}", n as i64)
    }
}
