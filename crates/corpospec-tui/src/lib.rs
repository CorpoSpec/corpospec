pub mod app;
pub mod data;
pub mod error;
pub mod event;
pub mod ui;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::prelude::*;

use app::App;
pub use error::{TuiError, TuiResult};

type Result<T> = TuiResult<T>;

/// Run the interactive TUI.
pub fn run(root: PathBuf, corpospec_dir_name: String) -> Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(root, corpospec_dir_name);
    data::load_all(&mut app);

    let result = run_loop(&mut terminal, &mut app);

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| ui::draw(frame, app))?;

        if let Some(Event::Key(key)) = event::poll_event(Duration::from_millis(100))?
            && key.kind == KeyEventKind::Press
        {
            event::handle_key(app, key);
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}
