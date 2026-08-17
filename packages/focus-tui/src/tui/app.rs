use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::{config, model::FocusConfig, privilege, sync};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Dashboard,
    Profiles,
    Domains,
    Schedules,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    AddProfile(String),
    AddDomain(String),
    AddSchedule(String),
}

pub struct FocusApp {
    pub config_path: PathBuf,
    pub config: FocusConfig,
    pub screen: Screen,
    pub input_mode: InputMode,
    pub profile_cursor: usize,
    pub item_cursor: usize,
    pub message: String,
    pub sudo_notice: Option<&'static str>,
}

impl FocusApp {
    pub fn load(config_path: PathBuf) -> Result<Self> {
        let config = config::load_or_default(&config_path)?;
        let sudo_notice = config_sudo_notice(&config_path, &config);
        Ok(Self {
            config_path,
            config,
            screen: Screen::Dashboard,
            input_mode: InputMode::Normal,
            profile_cursor: 0,
            item_cursor: 0,
            message: "tab: view  j/k: move  a: add  d: delete  space: toggle  s: sync  q: quit"
                .into(),
            sudo_notice,
        })
    }

    pub fn profile_names(&self) -> Vec<String> {
        self.config.profiles.keys().cloned().collect()
    }

    pub fn selected_profile_name(&self) -> Option<String> {
        self.profile_names().get(self.profile_cursor).cloned()
    }

    pub fn selected_domains(&self) -> Vec<String> {
        self.selected_profile()
            .map(|profile| profile.domains.clone())
            .unwrap_or_default()
    }

    pub fn selected_schedules(&self) -> Vec<String> {
        self.selected_profile()
            .map(render_schedule_lines)
            .unwrap_or_default()
    }

    pub fn next_screen(&mut self) {
        self.screen = match self.screen {
            Screen::Dashboard => Screen::Profiles,
            Screen::Profiles => Screen::Domains,
            Screen::Domains => Screen::Schedules,
            Screen::Schedules => Screen::Dashboard,
        };
        self.item_cursor = 0;
    }

    pub fn previous_screen(&mut self) {
        self.screen = match self.screen {
            Screen::Dashboard => Screen::Schedules,
            Screen::Profiles => Screen::Dashboard,
            Screen::Domains => Screen::Profiles,
            Screen::Schedules => Screen::Domains,
        };
        self.item_cursor = 0;
    }

    pub fn move_down(&mut self) {
        if matches!(self.screen, Screen::Profiles | Screen::Dashboard) {
            self.profile_cursor = next_index(self.profile_cursor, self.profile_names().len());
            return;
        }
        self.item_cursor = next_index(self.item_cursor, self.item_count());
    }

    pub fn move_up(&mut self) {
        if matches!(self.screen, Screen::Profiles | Screen::Dashboard) {
            self.profile_cursor = previous_index(self.profile_cursor, self.profile_names().len());
            return;
        }
        self.item_cursor = previous_index(self.item_cursor, self.item_count());
    }

    pub fn start_add(&mut self) {
        self.input_mode = match self.screen {
            Screen::Profiles => InputMode::AddProfile(String::new()),
            Screen::Domains => InputMode::AddDomain(String::new()),
            Screen::Schedules => InputMode::AddSchedule(String::new()),
            Screen::Dashboard => InputMode::Normal,
        };
        self.message = input_hint(&self.input_mode).to_string();
    }

    pub fn push_input_char(&mut self, ch: char) {
        match &mut self.input_mode {
            InputMode::AddProfile(value)
            | InputMode::AddDomain(value)
            | InputMode::AddSchedule(value) => value.push(ch),
            InputMode::Normal => {}
        }
    }

    pub fn pop_input_char(&mut self) {
        match &mut self.input_mode {
            InputMode::AddProfile(value)
            | InputMode::AddDomain(value)
            | InputMode::AddSchedule(value) => {
                value.pop();
            }
            InputMode::Normal => {}
        }
    }

    pub fn cancel_input(&mut self) {
        self.input_mode = InputMode::Normal;
        self.message = "input cancelled".to_string();
    }

    pub fn submit_input(&mut self) -> Result<()> {
        match std::mem::replace(&mut self.input_mode, InputMode::Normal) {
            InputMode::AddProfile(value) => self.config.add_profile(&value)?,
            InputMode::AddDomain(value) => self.add_domain_to_selected(&value)?,
            InputMode::AddSchedule(value) => self.add_schedule_to_selected(&value)?,
            InputMode::Normal => {}
        }
        self.save_with_message("saved")
    }

    pub fn toggle_selected_profile(&mut self) -> Result<()> {
        let name = self.require_selected_profile()?;
        let enabled = !self.config.profile(&name)?.enabled;
        self.config.set_profile_enabled(&name, enabled)?;
        self.save_with_message("profile toggled")
    }

