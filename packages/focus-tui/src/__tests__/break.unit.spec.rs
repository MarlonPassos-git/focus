use std::{fs, path::Path};

use chrono::{Duration, TimeZone};
use clap::Parser;
use crossterm::event::KeyCode;
use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;

use crate::{
    break_command::format_status_breaks,
    break_service::BreakExpiryRequest,
    breaks::{
        format_break_duration, validate_break_duration_ms, ActiveBreak, BreakCandidate,
        MAX_BREAK_DURATION_MS,
    },
    cli::{Cli, Command},
    config,
    model::{FocusConfig, Profile, Schedule, DEFAULT_BREAK_DURATION_MS},
    privilege::require_break_root,
    schedule::active_domain_blocks,
    systemd::{break_expiry_command, validate_sync_timer_active},
    tui::break_selector::{self, BreakSelector},
};

#[test]
fn legacy_config_uses_five_minute_break_duration() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("focus.toml");
    fs::write(
        &path,
        "timezone = 'UTC'\nhosts_path = '/tmp/hosts'\nchromium_policy_path = '/tmp/focus.json'\n[profiles]\n",
    )
    .unwrap();

    let loaded = config::load_config(path).unwrap();

    assert_eq!(loaded.break_duration_ms, DEFAULT_BREAK_DURATION_MS);
}

#[test]
fn break_duration_rejects_values_outside_configured_range() {
    let zero = validate_break_duration_ms(0).unwrap_err().to_string();
    let above = validate_break_duration_ms(MAX_BREAK_DURATION_MS + 1)
        .unwrap_err()
        .to_string();

    assert!(zero.contains("break_duration_ms '0'"));
    assert!(zero.contains("expected integer from 1"));
    assert!(above.contains(&(MAX_BREAK_DURATION_MS + 1).to_string()));
}

#[test]
fn break_duration_formats_milliseconds_for_terminal() {
    assert_eq!(format_break_duration(300_000), "5m");
    assert_eq!(format_break_duration(1_500), "1s");
    assert_eq!(format_break_duration(500), "500ms");
}

#[test]
fn active_domain_block_combines_profile_sources() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 6, 14, 0, 0).unwrap();
    let config = overlapping_profile_config();

    let youtube = active_domain_blocks(&config, now)
        .unwrap()
        .into_iter()
        .find(|block| block.domain == "youtube.com")
        .unwrap();

    assert_eq!(youtube.profile_names, vec!["study", "work"]);
    assert_eq!(
        youtube.blocked_until,
        chrono::Utc.with_ymd_and_hms(2026, 7, 6, 18, 0, 0).unwrap()
    );
}

#[test]
fn break_selector_marks_multiple_domains_and_shows_active_break() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
    let candidates = selector_candidates(now);
    let mut selector = BreakSelector::new(candidates, "5m".into(), chrono_tz::UTC);

    selector.toggle_current();
    selector.move_down();
    selector.toggle_current();

    assert_eq!(
        selector.selected_domains(),
        vec!["reddit.com", "youtube.com"]
    );
    let text = rendered_selector_text(&selector);
    assert!(text.contains("[x] reddit.com"));
    assert!(text.contains("Break until 12:04:00"));
    assert!(text.contains("space: select"));
}

#[test]
fn break_selector_filters_domains_and_preserves_selection() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
    let mut selector = BreakSelector::new(selector_candidates(now), "5m".into(), chrono_tz::UTC);
    selector.toggle_current();

    break_selector::handle_key(&mut selector, KeyCode::Char('/'));
    for character in "tube".chars() {
        break_selector::handle_key(&mut selector, KeyCode::Char(character));
    }
    break_selector::handle_key(&mut selector, KeyCode::Enter);
    selector.toggle_current();

    assert_eq!(
        selector.selected_domains(),
        vec!["reddit.com", "youtube.com"]
    );
    let text = rendered_selector_text(&selector);
    assert!(!text.contains("reddit.com"));
    assert!(text.contains("[x] youtube.com"));
    assert!(text.contains("/: filter (tube)"));
}

