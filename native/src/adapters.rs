//! 平台适配器：Codex、WorkBuddy、Claude Code、Gemini CLI、DeepSeek Harness 的日志解析。
//!
//! 全量与增量共用同一套行解析逻辑，fingerprint 算法与 Python 版完全一致，
//! 因此新旧本地库可以互相读取、去重不重复。
//!
//! 支持状态（工程规范 §2 H）：Codex / WorkBuddy / DeepSeek Harness 为「已支持（实测）」；
//! Claude Code、Gemini CLI、Qwen Code、Cline、Aider 按公开日志格式实现并有测试覆盖，
//! 但本机无真实日志、口径未校准，标「已支持（测试）」；其余平台为「预留」。

use crate::discover::{abspath, project_from_cwd, project_from_file};
use crate::record::Record;
use crate::timeutil;
use serde_json::Value;
use sha1_smol::Sha1;
use std::collections::{HashMap, HashSet};

pub const CODEX: &str = "Codex";
pub const WB: &str = "WorkBuddy";
pub const CLAUDE: &str = "Claude";
pub const GEMINI: &str = "Gemini";
pub const QWEN: &str = "Qwen Code";
pub const CLINE: &str = "Cline";
pub const AIDER: &str = "Aider";
pub const DSH: &str = "DeepSeek Harness";

/// 扫描器认识的平台；配置里出现未登记的名字时不会被扫描。
pub fn is_known_platform(name: &str) -> bool {
    [CODEX, WB, CLAUDE, GEMINI, QWEN, CLINE, AIDER, DSH].contains(&name)
}

/// 支持状态（工程规范 §2 H）：本机有真实日志并核对过总量的标「实测」，
/// 按公开格式实现且有测试覆盖但无真机日志的标「测试」，其余为「预留」。
pub fn support_tier(name: &str) -> &'static str {
    match name {
        CODEX | WB | DSH => "实测",
        CLAUDE | GEMINI | QWEN | CLINE | AIDER => "测试",
        _ => "预留",
    }
}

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

/// Claude Code 会把同一条 assistant 消息写多遍（续接会话、回放），
/// 按 (消息 id, 模型, 总 token) 去重；增量续扫时同一集合要跨批次保留。
#[derive(Default)]
pub struct ClaudeState {
    seen: HashSet<(String, String, i64)>,
}

/// Gemini CLI 的会话文件是整文档（或首行元数据 + 逐行轮次），每次变化都整份
/// 重解析，因此去重只在单次解析内做（靠 fingerprint 跨批次去重）；
/// 这里只缓存各项目 hash 对应的项目名。
#[derive(Default)]
pub struct GeminiState {
    projects: HashMap<String, String>,
    projects_loaded: bool,
}

impl GeminiState {
    /// `~/.gemini/tmp/<projectHash>/chats/session-*.json` 里的目录名是 SHA-256，
    /// 可读项目名要从 `~/.gemini/projects.json` 的映射还原；映射缺失时记「未归类」。
    fn project_for(&mut self, hash: &str, path: &str) -> String {
        if !self.projects_loaded {
            self.projects_loaded = true;
            self.projects = load_gemini_projects();
        }
        if !hash.is_empty() {
            if let Some(name) = self.projects.get(hash) {
                if !name.is_empty() {
                    return name.clone();
                }
            }
        }
        // 回退：路径形如 .gemini/tmp/<hash>/chats/x.json，取 <hash> 之前不可读，
        // 只有非 hash 目录名才当项目名用。
        let parent = std::path::Path::new(path)
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let name = project_from_cwd(&parent);
        if is_hex_hash(&name) {
            crate::discover::UNCLASSIFIED.to_string()
        } else {
            name
        }
    }
}

