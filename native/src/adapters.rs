//! 平台适配器：Codex 与 WorkBuddy 的日志行解析。
//!
//! 全量与增量共用同一套行解析逻辑，fingerprint 算法与 Python 版完全一致，
//! 因此新旧本地库可以互相读取、去重不重复。

use crate::discover::{abspath, project_from_cwd, project_from_file};
use crate::record::Record;
use crate::timeutil;
use serde_json::Value;
use sha1_smol::Sha1;
use std::collections::{HashMap, HashSet};

pub const CODEX: &str = "Codex";
pub const WB: &str = "WorkBuddy";

#[derive(Default)]
pub struct CodexState {
    turn_model: HashMap<String, String>,
    turn_project: HashMap<String, String>,
    turn_cwd: HashMap<String, String>,
    last_model: Option<String>,
    last_project: Option<String>,
    last_cwd: Option<String>,
}

impl CodexState {
    /// 回放尾部窗口后是否已拿到可用的模型上下文；没有就说明窗口内没有
    /// turn_context，不能信任这次续扫，必须重头解析这个文件。
    pub fn is_seeded(&self) -> bool {
        self.last_model.is_some()
    }
}

pub struct WbState {
    pub seen: HashSet<(String, String, i64)>,
    pub project: String,
}

impl WbState {
    pub fn new(path: &str) -> WbState {
        WbState {
            seen: HashSet::new(),
            project: project_from_file(path),
        }
    }
}

fn sha1_hex(parts: &[&str]) -> String {
    let mut h = Sha1::new();
    h.update(parts.join("|").as_bytes());
    h.digest().to_string()
}

fn as_i64(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn as_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Codex：~/.codex/sessions/**/rollout-*.jsonl
/// turn_context 记录模型与 cwd，token_usage_record 携带用量，按 turn_id 关联。
pub fn parse_codex(
    path: &str,
    lines: &[&str],
    st: &mut CodexState,
    start_line: i64,
) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut line_no = start_line - 1;
    for line in lines {
        line_no += 1;
        if !line.contains("turn_context") && !line.contains("token_usage_record") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let payload = v.get("payload").cloned().unwrap_or(Value::Null);
        if kind == "turn_context" {
            let tid = payload
                .get("turn_id")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(m) = payload.get("model").and_then(|x| x.as_str()) {
                st.last_model = Some(m.to_string());
                if !tid.is_empty() {
                    st.turn_model.insert(tid.clone(), m.to_string());
                }
            }
            if let Some(cwd) = payload.get("cwd").and_then(|x| x.as_str()) {
                let p = project_from_cwd(cwd);
                st.last_project = Some(p.clone());
                st.last_cwd = Some(cwd.to_string());
                if !tid.is_empty() {
                    st.turn_project.insert(tid.clone(), p);
                    st.turn_cwd.insert(tid, cwd.to_string());
                }
            }
        } else if kind == "token_usage_record" {
            let usage = payload.get("usage").cloned().unwrap_or(Value::Null);
            let tid = payload.get("turn_id").and_then(|x| x.as_str()).unwrap_or("");
            let model = st
                .turn_model
                .get(tid)
                .cloned()
                .or_else(|| st.last_model.clone())
                .unwrap_or_else(|| "unknown".to_string());
            let project = st
                .turn_project
                .get(tid)
                .cloned()
                .or_else(|| st.last_project.clone())
                .unwrap_or_else(|| "未归类".to_string());
            let cwd = st
                .turn_cwd
                .get(tid)
                .cloned()
                .or_else(|| st.last_cwd.clone())
                .unwrap_or_default();
            let ts_str = v.get("timestamp").and_then(|x| x.as_str()).unwrap_or("");
            let epoch = timeutil::parse_iso(ts_str).unwrap_or(0.0);
            if epoch <= 0.0 {
                continue;
            }
            let date = timeutil::date_of(epoch);
            let inp = as_i64(usage.get("input_tokens"));
            let cached = as_i64(usage.get("cached_input_tokens"));
            let out_tok = as_i64(usage.get("output_tokens"));
            if inp == 0 && cached == 0 && out_tok == 0 {
                continue;
            }
            let uncached = (inp - cached).max(0);
            let ln = line_no.to_string();
            let u = uncached.to_string();
            let c = cached.to_string();
            let o = out_tok.to_string();
            let fp = sha1_hex(&[
                CODEX, &abs, &ln, &date, &model, &project, &u, &c, &o,
            ]);
            out.push(Record {
                date,
                platform: CODEX.to_string(),
                model,
                project,
                cwd,
                requests: 1,
                uncached_in: uncached,
                cached_in: cached,
                out: out_tok,
                source_file: abs.clone(),
                line_no,
                fingerprint: fp,
                timestamp: epoch,
                credit: 0.0,
                logged_usd: 0.0,
            });
        }
    }
    out
}

