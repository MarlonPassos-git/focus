use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use crate::{
    break_service::{self, BreakSelectorSnapshot, BreakStartOutcome, StartedBreak},
    breaks, config, privilege, sync, systemd, tui,
};

/// Run interactive scheduled-domain Break selection and apply its expiry.
///
/// # Example
/// ```no_run
/// # use focus::break_command::run;
/// run("/etc/focus/config.toml".into()).unwrap();
/// ```
pub fn run(config_path: PathBuf) -> Result<()> {
    preflight(&config_path)?;
    print_warnings(&sync::sync_now(config_path.clone())?.warnings);
    let snapshot = break_service::selector_snapshot_at(&config_path, Utc::now())?;
    if snapshot.candidates.is_empty() {
        println!("no scheduled blocked domains");
        return Ok(());
    }
    let selected = select_domains(snapshot)?;
    if selected.is_empty() {
        println!("break cancelled");
        return Ok(());
    }
    apply_selection(config_path, selected)
}

fn preflight(config_path: &std::path::Path) -> Result<()> {
    privilege::require_break_root(privilege::current_effective_uid())?;
    systemd::ensure_sync_timer_active()?;
    let config = config::load_config(config_path)?;
    breaks::validate_break_duration_ms(config.break_duration_ms)?;
    Ok(())
}

fn select_domains(snapshot: BreakSelectorSnapshot) -> Result<Vec<String>> {
    let timezone = parse_timezone(&snapshot.timezone)?;
    tui::select_break_domains(snapshot.candidates, snapshot.duration_ms, timezone)
}

fn apply_selection(config_path: PathBuf, selected: Vec<String>) -> Result<()> {
    let scheduler = systemd::SystemdBreakExpiryScheduler;
    let outcome =
        break_service::start_scheduled_break_at(config_path, selected, Utc::now(), &scheduler)?;
    match outcome {
        BreakStartOutcome::Cancelled => println!("break cancelled"),
        BreakStartOutcome::Started(started) => print_started_break(&started)?,
    }
    Ok(())
}

fn print_started_break(started: &StartedBreak) -> Result<()> {
    let timezone = parse_timezone(&started.timezone)?;
    let local_expiry = started.expires_at.with_timezone(&timezone);
    println!(
        "break active for {}: {}",
        breaks::format_break_duration(started.duration_ms),
        started.domains.join(", ")
    );
    println!(
        "access until: {}",
        local_expiry.format("%Y-%m-%d %H:%M:%S %:z")
    );
    print_warnings(&started.warnings);
    Ok(())
}

fn parse_timezone(value: &str) -> Result<Tz> {
    value
        .parse()
        .with_context(|| format!("timezone '{value}' is invalid, expected IANA timezone"))
}

fn print_warnings(warnings: &[String]) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}

/// Format active Breaks for the human-readable status command.
///
/// # Example
/// ```
/// # use focus::break_command::format_status_breaks;
/// let lines = format_status_breaks(&[], chrono::Utc::now(), "UTC").unwrap();
/// assert!(lines.is_empty());
/// ```
pub fn format_status_breaks(
    active_breaks: &[breaks::ActiveBreak],
    now: DateTime<Utc>,
    timezone: &str,
) -> Result<Vec<String>> {
    let timezone = parse_timezone(timezone)?;
    Ok(active_breaks
        .iter()
        .map(|active| breaks::format_active_break(active, now, timezone))
        .collect())
}
