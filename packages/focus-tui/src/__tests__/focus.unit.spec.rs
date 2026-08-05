use std::{
    fs,
    path::{Path, PathBuf},
};

use chrono::{SecondsFormat, TimeZone};
use tempfile::tempdir;

use crate::{
    break_store::BreakStore,
    chromium::{
        render_managed_extension_policy, write_managed_extension_policy, ExtensionBlockReason,
        FOCUS_EXTENSION_ID,
    },
    config,
    domain::{normalize_domain, normalize_domains},
    hosts::{compose_hosts_content, strip_managed_block, BEGIN_MARKER, END_MARKER},
    model::FocusConfig,
    privilege::{sudo_notice_for_paths, SUDO_NOTICE},
    schedule::{active_domains, active_profiles, schedule_matches},
    sync,
    tui::{
        app::{FocusApp, InputMode, Screen},
        ui,
    },
};

#[test]
fn normalize_domain_accepts_url_and_lowercases_host() {
    let domain = normalize_domain("https://WWW.YouTube.com:443/watch?v=1").unwrap();
    assert_eq!(domain, "www.youtube.com");
}

#[test]
fn normalize_domain_rejects_invalid_shape_with_value() {
    let error = normalize_domain("bad domain").unwrap_err().to_string();
    assert!(error.contains("bad domain"));
    assert!(error.contains("expected labels like example.com"));
}

#[test]
fn normalize_domains_sorts_and_deduplicates_blocking_targets() {
    let domains = normalize_domains(&[
        "YouTube.com".into(),
        "reddit.com".into(),
        "youtube.com".into(),
    ])
    .unwrap();
    assert_eq!(domains, vec!["reddit.com", "youtube.com"]);
}

#[test]
fn render_managed_extension_policy_creates_redirect_state() {
    let blocked_until = chrono::Utc.with_ymd_and_hms(2026, 7, 17, 21, 0, 0).unwrap();
    let reason =
        ExtensionBlockReason::new("YouTube.com", vec!["work".into()], blocked_until).unwrap();
    let policy = render_managed_extension_policy(&[reason]).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&policy).unwrap();
    let settings = &parsed["3rdparty"]["extensions"][FOCUS_EXTENSION_ID];

    assert_eq!(parsed["URLBlocklist"], serde_json::json!([]));
    assert_eq!(settings["blockedReasons"][0]["domain"], "youtube.com");
    assert_eq!(settings["blockedReasons"][0]["profileNames"][0], "work");
    assert_eq!(
        settings["blockedReasons"][0]["blockedUntil"],
        blocked_until.to_rfc3339_opts(SecondsFormat::Secs, true)
    );
}

#[test]
fn write_managed_extension_policy_is_idempotent() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("managed/focus.json");
    let first = write_managed_extension_policy(&path, &[]).unwrap();
    let second = write_managed_extension_policy(&path, &[]).unwrap();
    assert!(first.changed);
    assert!(!second.changed);
}

#[test]
fn compose_hosts_content_replaces_existing_managed_block() {
    let original = format!("127.0.0.1 localhost\n{BEGIN_MARKER}\n0.0.0.0 old.com\n{END_MARKER}\n");
    let next = compose_hosts_content(&original, &["youtube.com".into()]).unwrap();
    assert!(next.contains("127.0.0.1 localhost"));
    assert!(next.contains("0.0.0.0 youtube.com"));
    assert!(!next.contains("old.com"));
}

#[test]
fn strip_managed_block_preserves_user_hosts_lines() {
    let original = format!("a\n{BEGIN_MARKER}\nb\n{END_MARKER}\nc\n");
    assert_eq!(strip_managed_block(&original), "a\nc");
}

#[test]
fn default_work_profile_is_active_during_brasilia_workday() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
    let profiles = active_profiles(&FocusConfig::default(), now).unwrap();
    assert_eq!(profiles[0].name, "work");
    assert_eq!(
        profiles[0].blocked_until,
        chrono::Utc.with_ymd_and_hms(2026, 7, 2, 15, 0, 0).unwrap()
    );
}

#[test]
fn default_work_profile_is_inactive_during_lunch_gap() {
    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 15, 30, 0).unwrap();
    assert!(active_profiles(&FocusConfig::default(), now)
        .unwrap()
        .is_empty());
}

#[test]
fn overnight_schedule_matches_after_midnight() {
    let schedule = crate::model::Schedule::new(vec!["Fri".into()], "22:00", "02:00");
    let now = chrono_tz::America::Sao_Paulo
        .with_ymd_and_hms(2026, 7, 4, 1, 0, 0)
        .unwrap();
    assert!(schedule_matches(&schedule, now).unwrap());
}

#[test]
fn overnight_profile_reports_release_after_midnight() {
    let mut config = FocusConfig::default();
    config.profiles.get_mut("work").unwrap().schedules = vec![crate::model::Schedule::new(
        vec!["Fri".into()],
        "22:00",
        "02:00",
    )];
    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 4, 4, 0, 0).unwrap();
    let profile = active_profiles(&config, now).unwrap().remove(0);

    assert_eq!(
        profile.blocked_until,
        chrono::Utc.with_ymd_and_hms(2026, 7, 4, 5, 0, 0).unwrap()
    );
}

#[test]
fn active_domains_returns_normalized_unique_domains() {
    let mut config = FocusConfig::default();
    config
        .add_domain("work", "https://Reddit.com/r/rust")
        .unwrap();
    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
    let domains = active_domains(&config, now).unwrap();
    assert!(domains.contains(&"reddit.com".to_string()));
}

