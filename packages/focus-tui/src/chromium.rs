use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::domain::normalize_domains;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromiumPolicyWriteReport {
    pub path: PathBuf,
    pub changed: bool,
}

#[derive(Serialize)]
struct ChromiumManagedPolicy<'a> {
    #[serde(rename = "URLBlocklist")]
    url_blocklist: &'a [String],
}

/// Render active domains as a Chromium managed URL blocklist.
///
/// # Example
/// ```
/// # use focus::chromium::render_url_blocklist;
/// let policy = render_url_blocklist(&["youtube.com".into()]).unwrap();
/// assert!(policy.contains("URLBlocklist"));
/// ```
pub fn render_url_blocklist(domains: &[String]) -> Result<String> {
    let domains = normalize_domains(domains)?;
    let policy = ChromiumManagedPolicy {
        url_blocklist: &domains,
    };
    let content = serde_json::to_string_pretty(&policy)
        .context("Chromium policy cannot serialize, expected JSON-safe domain list")?;
    Ok(format!("{content}\n"))
}

/// Write Focus-owned Chromium policy when its content changes.
///
/// # Example
/// ```
/// # use tempfile::tempdir;
/// # use focus::chromium::write_url_blocklist;
/// let dir = tempdir().unwrap();
/// write_url_blocklist(dir.path().join("focus.json"), &["youtube.com".into()]).unwrap();
/// ```
pub fn write_url_blocklist(
    path: impl AsRef<Path>,
    domains: &[String],
) -> Result<ChromiumPolicyWriteReport> {
    let path = path.as_ref();
    let content = render_url_blocklist(domains)?;
    let current = read_existing_policy(path)?;
    if current.as_deref() == Some(&content) {
        return Ok(write_report(path, false));
    }
    ensure_policy_parent(path)?;
    fs::write(path, content).with_context(|| policy_write_error(path))?;
    Ok(write_report(path, true))
}

fn read_existing_policy(path: &Path) -> Result<Option<String>> {
    if !path.exists() {
        return Ok(None);
    }
    fs::read_to_string(path).map(Some).with_context(|| {
        format!(
            "Chromium policy '{}' cannot be read, expected UTF-8 JSON",
            path.display()
        )
    })
}

fn ensure_policy_parent(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent).with_context(|| {
        format!(
            "Chromium policy dir '{}' cannot be created, expected writable parent",
            parent.display()
        )
    })
}

fn policy_write_error(path: &Path) -> String {
    format!(
        "Chromium policy '{}' cannot be written, expected sudo/root access",
        path.display()
    )
}

fn write_report(path: &Path, changed: bool) -> ChromiumPolicyWriteReport {
    ChromiumPolicyWriteReport {
        path: path.to_path_buf(),
        changed,
    }
}
