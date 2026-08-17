use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

use anyhow::{Context, Result};

use crate::break_service::{BreakExpiryRequest, BreakExpiryScheduler};

pub const SERVICE_NAME: &str = "focus-sync.service";
pub const TIMER_NAME: &str = "focus-sync.timer";
#[cfg(feature = "chromium")]
pub const PAGE_SERVICE_NAME: &str = "focus-page.service";
const SYSTEMD_UNIT_DIR: &str = "/etc/systemd/system";

pub(crate) struct SystemdBreakExpiryScheduler;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BreakExpiryCommand {
    pub program: OsString,
    pub args: Vec<OsString>,
}

impl BreakExpiryScheduler for SystemdBreakExpiryScheduler {
    fn schedule_expiry(&self, request: &BreakExpiryRequest) -> Result<()> {
        let binary = current_binary_path()?;
        let command = break_expiry_command(request, &binary);
        run_break_expiry_command(command)
    }
}

/// Render the service unit that runs Focus sync.
///
/// # Example
/// ```
/// # use focus::systemd::render_service_unit;
/// let unit = render_service_unit("/usr/local/bin/focus", "/etc/focus/config.toml");
/// assert!(unit.contains("ExecStart="));
/// ```
pub fn render_service_unit(binary_path: impl AsRef<Path>, config_path: impl AsRef<Path>) -> String {
    format!(
        "[Unit]\nDescription=Sync Focus scheduled website blocks\nConditionPathExists={}\n\n[Service]\nType=oneshot\nUser=root\nExecStart={} sync --config {}\n",
        config_path.as_ref().display(),
        binary_path.as_ref().display(),
        config_path.as_ref().display()
    )
}

/// Render a timer unit that reconciles schedules every minute.
///
/// # Example
/// ```
/// # use focus::systemd::render_timer_unit;
/// assert!(render_timer_unit().contains("OnCalendar=*-*-* *:*:00"));
/// ```
pub fn render_timer_unit() -> String {
    format!(
        "[Unit]\nDescription=Run Focus schedule sync every minute\n\n[Timer]\nUnit={SERVICE_NAME}\nOnBootSec=15s\nOnCalendar=*-*-* *:*:00\nAccuracySec=1s\nPersistent=true\nRandomizedDelaySec=0\n\n[Install]\nWantedBy=timers.target\n"
    )
}

/// Render the rootless service that serves the embedded Chromium block page.
///
/// # Example
/// ```
/// # use focus::systemd::render_page_service_unit;
/// let unit = render_page_service_unit("/usr/local/bin/focus", "/etc/focus/config.toml");
/// assert!(unit.contains("DynamicUser=yes"));
/// ```
#[cfg(feature = "chromium")]
pub fn render_page_service_unit(
    binary_path: impl AsRef<Path>,
    config_path: impl AsRef<Path>,
) -> String {
    format!(
        "[Unit]\nDescription=Serve the Focus Chromium block page\nAfter=network.target\nConditionPathExists={}\n\n[Service]\nType=simple\nDynamicUser=yes\nExecStart={} serve --config {}\nRestart=on-failure\nNoNewPrivileges=yes\nPrivateTmp=yes\nProtectHome=yes\nProtectSystem=strict\nRestrictAddressFamilies=AF_INET AF_INET6\n\n[Install]\nWantedBy=multi-user.target\n",
        config_path.as_ref().display(),
        binary_path.as_ref().display(),
        config_path.as_ref().display()
    )
}

/// Print service and timer units to stdout.
///
/// # Example
/// ```no_run
/// # use focus::systemd::print_units;
/// print_units("/etc/focus/config.toml").unwrap();
/// ```
pub fn print_units(config_path: impl AsRef<Path>) -> Result<()> {
    let binary = current_binary_path()?;
    let config_path = config_path.as_ref();
    println!(
        "# {SERVICE_NAME}\n{}",
        render_service_unit(&binary, config_path)
    );
    println!("# {TIMER_NAME}\n{}", render_timer_unit());
    #[cfg(feature = "chromium")]
    println!(
        "# {PAGE_SERVICE_NAME}\n{}",
        render_page_service_unit(&binary, config_path)
    );
    Ok(())
}

/// Install and enable systemd units under /etc/systemd/system.
///
/// # Example
/// ```no_run
/// # use focus::systemd::install_units;
/// install_units("/etc/focus/config.toml").unwrap();
/// ```
pub fn install_units(config_path: impl AsRef<Path>) -> Result<()> {
    let binary = current_binary_path()?;
    let config_path = config_path.as_ref();
    write_unit(SERVICE_NAME, &render_service_unit(&binary, config_path))?;
    write_unit(TIMER_NAME, &render_timer_unit())?;
    #[cfg(feature = "chromium")]
    write_unit(
        PAGE_SERVICE_NAME,
        &render_page_service_unit(&binary, config_path),
    )?;
    run_systemctl(&["daemon-reload"])?;
    run_systemctl(&["enable", "--now", TIMER_NAME])?;
    #[cfg(feature = "chromium")]
    run_systemctl(&["enable", "--now", PAGE_SERVICE_NAME])?;
    run_systemctl(&["start", SERVICE_NAME])
}

