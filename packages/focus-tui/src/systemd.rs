use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};

pub const SERVICE_NAME: &str = "focus-sync.service";
pub const TIMER_NAME: &str = "focus-sync.timer";
const SYSTEMD_UNIT_DIR: &str = "/etc/systemd/system";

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

/// Print service and timer units to stdout.
///
/// # Example
/// ```no_run
/// # use focus::systemd::print_units;
/// print_units("/etc/focus/config.toml").unwrap();
/// ```
pub fn print_units(config_path: impl AsRef<Path>) -> Result<()> {
    let binary = current_binary_path()?;
    println!(
        "# {SERVICE_NAME}\n{}",
        render_service_unit(binary, config_path)
    );
    println!("# {TIMER_NAME}\n{}", render_timer_unit());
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
    write_unit(SERVICE_NAME, &render_service_unit(binary, config_path))?;
    write_unit(TIMER_NAME, &render_timer_unit())?;
    run_systemctl(&["daemon-reload"])?;
    run_systemctl(&["enable", "--now", TIMER_NAME])?;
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
    remove_unit(SERVICE_NAME)?;
    remove_unit(TIMER_NAME)?;
    run_systemctl(&["daemon-reload"])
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
