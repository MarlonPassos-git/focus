use std::{collections::BTreeSet, path::PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use crate::{
    break_store::BreakStore,
    breaks::{self, BreakCandidate},
    config,
    model::FocusConfig,
    sync,
};

#[derive(Debug, Clone)]
pub(crate) struct BreakSelectorSnapshot {
    pub candidates: Vec<BreakCandidate>,
    pub duration_ms: u64,
    pub timezone: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BreakExpiryRequest {
    pub config_path: PathBuf,
    pub duration_ms: u64,
    pub expires_at: DateTime<Utc>,
    pub state_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartedBreak {
    pub domains: Vec<String>,
    pub duration_ms: u64,
    pub expires_at: DateTime<Utc>,
    pub timezone: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BreakStartOutcome {
    Cancelled,
    Started(StartedBreak),
}

pub(crate) trait BreakExpiryScheduler {
    fn schedule_expiry(&self, request: &BreakExpiryRequest) -> Result<()>;
}

pub(crate) fn selector_snapshot_at(
    config_path: &std::path::Path,
    now: DateTime<Utc>,
) -> Result<BreakSelectorSnapshot> {
    let config = config::load_config(config_path)?;
    breaks::validate_break_duration_ms(config.break_duration_ms)?;
    let store = BreakStore::for_config(config_path)?;
    selector_snapshot_with_store(&config, now, &store)
}

pub(crate) fn start_scheduled_break_at(
    config_path: PathBuf,
    selected_domains: Vec<String>,
    now: DateTime<Utc>,
    scheduler: &dyn BreakExpiryScheduler,
) -> Result<BreakStartOutcome> {
    let store = BreakStore::for_config(&config_path)?;
    start_scheduled_break_with_store(config_path, selected_domains, now, scheduler, &store)
}

pub(crate) fn start_scheduled_break_with_store(
    config_path: PathBuf,
    selected_domains: Vec<String>,
    now: DateTime<Utc>,
    scheduler: &dyn BreakExpiryScheduler,
    store: &BreakStore,
) -> Result<BreakStartOutcome> {
    let _lock = store.acquire_exclusive()?;
    let config = config::load_config(&config_path)?;
    let duration = breaks::validate_break_duration_ms(config.break_duration_ms)?;
    apply_locked_break(
        config_path,
        &config,
        selected_domains,
        now,
        duration,
        scheduler,
        store,
    )
}

fn selector_snapshot_with_store(
    config: &FocusConfig,
    now: DateTime<Utc>,
    store: &BreakStore,
) -> Result<BreakSelectorSnapshot> {
    let scheduled = sync::scheduled_snapshot(config, now)?;
    let mut loaded = store.load();
    breaks::retain_relevant_breaks(&mut loaded.expirations, &scheduled.domain_blocks, now);
    Ok(BreakSelectorSnapshot {
        candidates: breaks::break_candidates(&scheduled.domain_blocks, &loaded.expirations),
        duration_ms: config.break_duration_ms,
        timezone: config.timezone.clone(),
    })
}

fn apply_locked_break(
    config_path: PathBuf,
    config: &FocusConfig,
    selected_domains: Vec<String>,
    now: DateTime<Utc>,
    duration: std::time::Duration,
    scheduler: &dyn BreakExpiryScheduler,
    store: &BreakStore,
) -> Result<BreakStartOutcome> {
    let scheduled = sync::scheduled_snapshot(config, now)?;
    let selected = eligible_selection(&selected_domains, &scheduled.domain_blocks);
    if selected.is_empty() {
        return Ok(BreakStartOutcome::Cancelled);
    }
    let expires_at = expiry_from_duration(now, duration)?;
    schedule_expiry(scheduler, config_path, store, duration, expires_at)?;
    persist_and_apply(config, store, scheduled, selected, now, expires_at)
}

fn eligible_selection(
    selected: &[String],
    scheduled: &[crate::schedule::ActiveDomainBlock],
) -> Vec<String> {
    let requested = selected.iter().collect::<BTreeSet<_>>();
    scheduled
        .iter()
        .filter(|block| requested.contains(&block.domain))
        .map(|block| block.domain.clone())
        .collect()
}

fn expiry_from_duration(
    now: DateTime<Utc>,
    duration: std::time::Duration,
) -> Result<DateTime<Utc>> {
    let duration = chrono::Duration::from_std(duration)
        .context("Break duration cannot convert, expected chrono-compatible milliseconds")?;
    Ok(now + duration)
}

fn schedule_expiry(
    scheduler: &dyn BreakExpiryScheduler,
    config_path: PathBuf,
    store: &BreakStore,
    duration: std::time::Duration,
    expires_at: DateTime<Utc>,
) -> Result<()> {
    scheduler.schedule_expiry(&BreakExpiryRequest {
        config_path,
        duration_ms: duration.as_millis() as u64,
        expires_at,
        state_key: store.key().to_string(),
    })
}

fn persist_and_apply(
    config: &FocusConfig,
    store: &BreakStore,
    scheduled: sync::ScheduledSnapshot,
    selected: Vec<String>,
    now: DateTime<Utc>,
    expires_at: DateTime<Utc>,
) -> Result<BreakStartOutcome> {
    let mut loaded = store.load();
    breaks::retain_relevant_breaks(&mut loaded.expirations, &scheduled.domain_blocks, now);
    breaks::set_domain_breaks(&mut loaded.expirations, &selected, expires_at);
    store.save(&loaded.expirations)?;
    let warnings = loaded.warning.into_iter().collect::<Vec<_>>();
    sync::write_effective_targets(config, &scheduled, &loaded.expirations, warnings.clone())?;
    Ok(BreakStartOutcome::Started(StartedBreak {
        domains: selected,
        duration_ms: config.break_duration_ms,
        expires_at,
        timezone: config.timezone.clone(),
        warnings,
    }))
}
