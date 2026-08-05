use std::{collections::BTreeMap, time::Duration};

use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use crate::schedule::ActiveDomainBlock;

pub const MAX_BREAK_DURATION_MS: u64 = 3_600_000;

pub(crate) type BreakExpirations = BTreeMap<String, DateTime<Utc>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveBreak {
    pub domain: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BreakCandidate {
    pub domain: String,
    pub profile_names: Vec<String>,
    pub active_until: Option<DateTime<Utc>>,
}

/// Validate configured Break duration and return its standard duration.
///
/// # Example
/// ```
/// # use focus::breaks::validate_break_duration_ms;
/// assert_eq!(validate_break_duration_ms(300_000).unwrap().as_secs(), 300);
/// ```
pub fn validate_break_duration_ms(value: u64) -> Result<Duration> {
    if value == 0 || value > MAX_BREAK_DURATION_MS {
        bail!(
            "break_duration_ms '{value}' is invalid, expected integer from 1 to {MAX_BREAK_DURATION_MS}"
        );
    }
    Ok(Duration::from_millis(value))
}

/// Format milliseconds for compact terminal output.
///
/// # Example
/// ```
/// # use focus::breaks::format_break_duration;
/// assert_eq!(format_break_duration(300_000), "5m");
/// ```
pub fn format_break_duration(duration_ms: u64) -> String {
    let total_seconds = duration_ms / 1_000;
    if total_seconds.is_multiple_of(3_600) && total_seconds >= 3_600 {
        return format!("{}h", total_seconds / 3_600);
    }
    if total_seconds.is_multiple_of(60) && total_seconds >= 60 {
        return format!("{}m", total_seconds / 60);
    }
    if total_seconds > 0 {
        return format!("{total_seconds}s");
    }
    format!("{duration_ms}ms")
}

/// Format an active Break using configured timezone and remaining duration.
///
/// # Example
/// ```
/// # use chrono::TimeZone;
/// # use focus::breaks::{format_active_break, ActiveBreak};
/// let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
/// let active = ActiveBreak { domain: "youtube.com".into(), expires_at: now + chrono::Duration::minutes(5) };
/// assert!(format_active_break(&active, now, chrono_tz::UTC).contains("youtube.com"));
/// ```
pub fn format_active_break(active: &ActiveBreak, now: DateTime<Utc>, timezone: Tz) -> String {
    let local_expiry = active.expires_at.with_timezone(&timezone);
    let remaining_ms = (active.expires_at - now).num_milliseconds().max(0) as u64;
    format!(
        "break: {} until {} ({remaining} remaining)",
        active.domain,
        local_expiry.format("%Y-%m-%d %H:%M:%S %:z"),
        remaining = format_break_duration(remaining_ms)
    )
}

pub(crate) fn retain_relevant_breaks(
    expirations: &mut BreakExpirations,
    scheduled: &[ActiveDomainBlock],
    now: DateTime<Utc>,
) -> bool {
    let previous_len = expirations.len();
    expirations.retain(|domain, expiry| {
        *expiry > now && scheduled.iter().any(|block| block.domain == *domain)
    });
    previous_len != expirations.len()
}

pub(crate) fn active_breaks(expirations: &BreakExpirations) -> Vec<ActiveBreak> {
    expirations
        .iter()
        .map(|(domain, expires_at)| ActiveBreak {
            domain: domain.clone(),
            expires_at: *expires_at,
        })
        .collect()
}

pub(crate) fn break_candidates(
    scheduled: &[ActiveDomainBlock],
    expirations: &BreakExpirations,
) -> Vec<BreakCandidate> {
    scheduled
        .iter()
        .map(|block| BreakCandidate {
            domain: block.domain.clone(),
            profile_names: block.profile_names.clone(),
            active_until: expirations.get(&block.domain).copied(),
        })
        .collect()
}

pub(crate) fn blocked_domain_blocks(
    scheduled: &[ActiveDomainBlock],
    expirations: &BreakExpirations,
) -> Vec<ActiveDomainBlock> {
    scheduled
        .iter()
        .filter(|block| !expirations.contains_key(&block.domain))
        .cloned()
        .collect()
}

pub(crate) fn set_domain_breaks(
    expirations: &mut BreakExpirations,
    domains: &[String],
    expires_at: DateTime<Utc>,
) {
    for domain in domains {
        expirations.insert(domain.clone(), expires_at);
    }
}
