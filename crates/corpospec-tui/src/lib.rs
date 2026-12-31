pub mod app;
mod browser;
pub mod data;
pub mod error;
pub mod event;
mod links;
mod measures;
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

/// Browse company records and optionally inspect one explicit measurement plan.
#[derive(clap::Parser)]
#[command(version)]
pub struct Options {
    /// Path to the repository root
    #[arg(default_value = ".")]
    root: PathBuf,
    /// CorpoSpec directory name within the repository root
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Open a local JSON measurement plan on the checked company records
    #[arg(long, value_name = "PATH")]
    measure_plan: Option<PathBuf>,
}

impl Options {
    pub fn run(self) -> Result<()> {
        let mut app = App::new(self.root, self.corpospec_dir);
        if let Some(path) = self.measure_plan {
            app = app.with_measure_plan(path);
        }
        data::load_all(&mut app);
        if app.measures.path.is_some() && app.measures.report.is_none() {
            return Err(TuiError::Measures);
        }
        interactive(&mut app)
    }
}

/// Run the interactive TUI.
pub fn run(root: PathBuf, corpospec_dir_name: String) -> Result<()> {
    Options {
        root,
        corpospec_dir: corpospec_dir_name,
        measure_plan: None,
    }
    .run()
}

fn interactive(app: &mut App) -> Result<()> {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        }
    }
    enable_raw_mode()?;
    let _restore = Restore;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    run_loop(&mut terminal, app)
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    let mut redraw = true;
    while !app.should_quit {
        if redraw {
            terminal.draw(|frame| ui::draw(frame, app))?;
        }
        let status_visible = app.status_text().is_some();
        let event = event::poll_event(Duration::from_millis(150))?;
        redraw = event.is_some() || status_visible != app.status_text().is_some();
        if let Some(Event::Key(key)) = event
            && key.kind == KeyEventKind::Press
        {
            event::handle_key(app, key);
        }
    }
    Ok(())
}
