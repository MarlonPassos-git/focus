use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result};

use crate::domain::normalize_domains;

pub const BEGIN_MARKER: &str = "# BEGIN FOCUS MANAGED BLOCK";
pub const END_MARKER: &str = "# END FOCUS MANAGED BLOCK";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostsWriteReport {
    pub path: PathBuf,
    pub changed: bool,
}

/// Render the managed hosts block for a domain list.
///
/// # Example
/// ```
/// # use focus::hosts::render_hosts_block;
/// let block = render_hosts_block(&["youtube.com".to_string()]).unwrap();
/// assert!(block.contains("0.0.0.0 youtube.com"));
/// ```
pub fn render_hosts_block(domains: &[String]) -> Result<String> {
    let domains = normalize_domains(domains)?;
    if domains.is_empty() {
        return Ok(String::new());
    }

    let mut block = format!("{BEGIN_MARKER}\n");
    for domain in domains {
        block.push_str(&format!("0.0.0.0 {domain}\n"));
        block.push_str(&format!("::1 {domain}\n"));
    }
    block.push_str(END_MARKER);
    Ok(block)
}

/// Remove the managed Focus block from hosts content.
///
/// # Example
/// ```
/// # use focus::hosts::{strip_managed_block, BEGIN_MARKER, END_MARKER};
/// let input = format!("base\n{BEGIN_MARKER}\n0.0.0.0 x.com\n{END_MARKER}\n");
/// assert_eq!(strip_managed_block(&input), "base");
/// ```
pub fn strip_managed_block(input: &str) -> String {
    let mut kept = Vec::new();
    let mut skipping = false;
    for line in input.lines() {
        if line.trim() == BEGIN_MARKER {
            skipping = true;
            continue;
        }
        if line.trim() == END_MARKER {
            skipping = false;
            continue;
        }
        keep_hosts_line(&mut kept, skipping, line);
    }
    kept.join("\n").trim_end().to_string()
}

/// Build the next hosts file content without writing it.
///
/// # Example
/// ```
/// # use focus::hosts::compose_hosts_content;
/// let next = compose_hosts_content("127.0.0.1 localhost", &["x.com".into()]).unwrap();
/// assert!(next.contains("# BEGIN FOCUS MANAGED BLOCK"));
/// ```
pub fn compose_hosts_content(original: &str, domains: &[String]) -> Result<String> {
    let clean = strip_managed_block(original);
    let block = render_hosts_block(domains)?;
    let mut next = clean.trim_end().to_string();
    if !block.is_empty() {
        next.push('\n');
        next.push_str(&block);
    }
    next.push('\n');
    Ok(next)
}

/// Write only the Focus managed block in a hosts file.
///
/// # Example
/// ```no_run
/// # use focus::hosts::write_managed_hosts;
/// write_managed_hosts("/etc/hosts", &["youtube.com".into()]).unwrap();
/// ```
pub fn write_managed_hosts(path: impl AsRef<Path>, domains: &[String]) -> Result<HostsWriteReport> {
    let path = path.as_ref();
    let original = fs::read_to_string(path)
        .with_context(|| format!("hosts '{}' is missing, expected hosts file", path.display()))?;
    let next = compose_hosts_content(&original, domains)?;
    if next == original {
        return Ok(report(path, false));
    }
    fs::write(path, next).with_context(|| {
        format!(
            "hosts '{}' cannot be written, expected sudo/root access",
            path.display()
        )
    })?;
    Ok(report(path, true))
}

/// Flush Linux DNS caches when available.
///
/// # Example
/// ```no_run
/// # use focus::hosts::flush_dns_cache;
/// flush_dns_cache();
/// ```
pub fn flush_dns_cache() {
    run_best_effort("resolvectl", &["flush-caches"]);
    run_best_effort("systemctl", &["restart", "nscd"]);
}

fn keep_hosts_line<'a>(kept: &mut Vec<&'a str>, skipping: bool, line: &'a str) {
    if !skipping {
        kept.push(line);
    }
}

fn report(path: &Path, changed: bool) -> HostsWriteReport {
    HostsWriteReport {
        path: path.to_path_buf(),
        changed,
    }
}

fn run_best_effort(program: &str, args: &[&str]) {
    let _ = Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
