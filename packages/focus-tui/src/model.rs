use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::domain::normalize_domain;

pub const DEFAULT_TIMEZONE: &str = "America/Sao_Paulo";
pub const DEFAULT_HOSTS_PATH: &str = "/etc/hosts";
#[cfg(feature = "chromium")]
pub const DEFAULT_CHROMIUM_POLICY_PATH: &str = "/etc/chromium/policies/managed/focus.json";
#[cfg(feature = "chromium")]
pub const DEFAULT_CHROMIUM_BLOCKED_PAGE_BIND: &str = "127.0.0.1:47891";
pub const DEFAULT_BREAK_DURATION_MS: u64 = 300_000;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct FocusConfig {
    pub timezone: String,
    pub hosts_path: String,
    #[cfg(feature = "chromium")]
    #[serde(default = "default_chromium_policy_path")]
    pub chromium_policy_path: String,
    #[cfg(feature = "chromium")]
    #[serde(default = "default_chromium_blocked_page_bind")]
    pub chromium_blocked_page_bind: String,
    #[serde(default = "default_break_duration_ms")]
    pub break_duration_ms: u64,
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Profile {
    pub enabled: bool,
    pub description: String,
    pub domains: Vec<String>,
    pub schedules: Vec<Schedule>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Schedule {
    pub days: Vec<String>,
    pub start: String,
    pub end: String,
}

impl Default for FocusConfig {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert("work".to_string(), Profile::workday_default());
        Self {
            timezone: DEFAULT_TIMEZONE.to_string(),
            hosts_path: DEFAULT_HOSTS_PATH.to_string(),
            #[cfg(feature = "chromium")]
            chromium_policy_path: default_chromium_policy_path(),
            #[cfg(feature = "chromium")]
            chromium_blocked_page_bind: default_chromium_blocked_page_bind(),
            break_duration_ms: default_break_duration_ms(),
            profiles,
        }
    }
}

#[cfg(feature = "chromium")]
fn default_chromium_policy_path() -> String {
    DEFAULT_CHROMIUM_POLICY_PATH.to_string()
}

#[cfg(feature = "chromium")]
fn default_chromium_blocked_page_bind() -> String {
    DEFAULT_CHROMIUM_BLOCKED_PAGE_BIND.to_string()
}

fn default_break_duration_ms() -> u64 {
    DEFAULT_BREAK_DURATION_MS
}

impl Profile {
    /// Create an empty profile enabled by default.
    ///
    /// # Example
    /// ```
    /// # use focus::model::Profile;
    /// assert!(Profile::new("work").enabled);
    /// ```
    pub fn new(description: &str) -> Self {
        Self {
            enabled: true,
            description: description.to_string(),
            domains: Vec::new(),
            schedules: Vec::new(),
        }
    }

    fn workday_default() -> Self {
        Self {
            enabled: true,
            description: "Workday focus block".to_string(),
            domains: default_domains(),
            schedules: default_workday_schedules(),
        }
    }
}

impl Schedule {
    /// Create a weekly schedule from normalized day labels and HH:MM times.
    ///
    /// # Example
    /// ```
    /// # use focus::model::Schedule;
    /// let schedule = Schedule::new(vec!["Mon".into()], "09:00", "12:00");
    /// assert_eq!(schedule.start, "09:00");
    /// ```
    pub fn new(days: Vec<String>, start: &str, end: &str) -> Self {
        Self {
            days,
            start: start.to_string(),
            end: end.to_string(),
        }
    }
}

impl FocusConfig {
    /// Return an existing profile or a validation error.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let config = FocusConfig::default();
    /// assert!(config.profile("work").is_ok());
    /// ```
    pub fn profile(&self, name: &str) -> Result<&Profile> {
        let key = normalize_profile_name(name)?;
        self.profiles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("profile '{key}' is missing, expected existing profile"))
    }

    /// Add a new profile to the config.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.add_profile("study").unwrap();
    /// assert!(config.profile("study").is_ok());
    /// ```
    pub fn add_profile(&mut self, name: &str) -> Result<()> {
        let key = normalize_profile_name(name)?;
        if self.profiles.contains_key(&key) {
            bail!("profile '{key}' already exists, expected new profile name");
        }
        self.profiles.insert(key.clone(), Profile::new(&key));
        Ok(())
    }

    /// Remove an existing profile.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.remove_profile("work").unwrap();
    /// assert!(config.profile("work").is_err());
    /// ```
    pub fn remove_profile(&mut self, name: &str) -> Result<()> {
        let key = normalize_profile_name(name)?;
        if self.profiles.remove(&key).is_none() {
            bail!("profile '{key}' is missing, expected existing profile");
        }
        Ok(())
    }

    /// Enable or disable an existing profile.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.set_profile_enabled("work", false).unwrap();
    /// assert!(!config.profile("work").unwrap().enabled);
    /// ```
    pub fn set_profile_enabled(&mut self, name: &str, enabled: bool) -> Result<()> {
        self.profile_mut(name)?.enabled = enabled;
        Ok(())
    }

    /// Add a domain to a profile after normalization.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.add_domain("work", "https://reddit.com/r/rust").unwrap();
    /// assert!(config.profile("work").unwrap().domains.contains(&"reddit.com".into()));
    /// ```
    pub fn add_domain(&mut self, profile: &str, domain: &str) -> Result<()> {
        let normalized = normalize_domain(domain)?;
        let profile = self.profile_mut(profile)?;
        if !profile.domains.contains(&normalized) {
            profile.domains.push(normalized);
            profile.domains.sort();
        }
        Ok(())
    }

    /// Remove a domain from a profile.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.remove_domain("work", "youtube.com").unwrap();
    /// assert!(!config.profile("work").unwrap().domains.contains(&"youtube.com".into()));
    /// ```
    pub fn remove_domain(&mut self, profile: &str, domain: &str) -> Result<()> {
        let normalized = normalize_domain(domain)?;
        let profile = self.profile_mut(profile)?;
        let before = profile.domains.len();
        profile.domains.retain(|item| item != &normalized);
        ensure_removed(before, profile.domains.len(), &normalized)
    }

    /// Add a schedule from CLI/TUI input.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.add_schedule("work", "Sat", "10:00", "11:00").unwrap();
    /// ```
    pub fn add_schedule(
        &mut self,
        profile: &str,
        days: impl Into<String>,
        start: impl Into<String>,
        end: impl Into<String>,
    ) -> Result<()> {
        let days = days.into();
        let start = start.into();
        let end = end.into();
        let normalized_days = normalize_schedule_days(&days)?;
        validate_time_shape(&start)?;
        validate_time_shape(&end)?;
        self.profile_mut(profile)?
            .schedules
            .push(Schedule::new(normalized_days, &start, &end));
        Ok(())
    }

    /// Remove a schedule by zero-based index.
    ///
    /// # Example
    /// ```
    /// # use focus::model::FocusConfig;
    /// let mut config = FocusConfig::default();
    /// config.remove_schedule("work", 0).unwrap();
    /// ```
    pub fn remove_schedule(&mut self, profile: &str, index: usize) -> Result<()> {
        let profile = self.profile_mut(profile)?;
        if index >= profile.schedules.len() {
            bail!("schedule index '{index}' is invalid, expected existing schedule index");
        }
        profile.schedules.remove(index);
        Ok(())
    }

    fn profile_mut(&mut self, name: &str) -> Result<&mut Profile> {
        let key = normalize_profile_name(name)?;
        self.profiles
            .get_mut(&key)
            .ok_or_else(|| anyhow::anyhow!("profile '{key}' is missing, expected existing profile"))
    }
}

