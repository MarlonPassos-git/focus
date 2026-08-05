use std::{path::PathBuf, time::Duration};

use anyhow::{bail, Result};
use chrono::{DateTime, Utc};

use crate::{chromium, config, hosts, model::FocusConfig, schedule};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub profile_names: Vec<String>,
    pub domains: Vec<String>,
    pub hosts_path: PathBuf,
    pub chromium_policy_path: PathBuf,
    pub changed: bool,
}

struct BlockingWriteReport {
    hosts_path: PathBuf,
    chromium_policy_path: PathBuf,
    changed: bool,
}

/// Sync hosts using the real current time.
///
/// # Example
/// ```no_run
/// # use focus::sync::sync_now;
/// sync_now("/etc/focus/config.toml").unwrap();
/// ```
pub fn sync_now(config_path: impl Into<PathBuf>) -> Result<SyncReport> {
    sync_at(config_path, Utc::now())
}

/// Preview active profiles/domains without writing hosts.
///
/// # Example
/// ```
/// # use focus::{model::FocusConfig, sync::preview_now};
/// let report = preview_now(&FocusConfig::default()).unwrap();
/// assert_eq!(report.changed, false);
/// ```
pub fn preview_now(config: &FocusConfig) -> Result<SyncReport> {
    preview_at(config, Utc::now())
}

/// Sync hosts at a supplied instant, useful for tests and timers.
///
/// # Example
/// ```no_run
/// # use chrono::Utc;
/// # use focus::sync::sync_at;
/// sync_at("/etc/focus/config.toml", Utc::now()).unwrap();
/// ```
pub fn sync_at(config_path: impl Into<PathBuf>, now: DateTime<Utc>) -> Result<SyncReport> {
    let path = config_path.into();
    let config = config::load_config(&path)?;
    let preview = preview_at(&config, now)?;
    let write_report = write_blocking_targets(&config, &preview.domains)?;
    hosts::flush_dns_cache();
    Ok(with_write_report(preview, write_report))
}

/// Reset the managed hosts block for a config.
///
/// # Example
/// ```no_run
/// # use focus::sync::reset;
/// reset("/etc/focus/config.toml").unwrap();
/// ```
pub fn reset(config_path: impl Into<PathBuf>) -> Result<SyncReport> {
    let config = config::load_config(config_path.into())?;
    let domains = Vec::new();
    let write_report = write_blocking_targets(&config, &domains)?;
    hosts::flush_dns_cache();
    Ok(SyncReport {
        profile_names: Vec::new(),
        domains,
        hosts_path: write_report.hosts_path,
        chromium_policy_path: write_report.chromium_policy_path,
        changed: write_report.changed,
    })
}

/// Start a manual profile session by applying one profile immediately.
///
/// # Example
/// ```no_run
/// # use focus::sync::start_profile_session;
/// start_profile_session("/etc/focus/config.toml", "work").unwrap();
/// ```
pub fn start_profile_session(config_path: impl Into<PathBuf>, profile: &str) -> Result<SyncReport> {
    let config = config::load_config(config_path.into())?;
    let profile_config = config.profile(profile)?;
    if profile_config.domains.is_empty() {
        bail!("profile '{profile}' has no domains, expected at least one domain");
    }
    let domains = profile_config.domains.clone();
    let write_report = write_blocking_targets(&config, &domains)?;
    hosts::flush_dns_cache();
    Ok(SyncReport {
        profile_names: vec![profile.to_string()],
        domains,
        hosts_path: write_report.hosts_path,
        chromium_policy_path: write_report.chromium_policy_path,
        changed: write_report.changed,
    })
}

/// Parse session duration text.
///
/// # Example
/// ```
/// # use focus::sync::parse_duration;
/// assert_eq!(parse_duration("1h").unwrap().as_secs(), 3600);
/// ```
pub fn parse_duration(value: &str) -> Result<Duration> {
    schedule::parse_duration(value)
}

fn preview_at(config: &FocusConfig, now: DateTime<Utc>) -> Result<SyncReport> {
    let profiles = schedule::active_profiles(config, now)?;
    let domains = schedule::active_domains(config, now)?;
    let profile_names = profiles.into_iter().map(|profile| profile.name).collect();
    Ok(SyncReport {
        profile_names,
        domains,
        hosts_path: PathBuf::from(&config.hosts_path),
        chromium_policy_path: PathBuf::from(&config.chromium_policy_path),
        changed: false,
    })
}

fn write_blocking_targets(config: &FocusConfig, domains: &[String]) -> Result<BlockingWriteReport> {
    let hosts_report = hosts::write_managed_hosts(&config.hosts_path, domains)?;
    let policy_report = chromium::write_url_blocklist(&config.chromium_policy_path, domains)?;
    Ok(BlockingWriteReport {
        hosts_path: hosts_report.path,
        chromium_policy_path: policy_report.path,
        changed: hosts_report.changed || policy_report.changed,
    })
}

fn with_write_report(preview: SyncReport, write: BlockingWriteReport) -> SyncReport {
    SyncReport {
        hosts_path: write.hosts_path,
        chromium_policy_path: write.chromium_policy_path,
        changed: write.changed,
        ..preview
    }
}
