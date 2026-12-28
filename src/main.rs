mod agent;
mod llm;
mod sandbox;
mod scan;
mod tools;

use std::{env, fs};

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Res<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (cmd, repo) = match args.as_slice() {
        [c, r] if ["scan", "audit", "fix"].contains(&c.as_str()) => (c.as_str(), r),
        _ => return Err("usage: rsaudit <scan|audit|fix> <repo>".into()),
    };
    let repo = fs::canonicalize(repo)?;
    let findings = scan::run(&repo)?;
    eprintln!("{} findings", findings.len());
    if cmd == "scan" {
        for f in &findings {
            println!("[{}] {}:{} {}", f.tool, f.file, f.line, f.message);
        }
        return Ok(());
    }
    let max: usize = env::var("MAX_FINDINGS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
    let n = findings.len().min(max);
    let formatter = tools::default_formatter();
    let mut report = formatter.format_header(findings.len(), n);
    for (i, f) in findings.iter().take(n).enumerate() {
        eprintln!("triaging {}/{n}: {}", i + 1, f.message);
        let v = agent::triage(&repo, f).unwrap_or_else(|e| agent::Verdict::uncertain(format!("agent error: {e}")));
        report += &formatter.format_finding(i, f, &v);
        if cmd == "fix" && v.verdict == "real" {
            match agent::fix(&repo, f, &v) {
                Ok(msg) => report += &format!("\nFix: {msg}\n"),
                Err(e) => report += &format!("\nFix failed: {e}\n"),
            }
        }
    }
    report += &formatter.format_footer(findings.len(), n);
    fs::write("report.md", report)?;
    println!("wrote report.md");
    Ok(())
}