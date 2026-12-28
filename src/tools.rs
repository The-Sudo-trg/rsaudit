//! Read-only tools the model can call. Paths cannot leave the repo.
use crate::Res;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

/// Trait for formatting security audit reports in different formats.
/// Can be used by main.rs, llm.rs, or any module needing report output.
pub trait ReportFormatter: Send + Sync {
    /// Format a single finding into the report style.
    fn format_finding(&self, i: usize, f: &crate::scan::Finding, verdict: &crate::agent::Verdict) -> String;

    /// Format the header of the report.
    fn format_header(&self, total: usize, max_shown: usize) -> String;

    /// Format the footer/additional info.
    fn format_footer(&self, total: usize, max_shown: usize) -> String {
        if total > max_shown {
            format!("\n*Showing {} of {} findings. Set MAX_FINDINGS env var to show all.*\n", max_shown, total)
        } else {
            String::new()
        }
    }
}

/// Markdown report formatter (human-readable).
#[derive(Clone)]
pub struct MarkdownFormatter;

impl ReportFormatter for MarkdownFormatter {
    fn format_finding(&self, i: usize, f: &crate::scan::Finding, verdict: &crate::agent::Verdict) -> String {
        format!(
            "\n## {}. {}\n\n- Tool: {}\n- Location: {}:{}\n- Verdict: **{}**\n\n{}\n\nEvidence:\n{}\nProof: {}\n",
            i + 1, f.message, f.tool, f.file, f.line, verdict.verdict, verdict.reason, verdict.evidence, verdict.proof
        )
    }

    fn format_header(&self, total: usize, max_shown: usize) -> String {
        format!("# Security audit\n\n{} findings, {max_shown} triaged.\n", total)
    }

    fn format_footer(&self, total: usize, max_shown: usize) -> String {
        if total > max_shown {
            format!("\n*Showing {} of {} findings. Set MAX_FINDINGS env var to show all.*\n", max_shown, total)
        } else {
            String::new()
        }
    }
}

/// JSON report formatter (machine-readable).
#[derive(Clone)]
pub struct JsonFormatter;

impl ReportFormatter for JsonFormatter {
    fn format_finding(&self, i: usize, f: &crate::scan::Finding, verdict: &crate::agent::Verdict) -> String {
        json!({
            "index": i + 1,
            "tool": f.tool,
            "file": f.file,
            "line": f.line,
            "message": f.message,
            "verdict": verdict.verdict,
            "reason": verdict.reason,
            "evidence": verdict.evidence,
            "proof": verdict.proof
        }).to_string()
    }

    fn format_header(&self, total: usize, max_shown: usize) -> String {
        json!({"total_findings": total, "shown": max_shown}).to_string()
    }

    fn format_footer(&self, total: usize, max_shown: usize) -> String {
        json!({"noted": total > max_shown}).to_string()
    }
}

/// Default markdown formatter for backward compatibility.
pub fn default_formatter() -> Box<dyn ReportFormatter> {
    Box::new(MarkdownFormatter)
}

pub fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else { return out };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue }; // symlinks are neither dir nor file
        let p = e.path();
        if kind.is_dir() && e.file_name() != "target" && e.file_name() != ".git" {
            out.extend(rust_files(&p));
        } else if kind.is_file() && p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
    out.sort();
    out
}

pub fn safe_path(repo: &Path, rel: &str) -> Res<PathBuf> {
    let p = fs::canonicalize(repo.join(rel))?;
    if !p.starts_with(repo) {
        return Err("path is outside the repository".into());
    }
    Ok(p)
}

fn read_file(repo: &Path, rel: &str, start: usize) -> Res<String> {
    let text = fs::read_to_string(safe_path(repo, rel)?)?;
    Ok(text.lines().enumerate().skip(start.saturating_sub(1)).take(150)
        .map(|(i, l)| format!("{}: {l}\n", i + 1)).collect())
}

fn search(repo: &Path, needle: &str) -> String {
    let mut out = Vec::new();
    for p in rust_files(repo) {
        let Ok(text) = fs::read_to_string(&p) else { continue };
        for (i, l) in text.lines().enumerate().filter(|(_, l)| l.contains(needle)) {
            out.push(format!("{}:{}: {}", p.strip_prefix(repo).unwrap_or(&p).display(), i + 1, l.trim()));
            if out.len() == 50 {
                return out.join("\n");
            }
        }
    }
    out.join("\n")
}

pub fn call(repo: &Path, name: &str, a: &Value) -> Res<String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match name {
        "read_file" => read_file(repo, &s("path"), a["start"].as_u64().unwrap_or(1) as usize),
        "search_code" => Ok(search(repo, &s("text"))),
        "find_callers" => Ok(search(repo, &format!("{}(", s("function")))),
        _ => Err("unknown tool".into()),
    }
}

pub fn tool(name: &str, desc: &str, props: Value) -> Value {
    let required: Vec<&String> = props.as_object().into_iter().flat_map(|o| o.keys()).filter(|k| *k != "start").collect();
    json!({"name": name, "description": desc,
        "input_schema": {"type": "object", "properties": props, "required": required}})
}

pub fn read_tools() -> Vec<Value> {
    let s = json!({"type": "string"});
    vec![
        tool("read_file", "Read up to 150 numbered lines", json!({"path": s, "start": {"type": "integer"}})),
        tool("search_code", "Find a substring in .rs files", json!({"text": s})),
        tool("find_callers", "Find text matches for calls to a function", json!({"function": s})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cannot_escape_repo() {
        let repo = fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
        assert!(safe_path(&repo, "/etc/passwd").is_err());
        assert!(safe_path(&repo, "src/main.rs").is_ok());
    }
}