fn default_domains() -> Vec<String> {
    ["youtube.com", "reddit.com", "x.com", "instagram.com"]
        .iter()
        .map(|domain| domain.to_string())
        .collect()
}

fn default_workday_schedules() -> Vec<Schedule> {
    vec![
        Schedule::new(workdays(), "09:00", "12:00"),
        Schedule::new(workdays(), "13:00", "18:00"),
    ]
}

fn workdays() -> Vec<String> {
    ["Mon", "Tue", "Wed", "Thu", "Fri"]
        .iter()
        .map(|day| day.to_string())
        .collect()
}

fn normalize_profile_name(name: &str) -> Result<String> {
    let normalized = name.trim().to_ascii_lowercase().replace(' ', "-");
    if normalized.is_empty() {
        bail!("profile name '{name}' is invalid, expected non-empty name");
    }
    if !normalized
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        bail!("profile name '{name}' is invalid, expected letters, digits, '-' or '_'");
    }
    Ok(normalized)
}

fn normalize_schedule_days(days: &str) -> Result<Vec<String>> {
    let values: Vec<String> = days
        .split(',')
        .map(str::trim)
        .filter(|day| !day.is_empty())
        .map(str::to_string)
        .collect();
    if values.is_empty() {
        bail!("schedule days '{days}' is invalid, expected comma list like Mon,Tue or Mon..Fri");
    }
    Ok(values)
}

fn validate_time_shape(value: &str) -> Result<()> {
    let valid = value.len() == 5 && value.as_bytes()[2] == b':';
    if !valid {
        bail!("time '{value}' is invalid, expected HH:MM");
    }
    Ok(())
}

fn ensure_removed(before: usize, after: usize, domain: &str) -> Result<()> {
    if before == after {
        bail!("domain '{domain}' is missing, expected existing profile domain");
    }
    Ok(())
}
