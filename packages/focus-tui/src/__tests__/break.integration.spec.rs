use std::{fs, path::PathBuf, sync::Mutex, thread};

use anyhow::{bail, Result};
use chrono::{TimeZone, Utc};
use tempfile::{tempdir, TempDir};

use crate::{
    break_service::{
        start_scheduled_break_with_store, BreakExpiryRequest, BreakExpiryScheduler,
        BreakStartOutcome,
    },
    break_store::BreakStore,
    config,
    hosts::BEGIN_MARKER,
    model::{FocusConfig, Profile, Schedule},
    sync,
};

#[derive(Default)]
struct RecordingBreakScheduler {
    requests: Mutex<Vec<BreakExpiryRequest>>,
    fails: bool,
}

impl BreakExpiryScheduler for RecordingBreakScheduler {
    fn schedule_expiry(&self, request: &BreakExpiryRequest) -> Result<()> {
        if self.fails {
            bail!(
                "Break expiry '{}' cannot schedule, expected recording scheduler success",
                request.expires_at
            );
        }
        self.requests.lock().unwrap().push(request.clone());
        Ok(())
    }
}

#[test]
fn selected_break_removes_only_chosen_domain_from_both_backends() {
    let fixture = BreakFixture::workday();
    let scheduler = RecordingBreakScheduler::default();
    let now = utc_time(2026, 7, 6, 14, 0, 0);

    let outcome = fixture.start_break(vec!["youtube.com".into()], now, &scheduler);

    assert!(matches!(outcome, BreakStartOutcome::Started(_)));
    let hosts = fs::read_to_string(&fixture.hosts_path).unwrap();
    assert!(!hosts.contains("youtube.com"));
    assert!(hosts.contains("reddit.com"));
    #[cfg(feature = "chromium")]
    {
        let reasons = fixture.policy_reasons();
        assert!(!reasons
            .iter()
            .any(|reason| reason["domain"] == "youtube.com"));
        assert!(reasons
            .iter()
            .any(|reason| reason["domain"] == "reddit.com"));
    }
    assert_eq!(scheduler.requests.lock().unwrap().len(), 1);
}

#[test]
fn expiry_sync_restores_domain_to_hosts_and_extension_policy() {
    let fixture = BreakFixture::workday();
    let scheduler = RecordingBreakScheduler::default();
    let now = utc_time(2026, 7, 6, 14, 0, 0);
    fixture.start_break(vec!["youtube.com".into()], now, &scheduler);

    let report = sync::sync_at_with_store(
        fixture.config_path.clone(),
        now + chrono::Duration::minutes(6),
        &fixture.store,
    )
    .unwrap();

    assert!(report.active_breaks.is_empty());
    assert!(report.domains.contains(&"youtube.com".to_string()));
    assert!(fs::read_to_string(&fixture.hosts_path)
        .unwrap()
        .contains("youtube.com"));
    #[cfg(feature = "chromium")]
    assert!(fixture
        .policy_reasons()
        .iter()
        .any(|reason| reason["domain"] == "youtube.com"));
}

#[test]
fn repeated_break_restarts_only_reselected_domain() {
    let fixture = BreakFixture::workday();
    let scheduler = RecordingBreakScheduler::default();
    let first = utc_time(2026, 7, 6, 14, 0, 0);
    fixture.start_break(
        vec!["reddit.com".into(), "youtube.com".into()],
        first,
        &scheduler,
    );
    fixture.start_break(
        vec!["youtube.com".into()],
        first + chrono::Duration::minutes(2),
        &scheduler,
    );

    let status = sync::status_at_with_store(
        fixture.config_path.clone(),
        first + chrono::Duration::minutes(3),
        &fixture.store,
    )
    .unwrap();

    assert_eq!(
        break_expiry(&status, "reddit.com"),
        first + chrono::Duration::minutes(5)
    );
    assert_eq!(
        break_expiry(&status, "youtube.com"),
        first + chrono::Duration::minutes(7)
    );
}

#[test]
fn inactive_schedule_discards_break_before_domain_reactivates() {
    let fixture = BreakFixture::with_schedules(vec![
        Schedule::new(vec!["Mon".into()], "12:00", "12:01"),
        Schedule::new(vec!["Mon".into()], "12:02", "13:00"),
    ]);
    let scheduler = RecordingBreakScheduler::default();
    let start = utc_time(2026, 7, 6, 12, 0, 0);
    fixture.start_break(vec!["youtube.com".into()], start, &scheduler);

    sync::sync_at_with_store(
        fixture.config_path.clone(),
        utc_time(2026, 7, 6, 12, 1, 30),
        &fixture.store,
    )
    .unwrap();
    let reactivated = sync::sync_at_with_store(
        fixture.config_path.clone(),
        utc_time(2026, 7, 6, 12, 2, 30),
        &fixture.store,
    )
    .unwrap();

    assert!(reactivated.active_breaks.is_empty());
    assert_eq!(reactivated.domains, vec!["reddit.com", "youtube.com"]);
}

