use std::fs;

use chrono::TimeZone;
use tempfile::tempdir;

use crate::{
    config,
    hosts::{BEGIN_MARKER, END_MARKER},
    model::{FocusConfig, Profile, Schedule},
    sync, systemd,
};

#[test]
fn systemd_units_run_root_sync_every_minute() {
    let service = systemd::render_service_unit("/usr/local/bin/focus", "/etc/focus/config.toml");
    let timer = systemd::render_timer_unit();

    assert!(service.contains("ConditionPathExists=/etc/focus/config.toml"));
    assert!(service.contains("Type=oneshot"));
    assert!(service.contains("User=root"));
    assert!(service.contains("ExecStart=/usr/local/bin/focus sync --config /etc/focus/config.toml"));
    assert!(timer.contains("Unit=focus-sync.service"));
    assert!(timer.contains("OnBootSec=15s"));
    assert!(timer.contains("OnCalendar=*-*-* *:*:00"));
    assert!(timer.contains("Persistent=true"));
    assert!(timer.contains("WantedBy=timers.target"));
}

#[test]
fn sync_releases_reddit_at_brasilia_end_boundary() {
    let dir = tempdir().unwrap();
    let hosts_path = dir.path().join("hosts");
    let policy_path = dir.path().join("focus.json");
    let config_path = dir.path().join("config.toml");
    fs::write(&hosts_path, "127.0.0.1 localhost\n").unwrap();

    config::save_config(
        &config_path,
        &reddit_until_six_config(&hosts_path, &policy_path),
    )
    .unwrap();
    let before_end = brasilia_time(2026, 7, 6, 17, 59);
    sync::sync_at(&config_path, before_end).unwrap();
    assert!(fs::read_to_string(&hosts_path)
        .unwrap()
        .contains("reddit.com"));

    let at_end = brasilia_time(2026, 7, 6, 18, 0);
    let report = sync::sync_at(&config_path, at_end).unwrap();
    let hosts = fs::read_to_string(&hosts_path).unwrap();
    let policy = fs::read_to_string(&policy_path).unwrap();

    assert!(report.changed);
    assert!(!hosts.contains("reddit.com"));
    assert!(!hosts.contains(BEGIN_MARKER));
    assert!(!hosts.contains(END_MARKER));
    assert_eq!(policy, "{\n  \"URLBlocklist\": []\n}\n");
}

#[test]
fn sync_adds_new_active_domain_to_hosts_and_chromium_policy() {
    let dir = tempdir().unwrap();
    let hosts_path = dir.path().join("hosts");
    let policy_path = dir.path().join("focus.json");
    let config_path = dir.path().join("config.toml");
    fs::write(&hosts_path, "127.0.0.1 localhost\n").unwrap();

    let mut config = reddit_until_six_config(&hosts_path, &policy_path);
    config
        .add_domain("work", "https://LinkedIn.com/jobs")
        .unwrap();
    config::save_config(&config_path, &config).unwrap();
    sync::sync_at(&config_path, brasilia_time(2026, 7, 6, 15, 0)).unwrap();

    assert!(fs::read_to_string(&hosts_path)
        .unwrap()
        .contains("linkedin.com"));
    assert!(fs::read_to_string(&policy_path)
        .unwrap()
        .contains("linkedin.com"));
}

#[test]
fn reset_clears_hosts_and_chromium_policy_together() {
    let dir = tempdir().unwrap();
    let hosts_path = dir.path().join("hosts");
    let policy_path = dir.path().join("focus.json");
    let config_path = dir.path().join("config.toml");
    fs::write(&hosts_path, "127.0.0.1 localhost\n").unwrap();
    config::save_config(
        &config_path,
        &reddit_until_six_config(&hosts_path, &policy_path),
    )
    .unwrap();

    sync::sync_at(&config_path, brasilia_time(2026, 7, 6, 15, 0)).unwrap();
    sync::reset(&config_path).unwrap();

    assert!(!fs::read_to_string(&hosts_path)
        .unwrap()
        .contains("reddit.com"));
    assert_eq!(
        fs::read_to_string(&policy_path).unwrap(),
        "{\n  \"URLBlocklist\": []\n}\n"
    );
}

fn reddit_until_six_config(
    hosts_path: &std::path::Path,
    policy_path: &std::path::Path,
) -> FocusConfig {
    let mut config = FocusConfig {
        hosts_path: hosts_path.display().to_string(),
        chromium_policy_path: policy_path.display().to_string(),
        ..FocusConfig::default()
    };
    config.profiles.clear();
    config
        .profiles
        .insert("work".into(), reddit_until_six_profile());
    config
}

fn reddit_until_six_profile() -> Profile {
    Profile {
        enabled: true,
        description: "Reddit until six".into(),
        domains: vec!["reddit.com".into()],
        schedules: vec![Schedule::new(vec!["Mon".into()], "13:00", "18:00")],
    }
}

fn brasilia_time(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
) -> chrono::DateTime<chrono::Utc> {
    chrono_tz::America::Sao_Paulo
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .unwrap()
        .with_timezone(&chrono::Utc)
}
