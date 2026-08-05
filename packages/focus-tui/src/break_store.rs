use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{de::Error as _, Deserialize, Serialize};

use crate::{breaks::BreakExpirations, domain::normalize_domain};

const BREAK_RUNTIME_DIR: &str = "/run/focus";
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const LOCK_EXCLUSIVE: i32 = 2;
const LOCK_RELEASE: i32 = 8;

#[derive(Debug, Clone)]
pub(crate) struct BreakStore {
    state_path: PathBuf,
    lock_path: PathBuf,
    key: String,
}

#[derive(Debug, Default)]
pub(crate) struct LoadedBreaks {
    pub expirations: BreakExpirations,
    pub warning: Option<String>,
    pub needs_repair: bool,
}

pub(crate) struct BreakStoreLock {
    lock_file: File,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct StoredBreaks {
    breaks: BTreeMap<String, DateTime<Utc>>,
}

impl BreakStore {
    pub(crate) fn for_config(config_path: &Path) -> Result<Self> {
        let canonical = fs::canonicalize(config_path).with_context(|| {
            format!(
                "config '{}' cannot be canonicalized, expected existing path",
                config_path.display()
            )
        })?;
        let key = format!("{:016x}", fnv1a(canonical.to_string_lossy().as_bytes()));
        Ok(Self::at(runtime_state_path(&key)).with_key(key))
    }

    pub(crate) fn at(state_path: PathBuf) -> Self {
        let lock_path = state_path.with_extension("lock");
        Self {
            state_path,
            lock_path,
            key: "test".to_string(),
        }
    }

    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn state_path(&self) -> &Path {
        &self.state_path
    }

    pub(crate) fn acquire_exclusive(&self) -> Result<BreakStoreLock> {
        ensure_parent(&self.lock_path)?;
        let lock_file = open_lock_file(&self.lock_path)?;
        lock_exclusive(&lock_file, &self.lock_path)?;
        Ok(BreakStoreLock { lock_file })
    }

    pub(crate) fn load(&self) -> LoadedBreaks {
        match fs::read_to_string(&self.state_path) {
            Ok(content) => self.parse(&content),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => LoadedBreaks::default(),
            Err(error) => self.invalid_state_warning(error.to_string()),
        }
    }

    pub(crate) fn save(&self, expirations: &BreakExpirations) -> Result<()> {
        ensure_parent(&self.state_path)?;
        let stored = StoredBreaks {
            breaks: expirations.clone(),
        };
        let content = serde_json::to_string_pretty(&stored)
            .context("Break state cannot serialize, expected JSON-safe domains and UTC expiries")?;
        write_atomic(&self.state_path, format!("{content}\n").as_bytes())
    }

    fn with_key(mut self, key: String) -> Self {
        self.key = key;
        self
    }

    fn parse(&self, content: &str) -> LoadedBreaks {
        let parsed = serde_json::from_str::<StoredBreaks>(content);
        match parsed.and_then(validate_stored_breaks) {
            Ok(stored) => LoadedBreaks {
                expirations: stored.breaks,
                ..LoadedBreaks::default()
            },
            Err(error) => self.invalid_state_warning(error.to_string()),
        }
    }

    fn invalid_state_warning(&self, cause: String) -> LoadedBreaks {
        LoadedBreaks {
            warning: Some(format!(
                "Break state '{}' is invalid ({cause}), expected JSON object with normalized domain-to-UTC expiry entries; scheduled blocking restored",
                self.state_path().display()
            )),
            needs_repair: true,
            ..LoadedBreaks::default()
        }
    }
}

impl Drop for BreakStoreLock {
    fn drop(&mut self) {
        let _ = unlock_file(&self.lock_file);
    }
}

fn runtime_state_path(key: &str) -> PathBuf {
    Path::new(BREAK_RUNTIME_DIR).join(format!("breaks-{key}.json"))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn validate_stored_breaks(stored: StoredBreaks) -> serde_json::Result<StoredBreaks> {
    for domain in stored.breaks.keys() {
        let normalized = normalize_domain(domain).map_err(serde_json::Error::custom)?;
        if normalized != *domain {
            return Err(serde_json::Error::custom(format!(
                "domain '{domain}' is invalid, expected normalized hostname '{normalized}'"
            )));
        }
    }
    Ok(stored)
}

fn ensure_parent(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    fs::create_dir_all(parent).with_context(|| {
        format!(
            "Break state dir '{}' cannot be created, expected writable runtime directory",
            parent.display()
        )
    })
}

fn open_lock_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).read(true).write(true);
    set_file_mode(&mut options, 0o644);
    options.open(path).with_context(|| {
        format!(
            "Break lock '{}' cannot be opened, expected writable lock file",
            path.display()
        )
    })
}

fn lock_exclusive(file: &File, path: &Path) -> Result<()> {
    let status = unsafe { flock(file.as_raw_fd(), LOCK_EXCLUSIVE) };
    if status == 0 {
        return Ok(());
    }
    Err(std::io::Error::last_os_error()).with_context(|| {
        format!(
            "Break lock '{}' cannot be acquired, expected exclusive file lock",
            path.display()
        )
    })
}

fn unlock_file(file: &File) -> std::io::Result<()> {
    let status = unsafe { flock(file.as_raw_fd(), LOCK_RELEASE) };
    if status == 0 {
        return Ok(());
    }
    Err(std::io::Error::last_os_error())
}

fn write_atomic(path: &Path, content: &[u8]) -> Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = open_state_file(&temporary)?;
    file.write_all(content)
        .with_context(|| state_write_error(path))?;
    file.sync_all().with_context(|| state_write_error(path))?;
    fs::rename(&temporary, path).with_context(|| state_write_error(path))
}

fn open_state_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    set_file_mode(&mut options, 0o644);
    options.open(path).with_context(|| state_write_error(path))
}

fn state_write_error(path: &Path) -> String {
    format!(
        "Break state '{}' cannot be written, expected writable runtime path",
        path.display()
    )
}

#[cfg(target_family = "unix")]
fn set_file_mode(options: &mut OpenOptions, mode: u32) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(mode);
}

#[cfg(not(target_family = "unix"))]
fn set_file_mode(_options: &mut OpenOptions, _mode: u32) {}

#[cfg(target_family = "unix")]
extern "C" {
    fn flock(file_descriptor: i32, operation: i32) -> i32;
}

#[cfg(not(target_family = "unix"))]
unsafe fn flock(_file_descriptor: i32, _operation: i32) -> i32 {
    0
}
