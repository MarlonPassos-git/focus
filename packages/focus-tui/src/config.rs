use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use crate::model::FocusConfig;

pub const DEFAULT_CONFIG_PATH: &str = "/etc/focus/config.toml";

/// Resolve the config path from CLI, env, or system default.
///
/// # Example
/// ```
/// # use std::path::PathBuf;
/// # use focus::config::resolve_config_path;
/// assert_eq!(resolve_config_path(Some(PathBuf::from("focus.toml"))).unwrap(), PathBuf::from("focus.toml"));
/// ```
pub fn resolve_config_path(cli_path: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = cli_path {
        return Ok(path);
    }
    if let Ok(path) = env::var("FOCUS_CONFIG") {
        return Ok(PathBuf::from(path));
    }
    Ok(PathBuf::from(DEFAULT_CONFIG_PATH))
}

/// Load a Focus TOML config from disk.
///
/// # Example
/// ```no_run
/// # use focus::config::load_config;
/// let config = load_config("/etc/focus/config.toml").unwrap();
/// assert_eq!(config.timezone, "America/Sao_Paulo");
/// ```
pub fn load_config(path: impl AsRef<Path>) -> Result<FocusConfig> {
    let path = path.as_ref();
    let content = fs::read_to_string(path)
        .with_context(|| format!("config '{}' is missing, expected TOML file", path.display()))?;
    toml::from_str(&content).with_context(|| {
        format!(
            "config '{}' is invalid, expected Focus TOML shape",
            path.display()
        )
    })
}

/// Load config when present, otherwise return the default config.
///
/// # Example
/// ```
/// # use tempfile::tempdir;
/// # use focus::config::load_or_default;
/// let dir = tempdir().unwrap();
/// let config = load_or_default(dir.path().join("missing.toml")).unwrap();
/// assert!(config.profiles.contains_key("work"));
/// ```
pub fn load_or_default(path: impl AsRef<Path>) -> Result<FocusConfig> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(FocusConfig::default());
    }
    load_config(path)
}

/// Save Focus config as pretty TOML.
///
/// # Example
/// ```
/// # use tempfile::tempdir;
/// # use focus::{config::save_config, model::FocusConfig};
/// let dir = tempdir().unwrap();
/// save_config(dir.path().join("config.toml"), &FocusConfig::default()).unwrap();
/// ```
pub fn save_config(path: impl AsRef<Path>, config: &FocusConfig) -> Result<()> {
    let path = path.as_ref();
    ensure_parent_dir(path)?;
    let content = toml::to_string_pretty(config).with_context(|| {
        format!(
            "config '{}' cannot serialize, expected TOML-safe values",
            path.display()
        )
    })?;
    fs::write(path, content).with_context(|| {
        format!(
            "config '{}' cannot be written, expected writable path",
            path.display()
        )
    })
}

/// Create the default config file.
///
/// # Example
/// ```
/// # use tempfile::tempdir;
/// # use focus::config::init_config;
/// let dir = tempdir().unwrap();
/// init_config(&dir.path().join("config.toml"), false).unwrap();
/// ```
pub fn init_config(path: impl AsRef<Path>, force: bool) -> Result<()> {
    let path = path.as_ref();
    if path.exists() && !force {
        bail!(
            "config '{}' exists, expected --force to overwrite",
            path.display()
        );
    }
    save_config(path, &FocusConfig::default())
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent).with_context(|| {
        format!(
            "config dir '{}' cannot be created, expected writable parent",
            parent.display()
        )
    })
}
