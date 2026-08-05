pub(crate) mod app;
pub(crate) mod ui;

use std::{io, path::PathBuf, time::Duration};

use anyhow::Result;
use app::{FocusApp, InputMode};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

type FocusTerminal = Terminal<CrosstermBackend<io::Stdout>>;

/// Run the interactive Ratatui app.
///
/// # Example
/// ```no_run
/// # use focus::tui::run;
/// run("/etc/focus/config.toml".into()).unwrap();
/// ```
pub fn run(config_path: PathBuf) -> Result<()> {
    let mut terminal = start_terminal()?;
    let result = run_app(&mut terminal, config_path);
    restore_terminal()?;
    result
}

fn start_terminal() -> Result<FocusTerminal> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(io::stdout());
    Ok(Terminal::new(backend)?)
}

fn restore_terminal() -> Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

fn run_app(terminal: &mut FocusTerminal, config_path: PathBuf) -> Result<()> {
    let mut app = FocusApp::load(config_path)?;
    loop {
        terminal.draw(|frame| ui::render(frame, &app))?;
        if should_exit(handle_event(&mut app)?) {
            return Ok(());
        }
    }
}

fn handle_event(app: &mut FocusApp) -> Result<bool> {
    if !event::poll(Duration::from_millis(200))? {
        return Ok(false);
    }
    let Event::Key(key) = event::read()? else {
        return Ok(false);
    };
    handle_key(app, key.code)
}

fn handle_key(app: &mut FocusApp, key: KeyCode) -> Result<bool> {
    if matches!(app.input_mode, InputMode::Normal) {
        return handle_normal_key(app, key);
    }
    handle_input_key(app, key)?;
    Ok(false)
}

fn handle_normal_key(app: &mut FocusApp, key: KeyCode) -> Result<bool> {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => Ok(true),
        KeyCode::Tab => action(app, FocusApp::next_screen),
        KeyCode::BackTab => action(app, FocusApp::previous_screen),
        KeyCode::Down | KeyCode::Char('j') => action(app, FocusApp::move_down),
        KeyCode::Up | KeyCode::Char('k') => action(app, FocusApp::move_up),
        KeyCode::Char(' ') => action_result(app, FocusApp::toggle_selected_profile),
        KeyCode::Char('a') => action(app, FocusApp::start_add),
        KeyCode::Char('d') => action_result(app, FocusApp::delete_selected),
        KeyCode::Char('s') => action_result(app, FocusApp::sync_now),
        KeyCode::Char('r') => action_result(app, FocusApp::reload),
        KeyCode::Char('1') => action_to(app, FocusApp::show_dashboard),
        KeyCode::Char('2') => action_to(app, FocusApp::show_profiles),
        KeyCode::Char('3') => action_to(app, FocusApp::show_domains),
        KeyCode::Char('4') => action_to(app, FocusApp::show_schedules),
        _ => Ok(false),
    }
}

fn handle_input_key(app: &mut FocusApp, key: KeyCode) -> Result<()> {
    match key {
        KeyCode::Esc => app.cancel_input(),
        KeyCode::Enter => app.submit_input()?,
        KeyCode::Backspace => app.pop_input_char(),
        KeyCode::Char(ch) => app.push_input_char(ch),
        _ => {}
    }
    Ok(())
}

fn action(app: &mut FocusApp, run: fn(&mut FocusApp)) -> Result<bool> {
    run(app);
    Ok(false)
}

fn action_to(app: &mut FocusApp, run: fn(&mut FocusApp)) -> Result<bool> {
    run(app);
    Ok(false)
}

fn action_result(app: &mut FocusApp, run: fn(&mut FocusApp) -> Result<()>) -> Result<bool> {
    run(app)?;
    Ok(false)
}

fn should_exit(value: bool) -> bool {
    value
}
