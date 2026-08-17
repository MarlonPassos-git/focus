use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(author, version)]
#[command(about = "focus - scheduled Linux website blocking with profiles")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub time: Option<String>,
    #[arg(long)]
    pub task: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    Init(InitArgs),
    Tui(ConfigArg),
    Sync(ConfigArg),
    Status(ConfigArg),
    Reset(ConfigArg),
    Break(ConfigArg),
    Session(SessionArgs),
    Profile(ProfileArgs),
    Domain(DomainArgs),
    Schedule(ScheduleArgs),
    Systemd(SystemdArgs),
    #[cfg(feature = "chromium")]
    Serve(ConfigArg),
}

#[derive(Args, Debug, Default)]
pub struct ConfigArg {
    #[arg(long)]
    pub config: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub force: bool,
}

#[derive(Args, Debug)]
pub struct SessionArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[arg(long)]
    pub profile: String,
    #[arg(long)]
    pub time: String,
}

#[derive(Args, Debug)]
pub struct ProfileArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: ProfileCommand,
}

#[derive(Subcommand, Debug)]
pub enum ProfileCommand {
    List,
    Add { name: String },
    Remove { name: String },
    Enable { name: String },
    Disable { name: String },
}

#[derive(Args, Debug)]
pub struct DomainArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: DomainCommand,
}

#[derive(Subcommand, Debug)]
pub enum DomainCommand {
    List { profile: String },
    Add { profile: String, domain: String },
    Remove { profile: String, domain: String },
}

#[derive(Args, Debug)]
pub struct ScheduleArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: ScheduleCommand,
}

#[derive(Subcommand, Debug)]
pub enum ScheduleCommand {
    List {
        profile: String,
    },
    Add {
        profile: String,
        #[arg(long)]
        days: String,
        #[arg(long)]
        start: String,
        #[arg(long)]
        end: String,
    },
    Remove {
        profile: String,
        index: usize,
    },
}

#[derive(Args, Debug)]
pub struct SystemdArgs {
    #[arg(long)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: SystemdCommand,
}

#[derive(Subcommand, Debug)]
pub enum SystemdCommand {
    Print,
    Install,
    Uninstall,
}