#[test]
fn break_selector_toggles_all_filtered_domains_only() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
    let mut selector = BreakSelector::new(selector_candidates(now), "5m".into(), chrono_tz::UTC);
    selector.toggle_current();
    break_selector::handle_key(&mut selector, KeyCode::Char('/'));
    for character in "tube".chars() {
        break_selector::handle_key(&mut selector, KeyCode::Char(character));
    }
    break_selector::handle_key(&mut selector, KeyCode::Enter);

    break_selector::handle_key(&mut selector, KeyCode::Char('a'));
    assert_eq!(
        selector.selected_domains(),
        vec!["reddit.com", "youtube.com"]
    );

    break_selector::handle_key(&mut selector, KeyCode::Char('a'));
    assert_eq!(selector.selected_domains(), vec!["reddit.com"]);
    assert!(rendered_selector_text(&selector).contains("a: all"));
}

#[test]
fn break_selector_escape_clears_filter_and_q_cancels_navigation() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
    let mut selector = BreakSelector::new(selector_candidates(now), "5m".into(), chrono_tz::UTC);

    break_selector::handle_key(&mut selector, KeyCode::Char('/'));
    break_selector::handle_key(&mut selector, KeyCode::Char('q'));
    assert_eq!(
        break_selector::handle_key(&mut selector, KeyCode::Esc),
        None
    );

    let text = rendered_selector_text(&selector);
    assert!(text.contains("reddit.com"));
    assert!(text.contains("youtube.com"));
    assert_eq!(
        break_selector::handle_key(&mut selector, KeyCode::Char('q')),
        Some(Vec::new())
    );
}

#[test]
fn cli_parses_break_as_single_top_level_command() {
    let cli = Cli::try_parse_from(["focus", "break"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Break(_))));
}

#[test]
fn expiry_timer_runs_exact_config_sync() {
    let request = BreakExpiryRequest {
        config_path: "/etc/focus/config.toml".into(),
        duration_ms: 300_000,
        expires_at: chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 5, 0).unwrap(),
        state_key: "abc123".into(),
    };

    let command = break_expiry_command(&request, Path::new("/usr/local/bin/focus"));
    let args = command
        .args
        .iter()
        .map(|value| value.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");

    assert_eq!(command.program, "systemd-run");
    assert!(args.contains("--on-active=300000ms"));
    assert!(args.contains("--timer-property=AccuracySec=1s"));
    assert!(args.contains("/usr/local/bin/focus sync --config /etc/focus/config.toml"));
}

#[test]
fn break_preflight_requires_root_and_active_recovery_timer() {
    let root_error = require_break_root(1000).unwrap_err().to_string();
    let timer_error = validate_sync_timer_active(false).unwrap_err().to_string();

    assert!(root_error.contains("effective uid '1000'"));
    assert!(root_error.contains("sudo focus break"));
    assert!(timer_error.contains("focus-sync.timer"));
    assert!(timer_error.contains("sudo focus systemd install"));
}

#[test]
fn status_formats_break_in_config_timezone_with_remaining_time() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 8, 4, 12, 0, 0).unwrap();
    let active = ActiveBreak {
        domain: "youtube.com".into(),
        expires_at: now + Duration::minutes(5),
    };

    let lines = format_status_breaks(&[active], now, "America/Sao_Paulo").unwrap();

    assert!(lines[0].contains("youtube.com"));
    assert!(lines[0].contains("09:05:00 -03:00"));
    assert!(lines[0].contains("5m remaining"));
}

fn overlapping_profile_config() -> FocusConfig {
    let mut config = FocusConfig {
        timezone: "UTC".into(),
        ..FocusConfig::default()
    };
    config.profiles.clear();
    config
        .profiles
        .insert("work".into(), active_profile(&["youtube.com"], "18:00"));
    config.profiles.insert(
        "study".into(),
        active_profile(&["youtube.com", "reddit.com"], "17:00"),
    );
    config
}

fn active_profile(domains: &[&str], end: &str) -> Profile {
    Profile {
        enabled: true,
        description: "test profile".into(),
        domains: domains.iter().map(|domain| (*domain).to_string()).collect(),
        schedules: vec![Schedule::new(vec!["Mon".into()], "13:00", end)],
    }
}

fn selector_candidates(now: chrono::DateTime<chrono::Utc>) -> Vec<BreakCandidate> {
    vec![
        BreakCandidate {
            domain: "reddit.com".into(),
            profile_names: vec!["work".into()],
            active_until: None,
        },
        BreakCandidate {
            domain: "youtube.com".into(),
            profile_names: vec!["study".into(), "work".into()],
            active_until: Some(now + Duration::minutes(4)),
        },
    ]
}

fn rendered_selector_text(selector: &BreakSelector) -> String {
    let backend = TestBackend::new(100, 16);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| break_selector::render(frame, selector))
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}
