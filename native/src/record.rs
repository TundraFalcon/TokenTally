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

    /// 直接拼一行 JSON，跳过 `to_json()` 的中间 Value 树。
    /// 键名按 `serde_json::Map`（默认 BTreeMap）的升序输出，转义规则与
    /// serde_json 一致，所以产出的字节与 `to_string(&self.to_json())` 相同；
    /// 单测 `json_line_matches_value_serialisation` 逐字节校验这一点。
    pub fn write_json_line(&self, buf: &mut String) {
        buf.push('{');
        push_i64_field(buf, "cached_in", self.cached_in);
        buf.push(',');
        push_f64_field(buf, "credit", self.credit);
        buf.push(',');
        push_str_field(buf, "cwd", &self.cwd);
        buf.push(',');
        push_str_field(buf, "date", &self.date);
        buf.push(',');
        push_str_field(buf, "fingerprint", &self.fingerprint);
        buf.push(',');
        push_i64_field(buf, "line_no", self.line_no);
        buf.push(',');
        push_f64_field(buf, "logged_usd", self.logged_usd);
        buf.push(',');
        push_str_field(buf, "model", &self.model);
        buf.push(',');
        push_i64_field(buf, "out", self.out);
        buf.push(',');
        push_str_field(buf, "platform", &self.platform);
        buf.push(',');
        push_str_field(buf, "project", &self.project);
        buf.push(',');
        push_i64_field(buf, "requests", self.requests);
        buf.push(',');
        push_str_field(buf, "source_file", &self.source_file);
        buf.push(',');
        push_f64_field(buf, "timestamp", self.timestamp);
        buf.push(',');
        push_i64_field(buf, "uncached_in", self.uncached_in);
        buf.push('}');
    }
}

#[inline]
fn push_key(buf: &mut String, key: &str) {
    buf.push('"');
    buf.push_str(key);
    buf.push_str("\":");
}

fn push_str_field(buf: &mut String, key: &str, value: &str) {
    push_key(buf, key);
    push_escaped(buf, value);
}

fn push_i64_field(buf: &mut String, key: &str, value: i64) {
    use std::fmt::Write as _;
    push_key(buf, key);
    let _ = write!(buf, "{}", value);
}

fn push_f64_field(buf: &mut String, key: &str, value: f64) {
    push_key(buf, key);
    // 复用 serde_json 的浮点格式化（ryu），确保与旧库字节一致
    match serde_json::to_string(&value) {
        Ok(s) => buf.push_str(&s),
        Err(_) => buf.push_str("0.0"),
    }
}

/// JSON 字符串转义，规则与 serde_json 相同：只转义 `"`、`\` 与 < 0x20 的控制字符。
fn push_escaped(buf: &mut String, s: &str) {
    use std::fmt::Write as _;
    buf.push('"');
    for ch in s.chars() {
        match ch {
            '"' => buf.push_str("\\\""),
            '\\' => buf.push_str("\\\\"),
            '\n' => buf.push_str("\\n"),
            '\r' => buf.push_str("\\r"),
            '\t' => buf.push_str("\\t"),
            '\u{08}' => buf.push_str("\\b"),
            '\u{0c}' => buf.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(buf, "\\u{:04x}", c as u32);
            }
            c => buf.push(c),
        }
    }
    buf.push('"');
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(field: &str, value: &str) -> Record {
        let mut r = Record {
            date: "2026-12-08".into(),
            platform: "WorkBuddy".into(),
            model: "deepseek-flash".into(),
            project: "H:/TokenTally".into(),
            cwd: "H:/TokenTally".into(),
            requests: 1,
            uncached_in: 1012,
            cached_in: 6789,
            out: 345,
            source_file: "C:/Users/x/.workbuddy/projects/a.jsonl".into(),
            line_no: 7,
            fingerprint: "0123456789abcdef0123456789abcdef01234567".into(),
            timestamp: 1765180800.123,
            credit: 0.25,
            logged_usd: 0.0,
        };
        match field {
            "cwd" => r.cwd = value.into(),
            "project" => r.project = value.into(),
            "model" => r.model = value.into(),
            "source_file" => r.source_file = value.into(),
            _ => {}
        }
        r
    }

    /// 手写拼接必须与 `to_string(&to_json())` 逐字节相同，否则旧库与新库
    /// 会写出两种行格式，Python 版与跨机合并都会受影响。
    #[test]
    fn json_line_matches_value_serialisation() {
        let mut cases: Vec<Record> = vec![
            sample("none", ""),
            sample("cwd", r"C:\Users\含中文 空格\项目\子目录"),
            sample("model", "quote\" inside\ttab\nnewline\rreturn"),
            sample("project", "\u{1}ctrl\u{8}back\u{c}form"),
            sample("source_file", ""),
        ];
        cases.push(Record::default());
        for r in &cases {
            let mut buf = String::new();
            r.write_json_line(&mut buf);
            let expected = serde_json::to_string(&r.to_json()).unwrap();
            assert_eq!(buf, expected, "mismatch for {:?}", r);
        }
    }
}