fn is_hex_hash(s: &str) -> bool {
    s.len() >= 32 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn load_gemini_projects() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let path = crate::config::expand_home("~/.gemini/projects.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return map;
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return map;
    };
    let Some(obj) = v.as_object() else { return map };
    for (key, val) in obj {
        // 两种历史布局：{"<根目录>": {"tmp_dir": ".../tmp/<hash>"}} 与
        // {"<hash>": {"absolutePath": "<根目录>"}}
        let tmp = val
            .get("tmp_dir")
            .or_else(|| val.get("tmpDir"))
            .and_then(|x| x.as_str());
        let abs = val.get("absolutePath").and_then(|x| x.as_str());
        let hash = match tmp {
            Some(t) => project_from_cwd(t),
            None => {
                if is_hex_hash(key) {
                    key.clone()
                } else {
                    continue;
                }
            }
        };
        if hash.is_empty() || !is_hex_hash(&hash) {
            continue;
        }
        let root = abs.unwrap_or(key.as_str());
        let name = project_from_cwd(root);
        if name.is_empty() {
            continue;
        }
        map.insert(hash, name);
    }
    map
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

/// Claude Code：`~/.claude/projects/<编码路径>/<会话>.jsonl`
///
/// 每行一个事件，只有 `type == "assistant"` 的行带用量：
/// `message.usage` 里是 input / output / cache_read / cache_creation 四个计数器。
/// 缓存写入（cache_creation）没有单独的记录字段，按输入单价并入未缓存输入，
/// 这样总 token 与命中率口径仍然自洽；1.25x / 2x 的写入倍率暂不展开。
pub fn parse_claude(
    path: &str,
    lines: &[&str],
    st: &mut ClaudeState,
    start_line: i64,
) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut line_no = start_line - 1;
    for line in lines {
        line_no += 1;
        if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if v.get("type").and_then(|x| x.as_str()) != Some("assistant") {
            continue;
        }
        let msg = v.get("message").cloned().unwrap_or(Value::Null);
        let Some(usage) = msg.get("usage").filter(|u| u.is_object()) else {
            continue;
        };
        // <synthetic> 等占位消息的 model 为空，不计入用量
        let model = msg
            .get("model")
            .or_else(|| v.get("model"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if model.is_empty() {
            continue;
        }
        let inp = as_i64(usage.get("input_tokens"));
        let cached = as_i64(usage.get("cache_read_input_tokens"));
        let cache_write = as_i64(usage.get("cache_creation_input_tokens"));
        let out_tok = as_i64(usage.get("output_tokens"));
        if inp == 0 && cached == 0 && cache_write == 0 && out_tok == 0 {
            continue;
        }
        let ts_str = v.get("timestamp").and_then(|x| x.as_str()).unwrap_or("");
        let Some(epoch) = timeutil::parse_iso(ts_str) else {
            continue;
        };
        if epoch <= 0.0 {
            continue;
        }
        let date = timeutil::date_of(epoch);
        let uncached = inp + cache_write;
        let total = uncached + cached + out_tok;
        let id = msg
            .get("id")
            .and_then(|x| x.as_str())
            .or_else(|| v.get("requestId").and_then(|x| x.as_str()))
            .or_else(|| v.get("uuid").and_then(|x| x.as_str()))
            .unwrap_or("");
        // 没有 id 的行用行号兜底，避免不同消息因同模型同总量被误判为重复
        let key = (
            if id.is_empty() {
                format!("#{}", line_no)
            } else {
                id.to_string()
            },
            model.to_string(),
            total,
        );
        if !st.seen.insert(key) {
            continue;
        }
        let cwd = v.get("cwd").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let project = project_from_cwd(&cwd);
        let ln = line_no.to_string();
        let u = uncached.to_string();
        let c = cached.to_string();
        let o = out_tok.to_string();
        let fp = sha1_hex(&[CLAUDE, &abs, &ln, &date, model, &project, &u, &c, &o]);
        out.push(Record {
            date,
            platform: CLAUDE.to_string(),
            model: model.to_string(),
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
    out
}

/// Gemini CLI：`~/.gemini/tmp/<projectHash>/chats/session-*.json`
///
/// 早期版本写单个 JSON 文档（含 messages 数组），后来改成 JSONL（首行会话元数据，
/// 其后每行一个轮次），两种形态都支持。每条 `type == "gemini"` 的轮次带
/// `tokens: {input, output, cached, thoughts, tool, total}`，同一轮次会被写两遍，
/// 按 id 去重。
///
/// 口径：`input` 已包含 `cached`，先做差再单独计缓存；`tool` 计入输入；
/// `thoughts` 按输出价计费，与 `output` 合并。
pub fn parse_gemini(path: &str, text: &str, st: &mut GeminiState) -> Vec<Record> {
    parse_gemini_as(GEMINI, path, text, st)
}

/// 同构解析入口：Qwen Code 早期的 `~/.qwen/tmp/...` 与 Gemini CLI 逐字节同构，
/// 只换平台标签。
pub fn parse_gemini_as(
    platform: &str,
    path: &str,
    text: &str,
    st: &mut GeminiState,
) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    if let Ok(v) = serde_json::from_str::<Value>(text) {
        let hash = v
            .get("projectHash")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if let Some(msgs) = v.get("messages").and_then(|x| x.as_array()) {
            for (i, m) in msgs.iter().enumerate() {
                push_gemini_turn(platform, &abs, m, i, &hash, st, &mut seen, &mut out);
            }
            return out;
        }
    }

    // JSONL：首行是 {sessionId, projectHash, startTime}，其后逐行轮次
    let mut hash = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if hash.is_empty() {
            if let Some(h) = v.get("projectHash").and_then(|x| x.as_str()) {
                hash = h.to_string();
            }
        }
        push_gemini_turn(platform, &abs, &v, i, &hash, st, &mut seen, &mut out);
    }
    out
}

fn push_gemini_turn(
    platform: &str,
    abs: &str,
    v: &Value,
    index: usize,
    hash: &str,
    st: &mut GeminiState,
    seen: &mut HashSet<String>,
    out: &mut Vec<Record>,
) {
    if v.get("type").and_then(|x| x.as_str()) != Some("gemini") {
        return;
    }
    let Some(tokens) = v.get("tokens").filter(|t| t.is_object()) else {
        return;
    };
    let model = v
        .get("model")
        .and_then(|x| x.as_str())
        .filter(|m| !m.is_empty())
        .unwrap_or("gemini");
    let raw_in = as_i64(tokens.get("input"));
    let cached = as_i64(tokens.get("cached"));
    let tool = as_i64(tokens.get("tool"));
    let out_tok = as_i64(tokens.get("output"));
    let thoughts = as_i64(tokens.get("thoughts"));
    let uncached = (raw_in - cached).max(0) + tool;
    let total_out = out_tok + thoughts;
    if uncached == 0 && cached == 0 && total_out == 0 {
        return;
    }
    let ts_str = v
        .get("timestamp")
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let Some(epoch) = timeutil::parse_iso(ts_str) else {
        return;
    };
    if epoch <= 0.0 {
        return;
    }
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let key = if id.is_empty() {
        format!("idx{}", index)
    } else {
        id
    };
    if !seen.insert(key.clone()) {
        return;
    }
    let date = timeutil::date_of(epoch);
    let project = st.project_for(hash, abs);
    let u = uncached.to_string();
    let c = cached.to_string();
    let o = total_out.to_string();
    let fp = sha1_hex(&[platform, abs, &key, &date, model, &project, &u, &c, &o]);
    out.push(Record {
        date,
        platform: platform.to_string(),
        model: model.to_string(),
        project: project.clone(),
        cwd: project,
        requests: 1,
        uncached_in: uncached,
        cached_in: cached,
        out: total_out,
        source_file: abs.to_string(),
        line_no: index as i64 + 1,
        fingerprint: fp,
        timestamp: epoch,
        credit: 0.0,
        logged_usd: 0.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(iso: &str) -> f64 {
        timeutil::parse_iso(iso).unwrap()
    }

    /// 样本按 Claude Code 公开格式（v2.1.x）构造，本机无 ~/.claude 真实日志。
    #[test]
    fn claude_usage_split_and_dedup() {
        let lines = [
            r#"{"type":"user","timestamp":"2026-12-08T02:00:00.000Z","cwd":"H://TokenTally"}"#,
            r#"{"type":"assistant","timestamp":"2026-12-08T02:00:05.000Z","cwd":"H://TokenTally","message":{"id":"msg_a","model":"claude-sonnet-5-5","usage":{"input_tokens":12,"output_tokens":345,"cache_read_input_tokens":6789,"cache_creation_input_tokens":1000}}}"#,
            r#"{"type":"assistant","timestamp":"2026-12-08T02:00:05.000Z","cwd":"H://TokenTally","message":{"id":"msg_a","model":"claude-sonnet-5-5","usage":{"input_tokens":12,"output_tokens":345,"cache_read_input_tokens":6789,"cache_creation_input_tokens":1000}}}"#,
            r#"{"type":"assistant","timestamp":"2026-12-08T02:00:09.000Z","cwd":"H://TokenTally","message":{"id":"msg_b","model":"","usage":{"input_tokens":1,"output_tokens":1}}}"#,
        ];
        let mut st = ClaudeState::default();
        let recs = parse_claude("H://x//.claude//projects//h-TokenTally//s.jsonl", &lines, &mut st, 1);
        assert_eq!(recs.len(), 1, "重复消息与空模型行都要跳过");
        let r = &recs[0];
        assert_eq!(r.platform, CLAUDE);
        assert_eq!(r.model, "claude-sonnet-5-5");
        assert_eq!(r.project, "TokenTally");
        assert_eq!(r.uncached_in, 1012, "cache_creation 并入未缓存输入");
        assert_eq!(r.cached_in, 6789);
        assert_eq!(r.out, 345);
        assert_eq!(r.date, timeutil::date_of(ts("2026-12-08T02:00:05.000Z")));
        assert_eq!(r.line_no, 2);
    }

    /// 样本按 Gemini CLI 公开格式构造：早期 JSON 文档形态。
    #[test]
    fn gemini_json_document_split() {
        let doc = r#"{
          "sessionId": "s1",
          "projectHash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
          "startTime": "2026-12-08T03:00:00.000Z",
          "messages": [
            {"id":"m1","timestamp":"2026-12-08T03:00:01.000Z","type":"user","content":"hi"},
            {"id":"m2","timestamp":"2026-12-08T03:00:05.000Z","type":"gemini","model":"gemini-3.8-flash",
             "tokens":{"input":1000,"output":200,"cached":600,"thoughts":50,"tool":20,"total":1270}},
            {"id":"m2","timestamp":"2026-12-08T03:00:05.000Z","type":"gemini","model":"gemini-3.8-flash",
             "tokens":{"input":1000,"output":200,"cached":600,"thoughts":50,"tool":20,"total":1270}}
          ]
        }"#;
        let mut st = GeminiState::default();
        let recs = parse_gemini("H://x//.gemini//tmp//0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef//chats//session-1.json", doc, &mut st);
        assert_eq!(recs.len(), 1, "同一轮次写两遍要按 id 去重");
        let r = &recs[0];
        assert_eq!(r.platform, GEMINI);
        assert_eq!(r.model, "gemini-3.8-flash");
        assert_eq!(r.uncached_in, 420, "input 含 cached，先做差再加 tool");
        assert_eq!(r.cached_in, 600);
        assert_eq!(r.out, 250, "thoughts 按输出计");
        assert_eq!(r.project, "未归类", "无 projects.json 时 hash 目录不猜项目");
    }

    /// 样本按 Gemini CLI 公开格式构造：JSONL 形态（首行元数据）。
    #[test]
    fn gemini_jsonl_turns() {
        let text = concat!(
            r#"{"sessionId":"s2","projectHash":"deadbeef","startTime":"2026-12-08T04:00:00.000Z"}"#,
            "\n",
            r#"{"id":"t1","timestamp":"2026-12-08T04:00:02.000Z","type":"gemini","model":"gemini-4-neon","tokens":{"input":300,"output":40,"cached":0,"thoughts":10,"tool":0,"total":350}}"#,
            "\n",
            r#"{"id":"t2","timestamp":"2026-12-08T04:00:03.000Z","type":"user","content":"go on"}"#,
            "\n"
        );
        let mut st = GeminiState::default();
        let recs = parse_gemini("H://x//.gemini//tmp//abc//chats//session-2.jsonl", text, &mut st);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].uncached_in, 300);
        assert_eq!(recs[0].out, 50);
    }
}    /// 样本按 Qwen Code ChatRecord 公开格式构造（本机无 ~/.qwen）。
    #[test]
    fn qwen_usage_metadata_split() {
        let lines = [
            r#"{"uuid":"c1","sessionId":"s","timestamp":"2026-12-08T06:00:00.000Z","type":"user","cwd":"H:////TokenTally","message":{"role":"user","parts":[{"text":"hi"}]}}"#,
            r#"{"uuid":"c2","timestamp":"2026-12-08T06:00:05.000Z","type":"assistant","cwd":"H:////TokenTally","model":"qwen3-coder-plus","message":{"role":"model","parts":[{"text":"ok"}]},"usageMetadata":{"promptTokenCount":1200,"cachedContentTokenCount":800,"candidatesTokenCount":300,"thoughtsTokenCount":50,"toolUsePromptTokenCount":20}}"#,
        ];
        let mut st = ClaudeState::default();
        let recs = parse_qwen("H://x//.qwen//projects//h-TokenTally//chats//s.jsonl", &lines, &mut st, 1);
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.platform, QWEN);
        assert_eq!(r.project, "TokenTally");
        assert_eq!(r.uncached_in, 420, "prompt 含 cached，先做差再加 tool");
        assert_eq!(r.cached_in, 800);
        assert_eq!(r.out, 350, "candidates + thoughts");
    }

    /// 样本按 Cline ui_messages.json 公开格式构造（本机无 VS Code globalStorage）。
    #[test]
    fn cline_api_req_started_usage() {
        let dir = std::env::temp_dir().join(format!("tt-cline-{}", std::process::id()));
        let task = dir.join("tasks").join("1717000000000");
        let _ = std::fs::create_dir_all(&task);
        std::fs::write(
            task.join("api_conversation_history.json"),
            r#"[{"role":"user","content":[{"type":"text","text":"<cwd># Current Working Directory (H:////Consul) Files</cwd>"}]},{"role":"assistant","model":"claude-sonnet-5-5","content":[]}]"#,
        )
        .unwrap();
        let payload = r#"{"tokensIn":500,"tokensOut":80,"cacheReads":200,"cacheWrites":100,"cost":0.0123}"#;
        let ui = format!(
            r#"[{{"ts":1717000000000,"type":"say","say":"api_req_started","text":{}}}]"#,
            serde_json::to_string(payload).unwrap()
        );
        let file = task.join("ui_messages.json");
        std::fs::write(&file, &ui).unwrap();
        let recs = parse_cline(&file.to_string_lossy(), &ui);
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.platform, CLINE);
        assert_eq!(r.model, "claude-sonnet-5-5");
        assert_eq!(r.project, "Consul");
        assert_eq!(r.uncached_in, 600, "tokensIn + cacheWrites");
        assert_eq!(r.cached_in, 200);
        assert_eq!(r.out, 80);
        assert!((r.logged_usd - 0.0123).abs() < 1e-9);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 样本按 Aider analytics.jsonl 公开格式构造（需 --analytics-log 开启）。
    #[test]
    fn aider_message_send_events() {
        let lines = [
            r#"{"event":"cli session","properties":{"main_model":"gpt-5.6-sol"},"time":1796440000}"#,
            r#"{"event":"message_send","properties":{"prompt_tokens":1200,"completion_tokens":340,"cost":0.02},"time":1796440100}"#,
            r#"{"event":"message_send","properties":{"prompt_tokens":300,"completion_tokens":20,"cost":0.001,"model":"hy3"},"time":1796440200}"#,
        ];
        let mut model = None;
        let recs = parse_aider("H://x//.aider//analytics.jsonl", &lines, &mut model);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].model, "gpt-5.6-sol", "取自 cli session 事件");
        assert_eq!(recs[0].uncached_in, 1200);
        assert_eq!(recs[0].out, 340);
        assert_eq!(recs[1].model, "hy3", "事件自带模型优先");
        assert_eq!(recs[0].project, "未归类");
    }

    /// DSH 样本按 2026-12-08 真机日志（dsh 0.2.2-rc.5）构造：首行 header 给 cwd，
    /// 两轮 assistant/message 给 usage，第二轮命中缓存——inputTokens 只剩未缓存部分。
    #[test]
    fn dsh_usage_split_and_cache_hit() {
        let raw = [
            r#"{"type":"session","version":4,"id":"session-5ca57d5e","createdAt":1796739676999,"cwd":"H:/TokenTally","isSeeded":false,"delegationDepth":0}"#,
            r#"{"type":"turn/start","seq":1,"time":1796739677000,"data":{"turn":1}}"#,
            r#"{"type":"assistant/message","seq":18,"time":1796739678226,"data":{"turn":1,"step":1,"message":{"role":"assistant","content":[{"type":"text","text":"收到"}],"id":"ad07ecc9","source":{"kind":"model","provider":"deepseek-official","model":"deepseek-flash"}},"usage":{"inputTokens":6472,"outputTokens":2,"cacheReadTokens":0,"cacheWriteTokens":0,"totalTokens":6474}}}"#,
            r#"{"type":"assistant/message","seq":21,"time":1796739679000,"data":{"turn":2,"step":1,"message":{"role":"assistant","content":[{"type":"text","text":"好的"}],"id":"b1","source":{"kind":"model","provider":"deepseek-official","model":"deepseek-flash"}},"usage":{"inputTokens":210,"outputTokens":2,"cacheReadTokens":6272,"cacheWriteTokens":0,"totalTokens":6484}}}"#,
        ]
        .join("\n");
        let recs = parse_dsh(
            "D:/dsh/home/sessions/proj/session-5ca57d5e/session.v4.jsonl.zstd",
            &raw,
        );
        assert_eq!(recs.len(), 2);
        // 第一轮：全价输入，无缓存命中
        assert_eq!(recs[0].uncached_in, 6472);
        assert_eq!(recs[0].cached_in, 0);
        assert_eq!(recs[0].out, 2);
        assert_eq!(recs[0].requests, 1);
        assert_eq!(recs[0].model, "deepseek-flash");
        assert_eq!(recs[0].platform, DSH);
        assert_eq!(recs[0].cwd, "H:/TokenTally");
        // 第二轮：inputTokens 已是未缓存部分，缓存命中单列
        assert_eq!(recs[1].uncached_in, 210);
        assert_eq!(recs[1].cached_in, 6272);
        assert_eq!(recs[1].out, 2);
        // 两条总量等于 provider 直报 totalTokens 之和
        let sum: i64 = recs.iter().map(|r| r.total()).sum();
        assert_eq!(sum, 6474 + 6484);
        // 指纹必须互不相同，否则整份重解析会被去重吞掉一条
        assert_ne!(recs[0].fingerprint, recs[1].fingerprint);
    }

    /// DSH 日志是多帧拼接：单帧 EOF 不能当成文件结束，必须继续解下一帧。
    #[test]
    fn dsh_zstd_multi_frame_decode() {
        use ruzstd::encoding::{compress_to_vec, CompressionLevel};
        let a: &[u8] = b"{\"type\":\"session\"}\n";
        let b: &[u8] = b"{\"type\":\"assistant/message\"}\n";
        let mut joined = Vec::new();
        joined.extend_from_slice(&compress_to_vec(a, CompressionLevel::Uncompressed));
        joined.extend_from_slice(&compress_to_vec(b, CompressionLevel::Uncompressed));
        let out = decode_zstd_frames(&joined).expect("two frames decode");
        assert_eq!(out, b"{\"type\":\"session\"}\n{\"type\":\"assistant/message\"}\n".to_vec());
        // 单帧同样可解
        let one = compress_to_vec(a, CompressionLevel::Uncompressed);
        assert_eq!(decode_zstd_frames(&one).unwrap(), a.to_vec());
        // 非 zstd 数据必须报错，不能静默返回空
        assert!(decode_zstd_frames(b"not zstd at all").is_err());
    }


