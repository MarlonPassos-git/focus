use std::collections::BTreeSet;

use anyhow::Result;
use chrono_tz::Tz;
use crossterm::event::KeyCode;
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

use crate::breaks::BreakCandidate;

use super::{read_key, FocusTerminal};

pub(crate) struct BreakSelector {
    candidates: Vec<BreakCandidate>,
    cursor: usize,
    selected_domains: BTreeSet<String>,
    filter_query: String,
    filter_active: bool,
    duration: String,
    timezone: Tz,
}

impl BreakSelector {
    pub(crate) fn new(candidates: Vec<BreakCandidate>, duration: String, timezone: Tz) -> Self {
        Self {
            candidates,
            cursor: 0,
            selected_domains: BTreeSet::new(),
            filter_query: String::new(),
            filter_active: false,
            duration,
            timezone,
        }
    }

    pub(crate) fn move_down(&mut self) {
        let candidate_count = self.filtered_candidates().len();
        if candidate_count == 0 {
            return;
        }
        self.cursor = (self.cursor + 1).min(candidate_count - 1);
    }

    pub(crate) fn move_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub(crate) fn toggle_current(&mut self) {
        let Some(domain) = self
            .filtered_candidates()
            .get(self.cursor)
            .map(|candidate| candidate.domain.clone())
        else {
            return;
        };
        if !self.selected_domains.remove(&domain) {
            self.selected_domains.insert(domain);
        }
    }

    fn toggle_filtered(&mut self) {
        let domains = self
            .filtered_candidates()
            .iter()
            .map(|candidate| candidate.domain.clone())
            .collect::<Vec<_>>();
        let all_selected = domains
            .iter()
            .all(|domain| self.selected_domains.contains(domain));
        for domain in domains {
            if all_selected {
                self.selected_domains.remove(&domain);
            } else {
                self.selected_domains.insert(domain);
            }
        }
    }

    pub(crate) fn selected_domains(&self) -> Vec<String> {
        self.selected_domains.iter().cloned().collect()
    }

    fn filtered_candidates(&self) -> Vec<&BreakCandidate> {
        let query = self.filter_query.to_lowercase();
        self.candidates
            .iter()
            .filter(|candidate| candidate.domain.to_lowercase().contains(&query))
            .collect()
    }

    fn start_filter(&mut self) {
        self.filter_active = true;
    }

    fn push_filter_char(&mut self, character: char) {
        self.filter_query.push(character);
        self.cursor = 0;
    }

    fn pop_filter_char(&mut self) {
        self.filter_query.pop();
        self.cursor = 0;
    }

    fn apply_filter(&mut self) {
        self.filter_active = false;
    }

    fn clear_filter(&mut self) {
        self.filter_query.clear();
        self.filter_active = false;
        self.cursor = 0;
    }
}

pub(super) fn run(
    terminal: &mut FocusTerminal,
    candidates: Vec<BreakCandidate>,
    duration: String,
    timezone: Tz,
) -> Result<Vec<String>> {
    let mut selector = BreakSelector::new(candidates, duration, timezone);
    loop {
        terminal.draw(|frame| render(frame, &selector))?;
        let Some(key) = read_key()? else {
            continue;
        };
        if let Some(selection) = handle_key(&mut selector, key) {
            return Ok(selection);
        }
    }
}

pub(crate) fn render(frame: &mut Frame, selector: &BreakSelector) {
    let areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(4),
            Constraint::Length(3),
        ])
        .split(frame.area());
    render_header(frame, selector, areas[0]);
    render_candidates(frame, selector, areas[1]);
    render_footer(frame, selector, areas[2]);
}

pub(crate) fn handle_key(selector: &mut BreakSelector, key: KeyCode) -> Option<Vec<String>> {
    if selector.filter_active {
        return handle_filter_key(selector, key);
    }
    match key {
        KeyCode::Esc | KeyCode::Char('q') => Some(Vec::new()),
        KeyCode::Enter => Some(selector.selected_domains()),
        KeyCode::Down | KeyCode::Char('j') => update(selector, BreakSelector::move_down),
        KeyCode::Up | KeyCode::Char('k') => update(selector, BreakSelector::move_up),
        KeyCode::Char(' ') => update(selector, BreakSelector::toggle_current),
        KeyCode::Char('a') => update(selector, BreakSelector::toggle_filtered),
        KeyCode::Char('/') => update(selector, BreakSelector::start_filter),
        _ => None,
    }
}

fn handle_filter_key(selector: &mut BreakSelector, key: KeyCode) -> Option<Vec<String>> {
    match key {
        KeyCode::Esc => selector.clear_filter(),
        KeyCode::Enter => selector.apply_filter(),
        KeyCode::Backspace => selector.pop_filter_char(),
        KeyCode::Char(character) => selector.push_filter_char(character),
        _ => return None,
    }
    None
}

fn update(selector: &mut BreakSelector, action: fn(&mut BreakSelector)) -> Option<Vec<String>> {
    action(selector);
    None
}

fn render_header(frame: &mut Frame, selector: &BreakSelector, area: ratatui::layout::Rect) {
    let title = Line::from(vec![
        Span::styled(
            "Focus Break",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  access for {}", selector.duration)),
    ]);
    frame.render_widget(
        Paragraph::new(title).block(border("Scheduled domains")),
        area,
    );
}

fn render_candidates(frame: &mut Frame, selector: &BreakSelector, area: ratatui::layout::Rect) {
    let candidates = selector.filtered_candidates();
    let items = candidates
        .iter()
        .map(|candidate| ListItem::new(candidate_label(selector, candidate)));
    let list = List::new(items)
        .block(border("Select one or more"))
        .highlight_symbol("> ");
    let selected = (!candidates.is_empty()).then_some(selector.cursor);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(list, area, &mut state);
}

fn candidate_label(selector: &BreakSelector, candidate: &BreakCandidate) -> String {
    let marker = if selector.selected_domains.contains(&candidate.domain) {
        "[x]"
    } else {
        "[ ]"
    };
    let profiles = candidate.profile_names.join(", ");
    let active = active_break_label(selector, candidate);
    format!(
        "{marker} {}  profiles: {profiles}{active}",
        candidate.domain
    )
}

fn active_break_label(selector: &BreakSelector, candidate: &BreakCandidate) -> String {
    let Some(expires_at) = candidate.active_until else {
        return String::new();
    };
    let local = expires_at.with_timezone(&selector.timezone);
    format!("  Break until {}", local.format("%H:%M:%S"))
}

fn render_footer(frame: &mut Frame, selector: &BreakSelector, area: ratatui::layout::Rect) {
    let help = if selector.filter_active {
        format!(
            "filter: {}  enter: apply  esc: clear",
            selector.filter_query
        )
    } else {
        format!(
            "j/k or arrows: move  space: select  a: all  /: filter{}  enter: start  q/esc: cancel",
            active_filter_label(selector)
        )
    };
    frame.render_widget(Paragraph::new(help).block(border("Keys")), area);
}

fn active_filter_label(selector: &BreakSelector) -> String {
    if selector.filter_query.is_empty() {
        return String::new();
    }
    format!(" ({})", selector.filter_query)
}

fn border(title: &'static str) -> Block<'static> {
    Block::default().borders(Borders::ALL).title(title)
}
