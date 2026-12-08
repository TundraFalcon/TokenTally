//! 平台日志发现 + 路径/项目名工具。

use crate::config::{expand_home, PlatformSpec, Config};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// 简易通配符匹配：支持 * 与 ?，只用于文件名。
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    // 双指针 + 回溯，避免正则依赖
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ni;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn walk(dir: &Path, pattern: &str, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            walk(&path, pattern, out, depth + 1);
        } else if ft.is_file() {
            let name = entry.file_name().to_string_lossy().to_string();
            if wildcard_match(pattern, &name) {
                out.push(path);
            }
        }
    }
}

/// 探测本机存在的日志：返回 {平台: [绝对路径]}。
pub fn discover(conf: &Config) -> BTreeMap<String, Vec<String>> {
    let mut result = BTreeMap::new();
    for (name, spec) in &conf.platforms {
        if !spec.enabled {
            continue;
        }
        let mut files = Vec::new();
        // 一个平台可以登记多个根目录（用 `;` 分隔），典型场景是 VS Code / Cursor /
        // Insiders 各自的 globalStorage 是并列目录，不属于同一个父目录。
        for root in spec.root.split(';').filter(|s| !s.trim().is_empty()) {
            let dir = expand_home(root);
            walk(&dir, &spec.pattern, &mut files, 0);
        }
        if files.is_empty() {
            continue;
        }
        let mut list: Vec<String> = files.iter().map(|p| abspath(p)).collect();
        list.sort();
        list.dedup();
        result.insert(name.clone(), list);
    }
    result
}

#[allow(dead_code)]
pub fn files_for(spec: &PlatformSpec) -> Vec<String> {
    let mut files = Vec::new();
    for root in spec.root.split(';').filter(|s| !s.trim().is_empty()) {
        let dir = expand_home(root);
        walk(&dir, &spec.pattern, &mut files, 0);
    }
    files.iter().map(|p| abspath(p)).collect()
}

/// 等价于 Python 的 os.path.abspath：转反斜杠、消掉 . 与 ..、补全相对路径。
pub fn abspath(p: &Path) -> String {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    };
    let mut parts: Vec<String> = Vec::new();
    let mut prefix = String::new();
    for comp in abs.components() {
        match comp {
            Component::Prefix(pr) => {
                prefix = pr.as_os_str().to_string_lossy().to_string();
            }
            Component::RootDir => {}
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(name) => {
                parts.push(name.to_string_lossy().to_string());
            }
        }
    }
    if prefix.is_empty() {
        parts.join("\\")
    } else {
        format!("{}\\{}", prefix, parts.join("\\"))
    }
}

pub const UNCLASSIFIED: &str = "未归类";

fn last_component(path: &str) -> String {
    let norm = path.replace('/', "\\");
    norm.rsplit('\\')
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string()
}

pub fn project_from_cwd(cwd: &str) -> String {
    let name = last_component(cwd);
    if name.is_empty() {
        UNCLASSIFIED.to_string()
    } else {
        name
    }
}

fn strip_tail_timestamp(s: &str) -> &str {
    // 形如 -2026-11-03-23-12-04 的尾部时间戳
    let b = s.as_bytes();
    let n = b.len();
    if n < 20 {
        return s;
    }
    let tail = &s[n - 20..];
    let ok = tail.chars().enumerate().all(|(i, c)| match i {
        0 | 5 | 8 | 11 | 14 | 17 => c == '-',
        _ => c.is_ascii_digit(),
    });
    if ok {
        &s[..n - 20]
    } else {
        s
    }
}

pub fn project_from_workbuddy_dir(dirname: &str) -> String {
    if dirname.is_empty() {
        return UNCLASSIFIED.to_string();
    }
    let mut rest = dirname;
    for prefix in ["h-", "c-", "d-", "e-", "f-"] {
        if let Some(stripped) = dirname.strip_prefix(prefix) {
            rest = stripped;
            break;
        }
    }
    if rest.is_empty() {
        return UNCLASSIFIED.to_string();
    }
    let rest = strip_tail_timestamp(rest);
    if rest.is_empty() {
        return UNCLASSIFIED.to_string();
    }
    if !rest.contains(' ') && rest.contains('-') {
        match rest.rsplit('-').next() {
            Some(last) if !last.is_empty() => last.to_string(),
            _ => UNCLASSIFIED.to_string(),
        }
    } else {
        rest.to_string()
    }
}

/// 从日志文件的父目录名推断项目（WorkBuddy 目录即项目）。
pub fn project_from_file(path: &str) -> String {
    let parent = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = last_component(&parent);
    project_from_workbuddy_dir(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard() {
        assert!(wildcard_match("rollout-*.jsonl", "rollout-2026-11-22.jsonl"));
        assert!(!wildcard_match("rollout-*.jsonl", "other.jsonl"));
        assert!(wildcard_match("*.jsonl", "a.b.jsonl"));
    }

    /// 一个平台可登记多个根目录（`;` 分隔），典型场景是 VS Code / Insiders / Cursor
    /// 各自的 globalStorage 互不相邻。
    #[test]
    fn multi_root_platform_collects_all() {
        let base = std::env::temp_dir().join(format!("tt-roots-{}", std::process::id()));
        let a = base.join("a").join("tasks").join("t1");
        let b = base.join("b").join("tasks").join("t2");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("ui_messages.json"), "[]").unwrap();
        std::fs::write(b.join("ui_messages.json"), "[]").unwrap();
        let spec = PlatformSpec {
            root: format!("{};{}", base.join("a").to_string_lossy(), base.join("b").to_string_lossy()),
            pattern: "ui_messages.json".into(),
            enabled: true,
        };
        let files = files_for(&spec);
        assert_eq!(files.len(), 2, "两个根目录各命中一个任务");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn projects() {
        assert_eq!(project_from_cwd("H:\\token totaly\\x"), "x");
        assert_eq!(project_from_workbuddy_dir("h-token totaly"), "token totaly");
        assert_eq!(project_from_workbuddy_dir("c-Users-hp-X-Claw"), "Claw");
        assert_eq!(
            project_from_workbuddy_dir("c-Users-hp-WorkBuddy-2026-11-03-23-12-04"),
            "WorkBuddy"
        );
    }
}
