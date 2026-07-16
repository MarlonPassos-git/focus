use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Frame,
};

use super::app::{current_input, FocusApp, InputMode, Screen};

pub fn render(frame: &mut Frame, app: &FocusApp) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(4),
        ])
        .split(frame.area());

    render_header(frame, app, chunks[0]);
    render_body(frame, app, chunks[1]);
    render_footer(frame, app, chunks[2]);
}

fn render_header(frame: &mut Frame, app: &FocusApp, area: Rect) {
    frame.render_widget(
        Paragraph::new(header_title(app)).block(header_block(app)),
        area,
    );
}

fn header_title(app: &FocusApp) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            "Focus",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        tab("1 Dashboard", app.screen == Screen::Dashboard),
        tab("2 Profiles", app.screen == Screen::Profiles),
        tab("3 Domains", app.screen == Screen::Domains),
        tab("4 Schedules", app.screen == Screen::Schedules),
    ])
}

fn header_block(app: &FocusApp) -> Block<'static> {
    let block = Block::default().borders(Borders::ALL);
    let Some(notice) = app.sudo_notice else {
        return block;
    };
    let title = Line::styled(notice, Style::default().fg(Color::Yellow)).right_aligned();
    block.title_top(title)
}

fn render_body(frame: &mut Frame, app: &FocusApp, area: Rect) {
    match app.screen {
        Screen::Dashboard => render_dashboard(frame, app, area),
        Screen::Profiles => render_profiles(frame, app, area),
        Screen::Domains => render_domains(frame, app, area),
        Screen::Schedules => render_schedules(frame, app, area),
    }
}

fn render_dashboard(frame: &mut Frame, app: &FocusApp, area: Rect) {
    let items = app.profile_names().into_iter().map(|name| {
        let profile = app
            .config
            .profile(&name)
            .expect("profile listed by key exists");
        ListItem::new(format!(
            "{name}  enabled={}  domains={}  schedules={}",
            profile.enabled,
            profile.domains.len(),
            profile.schedules.len()
        ))
    });
    frame.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title("Profiles")),
        area,
    );
}

fn render_profiles(frame: &mut Frame, app: &FocusApp, area: Rect) {
    let items = app
        .profile_names()
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let marker = if index == app.profile_cursor {
                "> "
            } else {
                "  "
            };
            let profile = app
                .config
                .profile(&name)
                .expect("profile listed by key exists");
            ListItem::new(format!("{marker}{name}  enabled={}", profile.enabled))
        });
    frame.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title("Profiles")),
        area,
    );
}

fn render_domains(frame: &mut Frame, app: &FocusApp, area: Rect) {
    let title = selected_title("Domains", app);
    let items = app
        .selected_domains()
        .into_iter()
        .enumerate()
        .map(|(index, domain)| {
            let marker = if index == app.item_cursor { "> " } else { "  " };
            ListItem::new(format!("{marker}{domain}"))
        });
    frame.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(title)),
        area,
    );
}

fn render_schedules(frame: &mut Frame, app: &FocusApp, area: Rect) {
    let title = selected_title("Schedules", app);
    let items = app
        .selected_schedules()
        .into_iter()
        .enumerate()
        .map(|(index, schedule)| {
            let marker = if index == app.item_cursor { "> " } else { "  " };
            ListItem::new(format!("{marker}{schedule}"))
        });
    frame.render_widget(
        List::new(items).block(Block::default().borders(Borders::ALL).title(title)),
        area,
    );
}

fn render_footer(frame: &mut Frame, app: &FocusApp, area: Rect) {
    let text = if matches!(app.input_mode, InputMode::Normal) {
        app.message.clone()
    } else {
        format!("{}: {}", app.message, current_input(&app.input_mode))
    };
    frame.render_widget(
        Paragraph::new(text)
            .block(Block::default().borders(Borders::ALL).title("Status"))
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn selected_title(prefix: &str, app: &FocusApp) -> String {
    let profile = app
        .selected_profile_name()
        .unwrap_or_else(|| "none".to_string());
    format!("{prefix}: {profile}")
}

fn tab(label: &'static str, active: bool) -> Span<'static> {
    if active {
        return Span::styled(format!("[{label}] "), Style::default().fg(Color::Yellow));
    }
    Span::raw(format!("{label} "))
}