#[test]
fn corrupt_break_state_fails_closed_and_repairs_runtime_file() {
    let fixture = BreakFixture::workday();
    fs::write(&fixture.state_path, "{not-json").unwrap();

    let report = sync::sync_at_with_store(
        fixture.config_path.clone(),
        utc_time(2026, 7, 6, 14, 0, 0),
        &fixture.store,
    )
    .unwrap();

    assert_eq!(report.domains, vec!["reddit.com", "youtube.com"]);
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].contains(fixture.state_path.to_str().unwrap()));
    let repaired: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&fixture.state_path).unwrap()).unwrap();
    assert_eq!(repaired["breaks"], serde_json::json!({}));
}

#[test]
fn scheduler_failure_keeps_state_and_backends_unchanged() {
    let fixture = BreakFixture::workday();
    let scheduler = RecordingBreakScheduler {
        fails: true,
        ..RecordingBreakScheduler::default()
    };

    let error = start_scheduled_break_with_store(
        fixture.config_path.clone(),
        vec!["youtube.com".into()],
        utc_time(2026, 7, 6, 14, 0, 0),
        &scheduler,
        &fixture.store,
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("cannot schedule"));
    assert!(!fixture.state_path.exists());
    assert!(!fs::read_to_string(&fixture.hosts_path)
        .unwrap()
        .contains(BEGIN_MARKER));
    #[cfg(feature = "chromium")]
    assert!(!fixture.policy_path.exists());
}

#[test]
fn concurrent_breaks_preserve_both_domain_exceptions() {
    let fixture = BreakFixture::workday();
    let scheduler = std::sync::Arc::new(RecordingBreakScheduler::default());
    let now = utc_time(2026, 7, 6, 14, 0, 0);
    let first = concurrent_break_call(&fixture, scheduler.clone(), "youtube.com", now);
    let second = concurrent_break_call(&fixture, scheduler, "reddit.com", now);

    first.join().unwrap();
    second.join().unwrap();
    let status =
        sync::status_at_with_store(fixture.config_path.clone(), now, &fixture.store).unwrap();

    assert_eq!(status.active_breaks.len(), 2);
    assert!(status.domains.is_empty());
}

struct BreakFixture {
    _directory: TempDir,
    config_path: PathBuf,
    hosts_path: PathBuf,
    #[cfg(feature = "chromium")]
    policy_path: PathBuf,
    state_path: PathBuf,
    store: BreakStore,
}

impl BreakFixture {
    fn workday() -> Self {
        Self::with_schedules(vec![Schedule::new(vec!["Mon".into()], "13:00", "18:00")])
    }

    fn with_schedules(schedules: Vec<Schedule>) -> Self {
        let directory = tempdir().unwrap();
        let config_path = directory.path().join("config.toml");
        let hosts_path = directory.path().join("hosts");
        let state_path = directory.path().join("breaks.json");
        fs::write(&hosts_path, "127.0.0.1 localhost\n").unwrap();
        let config = scheduled_config(&hosts_path, schedules);
        config::save_config(&config_path, &config).unwrap();
        let store = BreakStore::at(state_path.clone());
        #[cfg(feature = "chromium")]
        let policy_path = directory.path().join("focus.json");
        Self {
            _directory: directory,
            config_path,
            hosts_path,
            #[cfg(feature = "chromium")]
            policy_path,
            state_path,
            store,
        }
    }

    fn start_break(
        &self,
        domains: Vec<String>,
        now: chrono::DateTime<Utc>,
        scheduler: &dyn BreakExpiryScheduler,
    ) -> BreakStartOutcome {
        start_scheduled_break_with_store(
            self.config_path.clone(),
            domains,
            now,
            scheduler,
            &self.store,
        )
        .unwrap()
    }

    #[cfg(feature = "chromium")]
    fn policy_reasons(&self) -> Vec<serde_json::Value> {
        let policy: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&self.policy_path).unwrap()).unwrap();
        policy["3rdparty"]["extensions"][crate::chromium::FOCUS_EXTENSION_ID]["blockedReasons"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn scheduled_config(hosts_path: &std::path::Path, schedules: Vec<Schedule>) -> FocusConfig {
    let mut config = FocusConfig {
        timezone: "UTC".into(),
        hosts_path: hosts_path.display().to_string(),
        break_duration_ms: 300_000,
        #[cfg(feature = "chromium")]
        chromium_policy_path: hosts_path
            .with_file_name("focus.json")
            .display()
            .to_string(),
        ..FocusConfig::default()
    };
    config.profiles.clear();
    config.profiles.insert(
        "work".into(),
        Profile {
            enabled: true,
            description: "work".into(),
            domains: vec!["reddit.com".into(), "youtube.com".into()],
            schedules,
        },
    );
    config
}

fn break_expiry(report: &sync::StatusReport, domain: &str) -> chrono::DateTime<Utc> {
    report
        .active_breaks
        .iter()
        .find(|active| active.domain == domain)
        .unwrap()
        .expires_at
}

fn concurrent_break_call(
    fixture: &BreakFixture,
    scheduler: std::sync::Arc<RecordingBreakScheduler>,
    domain: &'static str,
    now: chrono::DateTime<Utc>,
) -> thread::JoinHandle<()> {
    let config_path = fixture.config_path.clone();
    let store = fixture.store.clone();
    thread::spawn(move || {
        start_scheduled_break_with_store(
            config_path,
            vec![domain.into()],
            now,
            scheduler.as_ref(),
            &store,
        )
        .unwrap();
    })
}

fn utc_time(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, minute, second)
        .unwrap()
}
