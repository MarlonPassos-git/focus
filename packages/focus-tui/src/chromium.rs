use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;

use crate::domain::normalize_domain;

pub const FOCUS_EXTENSION_ID: &str = "bakopikenojlbifnfhhobibnhgjfplme";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionBlockReason {
    pub domain: String,
    pub profile_names: Vec<String>,
    pub blocked_until: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromiumPolicyWriteReport {
    pub path: PathBuf,
    pub changed: bool,
}

#[derive(Serialize)]
struct ChromiumManagedPolicy<'a> {
    #[serde(rename = "URLBlocklist")]
    url_blocklist: [String; 0],
    #[serde(rename = "3rdparty")]
    third_party: ThirdPartyPolicy<'a>,
}

#[derive(Serialize)]
struct ThirdPartyPolicy<'a> {
    extensions: BTreeMap<&'static str, FocusExtensionSettings<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FocusExtensionSettings<'a> {
    blocked_reasons: &'a [ExtensionBlockReason],
}

impl ExtensionBlockReason {
    /// Describe why one domain is redirected by the Focus extension.
    ///
    /// # Example
    /// ```
    /// # use chrono::Utc;
    /// # use focus::chromium::ExtensionBlockReason;
    /// let reason = ExtensionBlockReason::new("youtube.com", vec!["work".into()], Utc::now()).unwrap();
    /// assert_eq!(reason.domain, "youtube.com");
    /// ```
    pub fn new(
        domain: &str,
        mut profile_names: Vec<String>,
        blocked_until: DateTime<Utc>,
    ) -> Result<Self> {
        profile_names.sort();
        profile_names.dedup();
        Ok(Self {
            domain: normalize_domain(domain)?,
            profile_names,
            blocked_until: blocked_until.to_rfc3339_opts(SecondsFormat::Secs, true),
        })
    }
}

/// Render extension state as a Chromium managed policy.
///
/// # Example
/// ```
/// # use focus::chromium::render_managed_extension_policy;
/// let policy = render_managed_extension_policy(&[]).unwrap();
/// assert!(policy.contains("blockedReasons"));
/// ```
pub fn render_managed_extension_policy(reasons: &[ExtensionBlockReason]) -> Result<String> {
    let policy = ChromiumManagedPolicy {
        url_blocklist: [],
        third_party: third_party_policy(reasons),
    };
    let content = serde_json::to_string_pretty(&policy)
        .context("Chromium policy cannot serialize, expected JSON-safe extension state")?;
    Ok(format!("{content}\n"))
}

/// Write Focus extension policy when its content changes.
///
/// # Example
/// ```
/// # use tempfile::tempdir;
/// # use focus::chromium::write_managed_extension_policy;
/// let dir = tempdir().unwrap();
/// write_managed_extension_policy(dir.path().join("focus.json"), &[]).unwrap();
/// ```
pub fn write_managed_extension_policy(
    path: impl AsRef<Path>,
    reasons: &[ExtensionBlockReason],
) -> Result<ChromiumPolicyWriteReport> {
    let path = path.as_ref();
    let content = render_managed_extension_policy(reasons)?;
    if read_existing_policy(path)?.as_deref() == Some(&content) {
        return Ok(write_report(path, false));
    }
    ensure_policy_parent(path)?;
    fs::write(path, content).with_context(|| policy_write_error(path))?;
    Ok(write_report(path, true))
}

fn third_party_policy(reasons: &[ExtensionBlockReason]) -> ThirdPartyPolicy<'_> {
    let settings = FocusExtensionSettings {
        blocked_reasons: reasons,
    };
    ThirdPartyPolicy {
        extensions: BTreeMap::from([(FOCUS_EXTENSION_ID, settings)]),
    }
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
