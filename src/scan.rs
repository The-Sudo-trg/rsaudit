use crate::{sandbox, tools, Res};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[derive(Debug, Clone)]
pub struct Finding {
    pub tool: &'static str,
    pub file: String,
    pub line: u64,
    pub message: String,
}

pub fn run(repo: &Path) -> Res<Vec<Finding>> {
    let mut all = audit(repo)?;
    all.extend(clippy(repo)?);
    all.extend(unsafe_blocks(repo));
    Ok(all)
}

/// cargo-audit only reads Cargo.lock, so it is safe to run on the host.
fn audit(repo: &Path) -> Res<Vec<Finding>> {
    let lock = repo.join("Cargo.lock");
    if !lock.exists() {
        eprintln!("warning: no Cargo.lock, skipping cargo audit");
        return Ok(vec![]);
    }
    let out = Command::new("cargo")
        .args(["audit", "--json", "--file"])
        .arg(&lock)
        .current_dir(std::env::temp_dir())
        .output()?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| {
        format!(
            "cargo audit failed: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })?;
    Ok(parse_audit(&v))
}

fn parse_audit(v: &Value) -> Vec<Finding> {
    let text = |v: &Value| v.as_str().unwrap_or("?").to_string();
    v["vulnerabilities"]["list"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| Finding {
            tool: "cargo-audit",
            file: "Cargo.lock".into(),
            line: 0,
            message: format!(
                "{} {} {}: {}",
                text(&x["advisory"]["id"]),
                text(&x["package"]["name"]),
                text(&x["package"]["version"]),
                text(&x["advisory"]["title"])
            ),
        })
        .collect()
}

fn clippy(repo: &Path) -> Res<Vec<Finding>> {
    let script = "cargo clippy --offline --all-targets --message-format=json -- \
        -W clippy::indexing_slicing -W clippy::unwrap_used -W clippy::arithmetic_side_effects \
        -W clippy::undocumented_unsafe_blocks";
    let (ok, out) = sandbox::run(repo, script)?;
    if !ok {
        return Err(format!("clippy failed: {}", sandbox::tail(&out)).into());
    }
    Ok(parse_clippy(&out))
}

fn parse_clippy(out: &str) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    for v in out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        let m = &v["message"];
        let Some(span) = m["spans"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["is_primary"] == true))
        else {
            continue;
        };
        let f = Finding {
            tool: "clippy",
            file: span["file_name"].as_str().unwrap_or("").into(),
            line: span["line_start"].as_u64().unwrap_or(0),
            message: m["message"].as_str().unwrap_or("").into(),
        };
        if !found
            .iter()
            .any(|o| o.file == f.file && o.line == f.line && o.message == f.message)
        {
            found.push(f);
        }
    }
    found
}

fn unsafe_blocks(repo: &Path) -> Vec<Finding> {
    let mut found = Vec::new();
    for path in tools::rust_files(repo) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if code
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|w| w == "unsafe")
            {
                found.push(Finding {
                    tool: "unsafe-search",
                    file: path
                        .strip_prefix(repo)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                    line: i as u64 + 1,
                    message: "unsafe code".into(),
                });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_scanner_output() {
        let c = r#"{"message":{"message":"m","spans":[{"is_primary":true,"file_name":"src/a.rs","line_start":3}]}}"#;
        assert_eq!(parse_clippy(&format!("{c}\n{c}\njunk")).len(), 1);
        let a = serde_json::json!({"vulnerabilities":{"list":[{"advisory":{"id":"X"}}]}});
        assert_eq!(parse_audit(&a).len(), 1);
    }
}