// ================================================================ 追加平台

/// Qwen Code（阿里，Gemini CLI 分支）：`~/.qwen/projects/<编码cwd>/chats/*.jsonl`
/// 的 ChatRecord 行带 `usageMetadata`；早期 `~/.qwen/tmp/<hash>/chats/session-*`
/// 与 Gemini 同构，由 `parse_gemini_as` 复用。
pub fn parse_qwen(
    path: &str,
    lines: &[&str],
    st: &mut ClaudeState,
    start_line: i64,
) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut line_no = start_line - 1;
    for line in lines {
        line_no += 1;
        if !line.contains("usageMetadata") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let ty = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let usage = v.get("usageMetadata").cloned().unwrap_or(Value::Null);
        if !usage.is_object() {
            continue;
        }
        let msg = v.get("message").cloned().unwrap_or(Value::Null);
        let role = msg.get("role").and_then(|x| x.as_str()).unwrap_or("");
        if ty != "assistant" && role != "model" {
            continue;
        }
        let model = v
            .get("model")
            .or_else(|| msg.get("model"))
            .and_then(|x| x.as_str())
            .filter(|m| !m.is_empty())
            .unwrap_or("qwen");
        // Gemini 语义：promptTokenCount 含 cachedContentTokenCount，先做差
        let prompt = as_i64(usage.get("promptTokenCount"));
        let cached = as_i64(usage.get("cachedContentTokenCount"));
        let candidates = as_i64(usage.get("candidatesTokenCount"));
        let thoughts = as_i64(usage.get("thoughtsTokenCount"));
        let tool = as_i64(usage.get("toolUsePromptTokenCount"));
        let uncached = (prompt - cached).max(0) + tool;
        let out_tok = candidates + thoughts;
        if uncached == 0 && cached == 0 && out_tok == 0 {
            continue;
        }
        let ts_str = v.get("timestamp").and_then(|x| x.as_str()).unwrap_or("");
        let Some(epoch) = timeutil::parse_iso(ts_str) else {
            continue;
        };
        if epoch <= 0.0 {
            continue;
        }
        let date = timeutil::date_of(epoch);
        let id = v.get("uuid").and_then(|x| x.as_str()).unwrap_or("");
        let total = uncached + cached + out_tok;
        let key = (
            if id.is_empty() { format!("#{}", line_no) } else { id.to_string() },
            model.to_string(),
            total,
        );
        if !st.seen.insert(key) {
            continue;
        }
        let cwd = v.get("cwd").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let project = if cwd.is_empty() {
            crate::discover::UNCLASSIFIED.to_string()
        } else {
            project_from_cwd(&cwd)
        };
        let ln = line_no.to_string();
        let u = uncached.to_string();
        let c = cached.to_string();
        let o = out_tok.to_string();
        let fp = sha1_hex(&[QWEN, &abs, &ln, &date, model, &project, &u, &c, &o]);
        out.push(Record {
            date,
            platform: QWEN.to_string(),
            model: model.to_string(),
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
    out
}

/// Cline（VS Code 扩展）：`tasks/<任务id>/ui_messages.json` 是 UI 事件数组，
/// 用量在 `say == "api_req_started"` 条目的 `text` 字段里（JSON 字符串）：
/// `{tokensIn, tokensOut, cacheReads, cacheWrites, cost}`。整份文档解析。
pub fn parse_cline(path: &str, text: &str) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let Ok(arr) = serde_json::from_str::<Value>(text) else {
        return out;
    };
    let Some(entries) = arr.as_array() else { return out };
    let (model, project) = cline_context(path);
    let mut seen: HashSet<i64> = HashSet::new();
    for (i, e) in entries.iter().enumerate() {
        if e.get("say").and_then(|x| x.as_str()) != Some("api_req_started") {
            continue;
        }
        let Some(payload) = e.get("text").and_then(|x| x.as_str()) else {
            continue;
        };
        let Ok(p) = serde_json::from_str::<Value>(payload) else {
            continue;
        };
        let inp = as_i64(p.get("tokensIn"));
        let cached = as_i64(p.get("cacheReads"));
        let cache_write = as_i64(p.get("cacheWrites"));
        let out_tok = as_i64(p.get("tokensOut"));
        if inp == 0 && cached == 0 && out_tok == 0 && cache_write == 0 {
            continue;
        }
        let ts_ms = as_f64(e.get("ts"));
        if ts_ms <= 0.0 {
            continue;
        }
        let epoch = ts_ms / 1000.0;
        let date = timeutil::date_of(epoch);
        let uncached = inp + cache_write;
        let key = ts_ms as i64;
        if !seen.insert(key) {
            continue;
        }
        let cost = as_f64(p.get("cost"));
        let ln = (i as i64) + 1;
        let u = uncached.to_string();
        let c = cached.to_string();
        let o = out_tok.to_string();
        let lns = ln.to_string();
        let fp = sha1_hex(&[CLINE, &abs, &lns, &date, &model, &project, &u, &c, &o]);
        out.push(Record {
            date,
            platform: CLINE.to_string(),
            model: model.clone(),
            project: project.clone(),
            cwd: project.clone(),
            requests: 1,
            uncached_in: uncached,
            cached_in: cached,
            out: out_tok,
            source_file: abs.clone(),
            line_no: ln,
            fingerprint: fp,
            timestamp: epoch,
            credit: 0.0,
            logged_usd: cost,
        });
    }
    out
}

/// Cline 的模型名与工作目录都在同任务的 `api_conversation_history.json` 里：
/// 第一条 assistant 消息带 model，首条 user 消息里有
/// `# Current Working Directory (<路径>) Files` 标记。
fn cline_context(path: &str) -> (String, String) {
    let dir = std::path::Path::new(path).parent();
    let history = dir.map(|d| d.join("api_conversation_history.json"));
    let unclassified = crate::discover::UNCLASSIFIED.to_string();
    let Some(history) = history else {
        return ("cline".into(), unclassified);
    };
    let Ok(text) = std::fs::read_to_string(&history) else {
        return ("cline".into(), unclassified);
    };
    let Ok(arr) = serde_json::from_str::<Value>(&text) else {
        return ("cline".into(), unclassified);
    };
    let mut model: Option<String> = None;
    let mut project: Option<String> = None;
    if let Some(msgs) = arr.as_array() {
        for m in msgs {
            if model.is_none() {
                if let Some(x) = m.get("model").and_then(|x| x.as_str()) {
                    if !x.is_empty() {
                        model = Some(x.to_string());
                    }
                }
            }
            if project.is_none() {
                let content = m.get("content").cloned().unwrap_or(Value::Null);
                let first_text = match &content {
                    Value::String(s) => Some(s.clone()),
                    Value::Array(parts) => parts
                        .iter()
                        .find_map(|p| p.get("text").and_then(|x| x.as_str()).map(|s| s.to_string())),
                    _ => None,
                };
                if let Some(t) = first_text {
                    if let Some(cwd) = extract_cwd_tag(&t) {
                        project = Some(project_from_cwd(&cwd));
                    }
                }
            }
            if model.is_some() && project.is_some() {
                break;
            }
        }
    }
    (
        model.unwrap_or_else(|| "cline".to_string()),
        project.unwrap_or(unclassified),
    )
}

/// 从 Cline 的首条 user 消息里取 `<cwd># Current Working Directory (路径) Files</cwd>`。
fn extract_cwd_tag(text: &str) -> Option<String> {
    let marker = "# Current Working Directory (";
    let start = text.find(marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find(')')?;
    let path = rest[..end].trim();
    if path.is_empty() {
        None
    } else {
        Some(path.to_string())
    }
}

/// Aider：`~/.aider/analytics.jsonl`（需 `--analytics-log` 开启）里的
/// `message_send` 事件带 `prompt_tokens` / `completion_tokens` / `cost`。
/// 没有 cwd，项目统一记「未归类」；模型取自事件属性或最近一次 cli session 事件。
pub fn parse_aider(path: &str, lines: &[&str], state_model: &mut Option<String>) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut line_no = 0i64;
    for line in lines {
        line_no += 1;
        if !line.contains("message_send") && !line.contains("cli session") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let event = v.get("event").and_then(|x| x.as_str()).unwrap_or("");
        let props = v.get("properties").cloned().unwrap_or(Value::Null);
        if event == "cli session" {
            if let Some(m) = props.get("main_model").and_then(|x| x.as_str()) {
                if !m.is_empty() {
                    *state_model = Some(m.to_string());
                }
            }
            continue;
        }
        if event != "message_send" {
            continue;
        }
        let inp = as_i64(props.get("prompt_tokens"));
        let out_tok = as_i64(props.get("completion_tokens"));
        if inp == 0 && out_tok == 0 {
            continue;
        }
        let epoch = as_f64(v.get("time"));
        if epoch <= 0.0 {
            continue;
        }
        let model = props
            .get("model")
            .and_then(|x| x.as_str())
            .filter(|m| !m.is_empty())
            .map(|m| m.to_string())
            .or_else(|| state_model.clone())
            .unwrap_or_else(|| "aider".to_string());
        let date = timeutil::date_of(epoch);
        let project = crate::discover::UNCLASSIFIED.to_string();
        let ln = line_no.to_string();
        let u = inp.to_string();
        let o = out_tok.to_string();
        let fp = sha1_hex(&[AIDER, &abs, &ln, &date, &model, &project, &u, "0", &o]);
        out.push(Record {
            date,
            platform: AIDER.to_string(),
            model,
            project: project.clone(),
            cwd: project,
            requests: 1,
            uncached_in: inp,
            cached_in: 0,
            out: out_tok,
            source_file: abs.clone(),
            line_no,
            fingerprint: fp,
            timestamp: epoch,
            credit: 0.0,
            logged_usd: as_f64(props.get("cost")),
        });
    }
    out
}

/// DeepSeek Harness 的会话日志是若干**独立 zstd 帧**首尾相接的压缩体，解压后
/// 才是 jsonl。`StreamingDecoder` 解完一帧就报 EOF，所以按帧循环：每轮解一帧，
/// 用 `into_inner()` 拿回未消费的尾部，继续解下一帧。尾部撕裂（DSH 自己会修复）
/// 时直接停下，已解出的部分照常返回。
pub fn decode_zstd_frames(data: &[u8]) -> Result<Vec<u8>, String> {
    use ruzstd::decoding::StreamingDecoder;
    use std::io::Read;

    let mut rest: &[u8] = data;
    let mut out = Vec::new();
    let mut frames = 0usize;
    while !rest.is_empty() {
        let before = rest.len();
        let mut dec =
            StreamingDecoder::new(rest).map_err(|e| format!("zstd 帧头解析失败：{e}"))?;
        if let Err(e) = dec.read_to_end(&mut out) {
            if frames == 0 {
                return Err(format!("zstd 解压失败：{e}"));
            }
            break;
        }
        frames += 1;
        let left = dec.into_inner();
        // 解码器没有吃掉任何字节：说明剩下的是不完整帧，交给下次扫描。
        if left.len() >= before {
            break;
        }
        rest = left;
    }
    if frames == 0 {
        return Err("没有可用的 zstd 帧".to_string());
    }
    Ok(out)
}

/// DeepSeek Harness：`$DSH_HOME/sessions/<projectKey>/<sessionId>/session.vN.jsonl.zstd`
///
/// 解压后首行是（不可变的）session header，带 `cwd`；之后每行一个
/// `{type, seq, time, data}` 事件。用量只出现在 `assistant/message` 的
/// `data.usage`，且是 provider 直报的原始值（实测字段）：
/// `inputTokens` 为**未缓存**输入，`cacheReadTokens` / `cacheWriteTokens` 另计，
/// `totalTokens = inputTokens + cacheReadTokens + cacheWriteTokens + outputTokens`。
/// 缓存写入按输入价计费，因此并入 uncached，与 Claude 口径一致。
pub fn parse_dsh(path: &str, text: &str) -> Vec<Record> {
    let abs = abspath(std::path::Path::new(path));
    let mut out = Vec::new();
    let mut project = crate::discover::UNCLASSIFIED.to_string();
    let mut cwd = String::new();
    for (idx, line) in text.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        // 只关心 header 与带用量的事件行，其余行不做完整 JSON 解析。
        if !line.contains("assistant/message") && !line.contains("\"session\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let ty = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        if ty == "session" {
            if let Some(c) = v.get("cwd").and_then(|x| x.as_str()) {
                if !c.is_empty() {
                    cwd = c.to_string();
                    project = project_from_cwd(c);
                }
            }
            continue;
        }
        if ty != "assistant/message" {
            continue;
        }
        let Some(data) = v.get("data") else { continue };
        let Some(usage) = data.get("usage") else { continue };
        let uncached = as_i64(usage.get("inputTokens"));
        let cache_read = as_i64(usage.get("cacheReadTokens"));
        let cache_write = as_i64(usage.get("cacheWriteTokens"));
        let out_tok = as_i64(usage.get("outputTokens"));
        if uncached == 0 && cache_read == 0 && cache_write == 0 && out_tok == 0 {
            continue;
        }
        let epoch = as_f64(v.get("time")) / 1000.0;
        if epoch <= 0.0 {
            continue;
        }
        let model = data
            .get("message")
            .and_then(|m| m.get("source"))
            .and_then(|s| s.get("model"))
            .and_then(|x| x.as_str())
            .filter(|m| !m.is_empty())
            .unwrap_or("deepseek")
            .to_string();
        let date = timeutil::date_of(epoch);
        let line_no = (idx + 1) as i64;
        let ln = line_no.to_string();
        let u = (uncached + cache_write).to_string();
        let c = cache_read.to_string();
        let o = out_tok.to_string();
        let fp = sha1_hex(&[DSH, &abs, &ln, &date, &model, &project, &u, &c, &o]);
        out.push(Record {
            date,
            platform: DSH.to_string(),
            model,
            project: project.clone(),
            cwd: if cwd.is_empty() { project.clone() } else { cwd.clone() },
            requests: 1,
            uncached_in: uncached + cache_write,
            cached_in: cache_read,
            out: out_tok,
            source_file: abs.clone(),
            line_no,
            fingerprint: fp,
            timestamp: epoch,
            credit: 0.0,
            logged_usd: 0.0,
        });
    }
    out
}