/// Disable and remove Focus systemd units.
///
/// # Example
/// ```no_run
/// # use focus::systemd::uninstall_units;
/// uninstall_units().unwrap();
/// ```
pub fn uninstall_units() -> Result<()> {
    run_systemctl(&["disable", "--now", TIMER_NAME])?;
    #[cfg(feature = "chromium")]
    run_systemctl(&["disable", "--now", PAGE_SERVICE_NAME])?;
    remove_unit(SERVICE_NAME)?;
    remove_unit(TIMER_NAME)?;
    #[cfg(feature = "chromium")]
    remove_unit(PAGE_SERVICE_NAME)?;
    run_systemctl(&["daemon-reload"])
}

pub(crate) fn ensure_sync_timer_active() -> Result<()> {
    let status = Command::new("systemctl")
        .args(["is-active", "--quiet", TIMER_NAME])
        .status()
        .context("systemctl 'is-active' failed to start, expected systemd host")?;
    validate_sync_timer_active(status.success())
}

pub(crate) fn validate_sync_timer_active(is_active: bool) -> Result<()> {
    if is_active {
        return Ok(());
    }
    anyhow::bail!(
        "systemd unit '{TIMER_NAME}' is not active, expected recovery timer; run 'sudo focus systemd install'"
    )
}

pub(crate) fn break_expiry_command(
    request: &BreakExpiryRequest,
    binary_path: &Path,
) -> BreakExpiryCommand {
    BreakExpiryCommand {
        program: OsString::from("systemd-run"),
        args: break_expiry_args(request, binary_path),
    }
}

fn break_expiry_args(request: &BreakExpiryRequest, binary_path: &Path) -> Vec<OsString> {
    let unit = expiry_unit_name(request);
    [
        format!("--unit={unit}"),
        format!("--on-active={}ms", request.duration_ms),
        "--timer-property=AccuracySec=1s".to_string(),
        "--timer-property=RandomizedDelaySec=0".to_string(),
        "--collect".to_string(),
        "--quiet".to_string(),
    ]
    .into_iter()
    .map(OsString::from)
    .chain(command_tail(request, binary_path))
    .collect()
}

fn command_tail(request: &BreakExpiryRequest, binary_path: &Path) -> Vec<OsString> {
    vec![
        binary_path.as_os_str().to_owned(),
        OsString::from("sync"),
        OsString::from("--config"),
        request.config_path.as_os_str().to_owned(),
    ]
}

fn expiry_unit_name(request: &BreakExpiryRequest) -> String {
    format!(
        "focus-break-{}-{}-{}",
        request.state_key,
        request.expires_at.timestamp_millis(),
        process::id()
    )
}

fn run_break_expiry_command(command: BreakExpiryCommand) -> Result<()> {
    let status = Command::new(&command.program)
        .args(&command.args)
        .status()
        .with_context(|| expiry_start_error(&command))?;
    if status.success() {
        return Ok(());
    }
    anyhow::bail!(
        "systemd-run '{:?}' exited with {status}, expected scheduled Break expiry",
        command.args
    )
}

fn expiry_start_error(command: &BreakExpiryCommand) -> String {
    format!(
        "systemd-run '{:?}' failed to start, expected transient Break timer",
        command.args
    )
}

fn current_binary_path() -> Result<PathBuf> {
    env::current_exe()
        .context("current binary path is unavailable, expected installed focus binary")
}

fn write_unit(name: &str, content: &str) -> Result<()> {
    let path = Path::new(SYSTEMD_UNIT_DIR).join(name);
    fs::write(&path, content).with_context(|| {
        format!(
            "unit '{}' cannot be written, expected sudo/root access",
            path.display()
        )
    })
}

fn remove_unit(name: &str) -> Result<()> {
    let path = Path::new(SYSTEMD_UNIT_DIR).join(name);
    if path.exists() {
        fs::remove_file(&path).with_context(|| {
            format!(
                "unit '{}' cannot be removed, expected sudo/root access",
                path.display()
            )
        })?;
    }
    Ok(())
}

fn run_systemctl(args: &[&str]) -> Result<()> {
    let status = Command::new("systemctl")
        .args(args)
        .status()
        .with_context(|| format!("systemctl '{args:?}' failed to start, expected systemd host"))?;
    if !status.success() {
        anyhow::bail!("systemctl '{args:?}' exited with {status}, expected success");
    }
    Ok(())
}
