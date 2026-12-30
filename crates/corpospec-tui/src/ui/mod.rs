use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, Screen};

pub mod compliance;
pub mod consistency;
pub mod dashboard;
pub mod data_browser;
pub mod dilution;
pub mod help;
pub mod report;
pub mod runway;
pub mod simulation;
pub mod validation;
mod widgets;

/// Draw the entire UI frame.
pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // tab bar
            Constraint::Min(0),    // main content
            Constraint::Length(1), // status bar
        ])
        .split(frame.area());

    draw_tab_bar(frame, app, chunks[0]);
    draw_screen(frame, app, chunks[1]);
    draw_status_bar(frame, app, chunks[2]);

    if app.show_help {
        help::draw_help_overlay(frame);
    }
}

fn draw_tab_bar(frame: &mut Frame, app: &App, area: Rect) {
    let spans: Vec<Span> = Screen::ALL
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            let num = format!("{}", i + 1);
            if *s == app.screen {
                vec![
                    Span::styled(
                        num,
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(":"),
                    Span::styled(
                        s.label(),
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("  "),
                ]
            } else {
                vec![
                    Span::styled(num, Style::default().fg(Color::DarkGray)),
                    Span::raw(":"),
                    Span::styled(s.label(), Style::default().fg(Color::DarkGray)),
                    Span::raw("  "),
                ]
            }
        })
        .collect();

    let line = Line::from(spans);
    let paragraph = Paragraph::new(line).style(Style::default().bg(Color::DarkGray));
    frame.render_widget(paragraph, area);
}

fn draw_screen(frame: &mut Frame, app: &App, area: Rect) {
    match app.screen {
        Screen::Dashboard => dashboard::draw(frame, app, area),
        Screen::Simulation => simulation::draw(frame, app, area),
        Screen::Runway => runway::draw(frame, app, area),
        Screen::Dilution => dilution::draw(frame, app, area),
        Screen::Compliance => compliance::draw(frame, app, area),
        Screen::Consistency => consistency::draw(frame, app, area),
        Screen::Validation => validation::draw(frame, app, area),
        Screen::DataBrowser => data_browser::draw(frame, app, area),
        Screen::Report => report::draw(frame, app, area),
    }
}

fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let status = app
        .status_text()
        .unwrap_or("Ready | Press ? for help | q to quit");
    let paragraph =
        Paragraph::new(status).style(Style::default().bg(Color::DarkGray).fg(Color::White));
    frame.render_widget(paragraph, area);
}
