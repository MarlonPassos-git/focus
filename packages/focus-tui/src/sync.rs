use std::{path::PathBuf, time::Duration};

use anyhow::{bail, Result};
use chrono::{DateTime, Utc};

#[cfg(feature = "chromium")]
use crate::chromium::{self, ExtensionBlockReason};
use crate::{
    break_store::BreakStore,
    breaks::{self, ActiveBreak, BreakExpirations},
    config, hosts,
    model::FocusConfig,
    schedule::{self, ActiveDomainBlock},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub profile_names: Vec<String>,
    pub domains: Vec<String>,
    pub active_breaks: Vec<ActiveBreak>,
    pub warnings: Vec<String>,
    pub hosts_path: PathBuf,
    #[cfg(feature = "chromium")]
    pub chromium_policy_path: PathBuf,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReport {
    pub timezone: String,
    pub profile_names: Vec<String>,
    pub domains: Vec<String>,
    pub active_breaks: Vec<ActiveBreak>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ScheduledSnapshot {
    pub profile_names: Vec<String>,
    pub domain_blocks: Vec<ActiveDomainBlock>,
}

struct BlockingWriteReport {
    hosts_path: PathBuf,
    #[cfg(feature = "chromium")]
    chromium_policy_path: PathBuf,
    changed: bool,
}

/// Sync scheduled blocking using the real current time.
///
/// # Example
/// ```no_run
/// # use focus::sync::sync_now;
/// sync_now("/etc/focus/config.toml").unwrap();
/// ```
pub fn sync_now(config_path: impl Into<PathBuf>) -> Result<SyncReport> {
    sync_at(config_path, Utc::now())
}

/// Preview scheduled domains without reading persistent Break state.
///
/// # Example
/// ```
/// # use focus::{model::FocusConfig, sync::preview_now};
/// let report = preview_now(&FocusConfig::default()).unwrap();
/// assert!(!report.domains.is_empty());
/// ```
pub fn preview_now(config: &FocusConfig) -> Result<SyncReport> {
    let snapshot = scheduled_snapshot(config, Utc::now())?;
    Ok(snapshot_report(
        config,
        &snapshot,
        &BreakExpirations::new(),
        Vec::new(),
    ))
}

/// Report effective blocked domains and active Breaks at current time.
///
/// # Example
/// ```no_run
/// # use focus::sync::status_now;
/// let report = status_now("/etc/focus/config.toml").unwrap();
/// println!("{}", report.timezone);
/// ```
pub fn status_now(config_path: impl Into<PathBuf>) -> Result<StatusReport> {
    status_at(config_path, Utc::now())
}

/// Report effective blocked domains and active Breaks at supplied time.
///
/// # Example
/// ```no_run
/// # use focus::sync::status_at;
/// let report = status_at("/etc/focus/config.toml", chrono::Utc::now()).unwrap();
/// assert!(report.warnings.is_empty());
/// ```
pub fn status_at(config_path: impl Into<PathBuf>, now: DateTime<Utc>) -> Result<StatusReport> {
    let path = config_path.into();
    let store = BreakStore::for_config(&path)?;
    status_at_with_store(path, now, &store)
}

pub(crate) fn status_at_with_store(
    config_path: PathBuf,
    now: DateTime<Utc>,
    store: &BreakStore,
) -> Result<StatusReport> {
    let config = config::load_config(config_path)?;
    status_with_store(&config, now, store)
}

/// Sync scheduled blocking at a supplied instant, useful for timers and tests.
///
/// # Example
/// ```no_run
/// # use focus::sync::sync_at;
/// sync_at("/etc/focus/config.toml", chrono::Utc::now()).unwrap();
/// ```
pub fn sync_at(config_path: impl Into<PathBuf>, now: DateTime<Utc>) -> Result<SyncReport> {
    let path = config_path.into();
    let store = BreakStore::for_config(&path)?;
    sync_at_with_store(path, now, &store)
}

pub(crate) fn sync_at_with_store(
    config_path: PathBuf,
    now: DateTime<Utc>,
    store: &BreakStore,
) -> Result<SyncReport> {
    let _lock = store.acquire_exclusive()?;
    let config = config::load_config(&config_path)?;
    reconcile_store(&config, now, store)
}

/// Reset managed blocking backends without cancelling Break state.
///
/// # Example
/// ```no_run
/// # use focus::sync::reset;
/// reset("/etc/focus/config.toml").unwrap();
/// ```
pub fn reset(config_path: impl Into<PathBuf>) -> Result<SyncReport> {
    let config = config::load_config(config_path.into())?;
    #[cfg(feature = "chromium")]
    let write = write_blocking_targets(&config, &[], &[])?;
    #[cfg(not(feature = "chromium"))]
    let write = write_blocking_targets(&config, &[])?;
    hosts::flush_dns_cache();
    Ok(empty_report(write))
}

/// Start a manual blocking session independently from scheduled Breaks.
///
/// # Example
/// ```no_run
/// # use focus::sync::start_profile_session;
/// start_profile_session("/etc/focus/config.toml", "work", chrono::Utc::now()).unwrap();
/// ```
pub fn start_profile_session(
    config_path: impl Into<PathBuf>,
    profile: &str,
    blocked_until: DateTime<Utc>,
) -> Result<SyncReport> {
    let config = config::load_config(config_path.into())?;
    let profile_config = config.profile(profile)?;
    ensure_profile_domains(profile, &profile_config.domains)?;
    #[cfg(not(feature = "chromium"))]
    let _ = blocked_until;
    #[cfg(feature = "chromium")]
    let reasons = manual_block_reasons(profile, &profile_config.domains, blocked_until)?;
    #[cfg(feature = "chromium")]
    let write = write_blocking_targets(&config, &profile_config.domains, &reasons)?;
    #[cfg(not(feature = "chromium"))]
    let write = write_blocking_targets(&config, &profile_config.domains)?;
    hosts::flush_dns_cache();
    Ok(manual_session_report(
        profile,
        &profile_config.domains,
        write,
    ))
}

/// Parse duration text used by manual focus sessions.
///
/// # Example
/// ```
/// # use focus::sync::parse_duration;
/// assert_eq!(parse_duration("1h").unwrap().as_secs(), 3600);
/// ```
pub fn parse_duration(value: &str) -> Result<Duration> {
    schedule::parse_duration(value)
}

pub(crate) fn scheduled_snapshot(
    config: &FocusConfig,
    now: DateTime<Utc>,
) -> Result<ScheduledSnapshot> {
    let profiles = schedule::active_profiles(config, now)?;
    let domain_blocks = schedule::aggregate_active_domain_blocks(&profiles)?;
    let profile_names = profiles.into_iter().map(|profile| profile.name).collect();
    Ok(ScheduledSnapshot {
        profile_names,
        domain_blocks,
    })
}

pub(crate) fn write_effective_targets(
    config: &FocusConfig,
    snapshot: &ScheduledSnapshot,
    expirations: &BreakExpirations,
    warnings: Vec<String>,
) -> Result<SyncReport> {
    let blocked = breaks::blocked_domain_blocks(&snapshot.domain_blocks, expirations);
    let domains = blocked
        .iter()
        .map(|block| block.domain.clone())
        .collect::<Vec<_>>();
    #[cfg(feature = "chromium")]
    let reasons = extension_block_reasons(&blocked)?;
    #[cfg(feature = "chromium")]
    let write = write_blocking_targets(config, &domains, &reasons)?;
    #[cfg(not(feature = "chromium"))]
    let write = write_blocking_targets(config, &domains)?;
    hosts::flush_dns_cache();
    Ok(effective_report(
        snapshot,
        expirations,
        warnings,
        domains,
        write,
    ))
}

fn status_with_store(
    config: &FocusConfig,
    now: DateTime<Utc>,
    store: &BreakStore,
) -> Result<StatusReport> {
    let snapshot = scheduled_snapshot(config, now)?;
    let mut loaded = store.load();
    breaks::retain_relevant_breaks(&mut loaded.expirations, &snapshot.domain_blocks, now);
    let report = snapshot_report(
        config,
        &snapshot,
        &loaded.expirations,
        warning_list(loaded.warning),
    );
    Ok(StatusReport {
        timezone: config.timezone.clone(),
        profile_names: report.profile_names,
        domains: report.domains,
        active_breaks: report.active_breaks,
        warnings: report.warnings,
    })
}

fn reconcile_store(
    config: &FocusConfig,
    now: DateTime<Utc>,
    store: &BreakStore,
) -> Result<SyncReport> {
    let snapshot = scheduled_snapshot(config, now)?;
    let mut loaded = store.load();
    let pruned =
        breaks::retain_relevant_breaks(&mut loaded.expirations, &snapshot.domain_blocks, now);
    if loaded.needs_repair || pruned {
        store.save(&loaded.expirations)?;
    }
    write_effective_targets(
        config,
        &snapshot,
        &loaded.expirations,
        warning_list(loaded.warning),
    )
}

fn snapshot_report(
    config: &FocusConfig,
    snapshot: &ScheduledSnapshot,
    expirations: &BreakExpirations,
    warnings: Vec<String>,
) -> SyncReport {
    let blocked = breaks::blocked_domain_blocks(&snapshot.domain_blocks, expirations);
    let domains = blocked.into_iter().map(|block| block.domain).collect();
    SyncReport {
        profile_names: snapshot.profile_names.clone(),
        domains,
        active_breaks: breaks::active_breaks(expirations),
        warnings,
        hosts_path: PathBuf::from(&config.hosts_path),
        #[cfg(feature = "chromium")]
        chromium_policy_path: PathBuf::from(&config.chromium_policy_path),
        changed: false,
    }
}

#[cfg(feature = "chromium")]
fn write_blocking_targets(
    config: &FocusConfig,
    domains: &[String],
    reasons: &[ExtensionBlockReason],
) -> Result<BlockingWriteReport> {
    let blocked_page_url = chromium::blocked_page_url(&config.chromium_blocked_page_bind)?;
    let hosts_report = hosts::write_managed_hosts(&config.hosts_path, domains)?;
    let policy_report = chromium::write_managed_extension_policy(
        &config.chromium_policy_path,
        &blocked_page_url,
        reasons,
    )?;
    Ok(BlockingWriteReport {
        hosts_path: hosts_report.path,
        chromium_policy_path: policy_report.path,
        changed: hosts_report.changed || policy_report.changed,
    })
}

#[cfg(not(feature = "chromium"))]
fn write_blocking_targets(config: &FocusConfig, domains: &[String]) -> Result<BlockingWriteReport> {
    let hosts_report = hosts::write_managed_hosts(&config.hosts_path, domains)?;
    Ok(BlockingWriteReport {
        hosts_path: hosts_report.path,
        changed: hosts_report.changed,
    })
}

#[cfg(feature = "chromium")]
fn extension_block_reasons(blocks: &[ActiveDomainBlock]) -> Result<Vec<ExtensionBlockReason>> {
    blocks
        .iter()
        .map(|block| {
            ExtensionBlockReason::new(
                &block.domain,
                block.profile_names.clone(),
                block.blocked_until,
            )
        })
        .collect()
}

#[cfg(feature = "chromium")]
fn manual_block_reasons(
    profile: &str,
    domains: &[String],
    blocked_until: DateTime<Utc>,
) -> Result<Vec<ExtensionBlockReason>> {
    domains
        .iter()
        .map(|domain| ExtensionBlockReason::new(domain, vec![profile.to_string()], blocked_until))
        .collect()
}

fn effective_report(
    snapshot: &ScheduledSnapshot,
    expirations: &BreakExpirations,
    warnings: Vec<String>,
    domains: Vec<String>,
    write: BlockingWriteReport,
) -> SyncReport {
    SyncReport {
        profile_names: snapshot.profile_names.clone(),
        domains,
        active_breaks: breaks::active_breaks(expirations),
        warnings,
        hosts_path: write.hosts_path,
        #[cfg(feature = "chromium")]
        chromium_policy_path: write.chromium_policy_path,
        changed: write.changed,
    }
}

fn empty_report(write: BlockingWriteReport) -> SyncReport {
    SyncReport {
        profile_names: Vec::new(),
        domains: Vec::new(),
        active_breaks: Vec::new(),
        warnings: Vec::new(),
        hosts_path: write.hosts_path,
        #[cfg(feature = "chromium")]
        chromium_policy_path: write.chromium_policy_path,
        changed: write.changed,
    }
}

fn manual_session_report(
    profile: &str,
    domains: &[String],
    write: BlockingWriteReport,
) -> SyncReport {
    let mut report = empty_report(write);
    report.profile_names = vec![profile.to_string()];
    report.domains = domains.to_vec();
    report
}

fn ensure_profile_domains(profile: &str, domains: &[String]) -> Result<()> {
    if domains.is_empty() {
        bail!("profile '{profile}' has no domains, expected at least one domain");
    }
    Ok(())
}

fn warning_list(warning: Option<String>) -> Vec<String> {
    warning.into_iter().collect()
}
