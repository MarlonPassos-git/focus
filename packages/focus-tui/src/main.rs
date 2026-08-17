use std::{path::PathBuf, process::ExitCode, thread};

use anyhow::Result;
use chrono::Utc;
use clap::Parser;
use focus::{
    break_command,
    cli::{
        Cli, Command, ConfigArg, DomainCommand, ProfileCommand, ScheduleCommand, SystemdCommand,
    },
    config, model, sync, systemd, tui,
};
#[cfg(feature = "chromium")]
use focus::{chromium_server, model::FocusConfig};

fn main() -> ExitCode {
    match run_focus_command(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run_focus_command(cli: Cli) -> Result<()> {
    if cli.command.is_none() && cli.time.is_some() {
        return run_legacy_session(cli);
    }

    let global_config = cli.config.clone();
    let fallback = ConfigArg {
        config: global_config.clone(),
    };
    match cli.command.unwrap_or(Command::Tui(fallback)) {
        Command::Init(args) => run_init(config_arg(args.config, &global_config), args.force),
        Command::Tui(args) => tui::run(config::resolve_config_path(config_arg(
            args.config,
            &global_config,
        ))?),
        Command::Sync(args) => print_sync(sync::sync_now(config::resolve_config_path(
            config_arg(args.config, &global_config),
        )?)),
        Command::Status(args) => print_status(config::resolve_config_path(config_arg(
            args.config,
            &global_config,
        ))?),
        Command::Reset(args) => print_sync(sync::reset(config::resolve_config_path(config_arg(
            args.config,
            &global_config,
        ))?)),
        Command::Break(args) => break_command::run(config::resolve_config_path(config_arg(
            args.config,
            &global_config,
        ))?),
        Command::Session(args) => run_profile_session(
            config_arg(args.config, &global_config),
            args.profile,
            args.time,
        ),
        Command::Profile(args) => {
            run_profile_command(config_arg(args.config, &global_config), args.command)
        }
        Command::Domain(args) => {
            run_domain_command(config_arg(args.config, &global_config), args.command)
        }
        Command::Schedule(args) => {
            run_schedule_command(config_arg(args.config, &global_config), args.command)
        }
        Command::Systemd(args) => {
            run_systemd_command(config_arg(args.config, &global_config), args.command)
        }
        #[cfg(feature = "chromium")]
        Command::Serve(args) => run_chromium_server(config_arg(args.config, &global_config)),
    }
}

fn config_arg(local: Option<PathBuf>, global: &Option<PathBuf>) -> Option<PathBuf> {
    local.or_else(|| global.clone())
}

fn run_legacy_session(cli: Cli) -> Result<()> {
    let profile = cli.task.unwrap_or_else(|| "work".to_string());
    let time = cli.time.expect("time checked above");
    run_profile_session(cli.config, profile, time)
}

fn run_init(config_path: Option<PathBuf>, force: bool) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    config::init_config(&path, force)?;
    println!("created config: {}", path.display());
    Ok(())
}

fn print_sync(result: Result<sync::SyncReport>) -> Result<()> {
    let report = result?;
    print_warnings(&report.warnings);
    println!("profiles: {}", report.profile_names.join(", "));
    println!("domains: {}", report.domains.join(", "));
    println!("hosts: {}", report.hosts_path.display());
    #[cfg(feature = "chromium")]
    println!("chromium policy: {}", report.chromium_policy_path.display());
    println!("changed: {}", report.changed);
    Ok(())
}

#[cfg(feature = "chromium")]
fn run_chromium_server(config_path: Option<PathBuf>) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    let config = config::load_config(path)?;
    run_configured_chromium_server(&config)
}

#[cfg(feature = "chromium")]
fn run_configured_chromium_server(config: &FocusConfig) -> Result<()> {
    chromium_server::run_blocked_page_server(&config.chromium_blocked_page_bind)
}

fn print_status(config_path: PathBuf) -> Result<()> {
    let now = Utc::now();
    let report = sync::status_at(config_path, now)?;
    print_warnings(&report.warnings);
    println!("timezone: {}", report.timezone);
    println!("active profiles: {}", report.profile_names.join(", "));
    println!("active domains: {}", report.domains.join(", "));
    for line in break_command::format_status_breaks(&report.active_breaks, now, &report.timezone)? {
        println!("{line}");
    }
    Ok(())
}

fn print_warnings(warnings: &[String]) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}

fn run_profile_session(config_path: Option<PathBuf>, profile: String, time: String) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    let duration = sync::parse_duration(&time)?;
    let blocked_until = Utc::now() + duration;
    let report = sync::start_profile_session(&path, &profile, blocked_until)?;
    println!("blocked {} for {}", report.domains.join(", "), time);
    thread::sleep(duration);
    print_sync(sync::reset(path))
}

fn run_profile_command(config_path: Option<PathBuf>, command: ProfileCommand) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    let mut cfg = config::load_or_default(&path)?;
    match command {
        ProfileCommand::List => print_profiles(&cfg),
        ProfileCommand::Add { name } => cfg.add_profile(&name)?,
        ProfileCommand::Remove { name } => cfg.remove_profile(&name)?,
        ProfileCommand::Enable { name } => cfg.set_profile_enabled(&name, true)?,
        ProfileCommand::Disable { name } => cfg.set_profile_enabled(&name, false)?,
    }
    config::save_config(&path, &cfg)
}

fn print_profiles(cfg: &model::FocusConfig) {
    for (name, profile) in &cfg.profiles {
        println!(
            "{name}: enabled={} domains={}",
            profile.enabled,
            profile.domains.len()
        );
    }
}

fn run_domain_command(config_path: Option<PathBuf>, command: DomainCommand) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    let mut cfg = config::load_or_default(&path)?;
    match command {
        DomainCommand::List { profile } => print_domains(&cfg, &profile)?,
        DomainCommand::Add { profile, domain } => cfg.add_domain(&profile, &domain)?,
        DomainCommand::Remove { profile, domain } => cfg.remove_domain(&profile, &domain)?,
    }
    config::save_config(&path, &cfg)
}

fn print_domains(cfg: &model::FocusConfig, profile: &str) -> Result<()> {
    for domain in cfg.profile(profile)?.domains.iter() {
        println!("{domain}");
    }
    Ok(())
}

fn run_schedule_command(config_path: Option<PathBuf>, command: ScheduleCommand) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    let mut cfg = config::load_or_default(&path)?;
    match command {
        ScheduleCommand::List { profile } => print_schedules(&cfg, &profile)?,
        ScheduleCommand::Add {
            profile,
            days,
            start,
            end,
        } => cfg.add_schedule(&profile, days, start, end)?,
        ScheduleCommand::Remove { profile, index } => cfg.remove_schedule(&profile, index)?,
    }
    config::save_config(&path, &cfg)
}

fn print_schedules(cfg: &model::FocusConfig, profile: &str) -> Result<()> {
    for (index, schedule) in cfg.profile(profile)?.schedules.iter().enumerate() {
        println!(
            "{index}: {} {}-{}",
            schedule.days.join(","),
            schedule.start,
            schedule.end
        );
    }
    Ok(())
}

fn run_systemd_command(config_path: Option<PathBuf>, command: SystemdCommand) -> Result<()> {
    let path = config::resolve_config_path(config_path)?;
    match command {
        SystemdCommand::Print => systemd::print_units(&path),
        SystemdCommand::Install => systemd::install_units(&path),
        SystemdCommand::Uninstall => systemd::uninstall_units(),
    }
}