    pub fn delete_selected(&mut self) -> Result<()> {
        match self.screen {
            Screen::Profiles => self.delete_selected_profile()?,
            Screen::Domains => self.delete_selected_domain()?,
            Screen::Schedules => self.delete_selected_schedule()?,
            Screen::Dashboard => self.message = "nothing to delete on dashboard".to_string(),
        }
        self.save_with_message("deleted")
    }

    pub fn sync_now(&mut self) -> Result<()> {
        let report = sync::sync_now(self.config_path.clone())?;
        self.message = format!(
            "sync: {} domains changed={}",
            report.domains.len(),
            report.changed
        );
        Ok(())
    }

    pub fn reload(&mut self) -> Result<()> {
        self.config = config::load_or_default(&self.config_path)?;
        self.message = "config reloaded".to_string();
        Ok(())
    }

    pub fn show_dashboard(&mut self) {
        self.screen = Screen::Dashboard;
    }

    pub fn show_profiles(&mut self) {
        self.screen = Screen::Profiles;
    }

    pub fn show_domains(&mut self) {
        self.screen = Screen::Domains;
    }

    pub fn show_schedules(&mut self) {
        self.screen = Screen::Schedules;
    }

    fn selected_profile(&self) -> Option<&crate::model::Profile> {
        self.selected_profile_name()
            .and_then(|name| self.config.profiles.get(&name))
    }

    fn require_selected_profile(&self) -> Result<String> {
        self.selected_profile_name()
            .ok_or_else(|| anyhow::anyhow!("profile selection is empty, expected existing profile"))
    }

    fn add_domain_to_selected(&mut self, domain: &str) -> Result<()> {
        let profile = self.require_selected_profile()?;
        self.config.add_domain(&profile, domain)
    }

    fn add_schedule_to_selected(&mut self, value: &str) -> Result<()> {
        let profile = self.require_selected_profile()?;
        let (days, start, end) = parse_schedule_input(value)?;
        self.config.add_schedule(&profile, days, start, end)
    }

    fn delete_selected_profile(&mut self) -> Result<()> {
        let name = self.require_selected_profile()?;
        self.config.remove_profile(&name)?;
        self.profile_cursor = previous_index(self.profile_cursor, self.profile_names().len());
        Ok(())
    }

    fn delete_selected_domain(&mut self) -> Result<()> {
        let profile = self.require_selected_profile()?;
        let domain = self.selected_domains().get(self.item_cursor).cloned();
        self.config
            .remove_domain(&profile, &required_item(domain, "domain")?)
    }

    fn delete_selected_schedule(&mut self) -> Result<()> {
        let profile = self.require_selected_profile()?;
        self.config.remove_schedule(&profile, self.item_cursor)
    }

    fn save_with_message(&mut self, message: &str) -> Result<()> {
        config::save_config(&self.config_path, &self.config)?;
        self.message = message.to_string();
        Ok(())
    }

    fn item_count(&self) -> usize {
        match self.screen {
            Screen::Domains => self.selected_domains().len(),
            Screen::Schedules => self.selected_schedules().len(),
            _ => self.profile_names().len(),
        }
    }
}

fn config_sudo_notice(config_path: &Path, config: &FocusConfig) -> Option<&'static str> {
    #[cfg(not(feature = "chromium"))]
    let paths = [config_path, Path::new(&config.hosts_path)];
    #[cfg(feature = "chromium")]
    let paths = [
        config_path,
        Path::new(&config.hosts_path),
        Path::new(&config.chromium_policy_path),
    ];
    privilege::sudo_notice_for_paths(&paths, privilege::current_effective_uid())
}

pub fn current_input(input_mode: &InputMode) -> &str {
    match input_mode {
        InputMode::AddProfile(value)
        | InputMode::AddDomain(value)
        | InputMode::AddSchedule(value) => value,
        InputMode::Normal => "",
    }
}

fn parse_schedule_input(value: &str) -> Result<(String, String, String)> {
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 3 {
        bail!("schedule '{value}' is invalid, expected '<days> <start> <end>'");
    }
    Ok((
        parts[0].to_string(),
        parts[1].to_string(),
        parts[2].to_string(),
    ))
}

fn render_schedule_lines(profile: &crate::model::Profile) -> Vec<String> {
    profile
        .schedules
        .iter()
        .map(|item| format!("{} {}-{}", item.days.join(","), item.start, item.end))
        .collect()
}

fn required_item(value: Option<String>, label: &str) -> Result<String> {
    value.ok_or_else(|| anyhow::anyhow!("{label} selection is empty, expected existing item"))
}

fn input_hint(input_mode: &InputMode) -> &str {
    match input_mode {
        InputMode::AddProfile(_) => "new profile name",
        InputMode::AddDomain(_) => "new domain or URL",
        InputMode::AddSchedule(_) => "days start end, e.g. Mon..Fri 09:00 12:00",
        InputMode::Normal => "",
    }
}

fn next_index(current: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (current + 1).min(len - 1)
}

fn previous_index(current: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    current.saturating_sub(1).min(len - 1)
}