/// WorkBuddy：~/.workbuddy/projects/<项目目录>/*.jsonl
/// providerData.usage/model 携带用量，rawUsage 里有实扣积分与网关成本。
pub fn parse_workbuddy(
    path: &str,
    lines: &[&str],
    st: &mut WbState,
    start_line: i64,
) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut line_no = start_line - 1;
    for line in lines {
        line_no += 1;
        if !line.contains("\"usage\"") || !line.contains("\"model\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let pd = v.get("providerData").cloned().unwrap_or(Value::Null);
        let Some(usage) = pd.get("usage") else { continue };
        if !usage.is_object() {
            continue;
        }
        let Some(model) = pd.get("model").and_then(|x| x.as_str()) else {
            continue;
        };
        if model.is_empty() {
            continue;
        }
        let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let total_tokens = as_i64(usage.get("totalTokens"));
        let key = (id, model.to_string(), total_tokens);
        if !st.seen.insert(key) {
            continue;
        }
        let ts_raw = as_f64(v.get("timestamp"));
        if ts_raw <= 0.0 {
            continue;
        }
        let ts_sec = ts_raw / 1000.0;
        let date = timeutil::date_of(ts_sec);
        let raw = pd.get("rawUsage").cloned().unwrap_or(Value::Null);
        let credit = as_f64(raw.get("credit"));
        let logged_usd = raw
            .get("opencode")
            .filter(|x| x.is_object())
            .map(|x| as_f64(x.get("list_cost")))
            .unwrap_or(0.0);
        let inp = {
            let a = as_i64(usage.get("inputTokens"));
            if a == 0 {
                as_i64(usage.get("input_tokens"))
            } else {
                a
            }
        };
        let out_tok = {
            let a = as_i64(usage.get("outputTokens"));
            if a == 0 {
                as_i64(usage.get("output_tokens"))
            } else {
                a
            }
        };
        let mut cached = 0;
        if let Some(det) = usage.get("inputTokensDetails").and_then(|x| x.as_array()) {
            if let Some(first) = det.first().and_then(|x| x.as_object()) {
                cached = as_i64(first.get("cached_tokens"));
            }
        }
        let uncached = (inp - cached).max(0);
        let ln = line_no.to_string();
        let u = uncached.to_string();
        let c = cached.to_string();
        let o = out_tok.to_string();
        let fp = sha1_hex(&[WB, &abs, &ln, &date, model, &u, &c, &o]);
        out.push(Record {
            date,
            platform: WB.to_string(),
            model: model.to_string(),
            project: st.project.clone(),
            // WorkBuddy 日志里没有 cwd，项目目录名就是可用的工作地址标识
            cwd: st.project.clone(),
            requests: 1,
            uncached_in: uncached,
            cached_in: cached,
            out: out_tok,
            source_file: abs.clone(),
            line_no,
            fingerprint: fp,
            timestamp: ts_sec,
            credit,
            logged_usd,
        });
    }
    out
}