#[test]
fn config_save_and_load_roundtrip_profiles() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut config = FocusConfig::default();
    config.add_profile("study").unwrap();
    config::save_config(&path, &config).unwrap();
    assert!(config::load_config(&path)
        .unwrap()
        .profiles
        .contains_key("study"));
}

#[test]
fn sudo_notice_for_paths_warns_for_non_root_system_config() {
    let notice = sudo_notice_for_paths(
        Path::new("/etc/focus/config.toml"),
        Path::new("/tmp/hosts"),
        Path::new("/tmp/focus.json"),
        1000,
    );
    assert_eq!(notice, Some(SUDO_NOTICE));
}

#[test]
fn sudo_notice_for_paths_warns_for_non_root_system_hosts() {
    let notice = sudo_notice_for_paths(
        Path::new("/tmp/focus.toml"),
        Path::new("/etc/hosts"),
        Path::new("/tmp/focus.json"),
        1000,
    );
    assert_eq!(notice, Some(SUDO_NOTICE));
}

#[test]
fn sudo_notice_for_paths_warns_for_non_root_chromium_policy() {
    let notice = sudo_notice_for_paths(
        Path::new("/tmp/focus.toml"),
        Path::new("/tmp/hosts"),
        Path::new("/etc/chromium/policies/managed/focus.json"),
        1000,
    );
    assert_eq!(notice, Some(SUDO_NOTICE));
}

#[test]
fn sudo_notice_for_paths_stays_hidden_for_root() {
    let notice = sudo_notice_for_paths(
        Path::new("/etc/focus/config.toml"),
        Path::new("/etc/hosts"),
        Path::new("/etc/chromium/policies/managed/focus.json"),
        0,
    );
    assert_eq!(notice, None);
}

#[test]
fn sudo_notice_for_paths_stays_hidden_for_local_paths() {
    let notice = sudo_notice_for_paths(
        Path::new("/tmp/focus.toml"),
        Path::new("/tmp/hosts"),
        Path::new("/tmp/focus.json"),
        1000,
    );
    assert_eq!(notice, None);
}

#[test]
fn tui_render_shows_sudo_notice_in_header() {
    let app = focus_app_with_sudo_notice(Some(SUDO_NOTICE));
    let text = rendered_focus_app_text(&app);
    assert!(text.contains(SUDO_NOTICE));
}

#[test]
fn tui_domains_view_scrolls_to_keep_selected_domain_visible() {
    let mut app = focus_app_with_sudo_notice(None);
    app.screen = Screen::Domains;
    app.config.profiles.get_mut("work").unwrap().domains = numbered_domains(30);

    for _ in 0..29 {
        app.move_down();
    }

    let text = rendered_focus_app_text(&app);
    assert!(text.contains("> domain-29.example"));
    assert!(!text.contains("domain-00.example"));
    assert!(text.contains("Status"));
}

#[test]
fn sync_at_writes_only_temp_hosts_file_for_active_schedule() {
    let dir = tempdir().unwrap();
    let hosts_path = dir.path().join("hosts");
    let policy_path = dir.path().join("focus.json");
    let config_path = dir.path().join("config.toml");
    fs::write(&hosts_path, "127.0.0.1 localhost\n").unwrap();

    let config = FocusConfig {
        hosts_path: hosts_path.display().to_string(),
        chromium_policy_path: policy_path.display().to_string(),
        ..FocusConfig::default()
    };
    config::save_config(&config_path, &config).unwrap();

    let now = chrono::Utc.with_ymd_and_hms(2026, 7, 2, 13, 0, 0).unwrap();
    let store = BreakStore::at(dir.path().join("breaks.json"));
    let report = sync::sync_at_with_store(config_path, now, &store).unwrap();
    let hosts = fs::read_to_string(&hosts_path).unwrap();
    let policy = fs::read_to_string(&policy_path).unwrap();

    assert!(report.changed);
    assert!(hosts.contains("youtube.com"));
    assert!(hosts.contains(BEGIN_MARKER));
    assert!(policy.contains("youtube.com"));
    assert_eq!(report.chromium_policy_path, policy_path);
}

#[test]
fn config_without_chromium_path_loads_default_policy_path() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("legacy.toml");
    fs::write(
        &path,
        "timezone = 'America/Sao_Paulo'\nhosts_path = '/tmp/hosts'\n[profiles]\n",
    )
    .unwrap();
    let config = config::load_config(path).unwrap();
    assert_eq!(
        config.chromium_policy_path,
        crate::model::DEFAULT_CHROMIUM_POLICY_PATH
    );
}

fn focus_app_with_sudo_notice(sudo_notice: Option<&'static str>) -> FocusApp {
    FocusApp {
        config_path: PathBuf::from("/etc/focus/config.toml"),
        config: FocusConfig::default(),
        screen: Screen::Dashboard,
        input_mode: InputMode::Normal,
        profile_cursor: 0,
        item_cursor: 0,
        message: "status".into(),
        sudo_notice,
    }
}

fn numbered_domains(count: usize) -> Vec<String> {
    (0..count)
        .map(|index| format!("domain-{index:02}.example"))
        .collect()
}

fn rendered_focus_app_text(app: &FocusApp) -> String {
    use ratatui::{backend::TestBackend, Terminal};

    let backend = TestBackend::new(90, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::render(frame, app)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}
