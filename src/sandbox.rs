//! Code from the audited repo is built and run only inside Docker.
use crate::Res;
use std::{path::Path, process::Command};

fn docker(repo: &Path, cache: &str, network: bool, script: &str) -> Res<(bool, String)> {
    let mount = format!("{}:/src:ro", repo.display());
    let mut c = Command::new("docker");
    c.args(["run", "--rm", "--cap-drop=ALL", "--security-opt=no-new-privileges"])
        .args(["--memory=4g", "--cpus=2", "--pids-limit=512"])
        .args(["-v", &mount, "-v", cache, "-e", "CARGO_HOME=/cargo"]);
    if !network {
        c.arg("--network=none");
    }
    // Work on a throwaway copy so the real repo is never modified.
    let full = format!("cp -r /src /tmp/w && cd /tmp/w && {script}");
    let out = c.args(["rsaudit-sandbox", "timeout", "600", "sh", "-c", &full]).output()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    Ok((out.status.success(), text))
}

/// Download dependencies (no build scripts run), then run `script` offline.
/// The cache volume is per run, so one repo cannot poison another's.
pub fn run(repo: &Path, script: &str) -> Res<(bool, String)> {
    let name = format!("rsaudit-{}", std::process::id());
    let cache = format!("{name}:/cargo");
    let result = docker(repo, &cache, true, "cargo fetch -q").and_then(|(ok, log)| {
        if !ok {
            return Err(format!("cargo fetch failed: {}", tail(&log)).into());
        }
        docker(repo, &cache, false, script)
    });
    let _ = Command::new("docker").args(["volume", "rm", &name]).output();
    result
}

pub fn tail(s: &str) -> String {
    let n = s.chars().count();
    s.chars().skip(n.saturating_sub(4000)).collect()
}
