use std::path::Path;

use anyhow::{bail, Result};

pub const SUDO_NOTICE: &str = "no sudo: save/sync need admin";

/// Return the compact TUI notice when any managed path needs admin access.
///
/// # Example
/// ```
/// # use std::path::Path;
/// # use focus::privilege::{sudo_notice_for_paths, SUDO_NOTICE};
/// let paths = [Path::new("/etc/focus/config.toml"), Path::new("/etc/hosts")];
/// assert_eq!(sudo_notice_for_paths(&paths, 1000), Some(SUDO_NOTICE));
/// ```
pub fn sudo_notice_for_paths(paths: &[&Path], effective_uid: u32) -> Option<&'static str> {
    if effective_uid == 0 {
        return None;
    }
    if paths.iter().any(|path| path.starts_with("/etc")) {
        return Some(SUDO_NOTICE);
    }
    None
}

pub(crate) fn require_break_root(effective_uid: u32) -> Result<()> {
    if effective_uid != 0 {
        bail!(
            "effective uid '{effective_uid}' cannot start Break, expected root; run 'sudo focus break'"
        );
    }
    Ok(())
}

/// Return the Unix effective user id used for admin detection.
///
/// # Example
/// ```
/// let _uid = focus::privilege::current_effective_uid();
/// ```
#[cfg(target_family = "unix")]
pub fn current_effective_uid() -> u32 {
    // libc owns the effective uid lookup; this declaration matches geteuid(2).
    unsafe { geteuid() }
}

#[cfg(target_family = "unix")]
extern "C" {
    fn geteuid() -> u32;
}

/// Return a non-admin uid on unsupported platforms.
///
/// # Example
/// ```
/// let _uid = focus::privilege::current_effective_uid();
/// ```
#[cfg(not(target_family = "unix"))]
pub fn current_effective_uid() -> u32 {
    1
}
