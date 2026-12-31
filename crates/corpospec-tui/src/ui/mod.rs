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
    let area = frame.area();
    if area.width < 32 || area.height < 9 {
        frame.render_widget(
            Paragraph::new("Resize to 32×9 or larger. Ctrl+C quits.").wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [tabs, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let compact = [
        "Home", "Sim", "Cash", "Equity", "Rules", "Checks", "Validate", "Data", "PDF",
    ];
    let mut items = Vec::new();
    if area.width < 88 {
        items.push(Span::styled(
            format!(" {} {} ", app.screen.index() + 1, app.screen.label()),
            Style::new().black().on_cyan().bold(),
        ));
        items.push(Span::raw("  [ ] switch  1–9"));
    } else {
        for (i, s) in Screen::ALL.iter().enumerate() {
            let active = *s == app.screen;
            let name = if active || area.width >= 118 {
                s.label()
            } else {
                compact[i]
            };
            items.push(Span::styled(
                format!(" {} {name} ", i + 1),
                if active {
                    Style::new().black().on_cyan().bold()
                } else {
                    Style::new().white()
                },
            ));
        }
    }
    let bar = Style::new().bg(Color::Rgb(29, 43, 60)).white();
    frame.render_widget(Paragraph::new(Line::from(items)).style(bar), tabs);
    if let Some(error) = &app.load_error
        && !matches!(app.screen, Screen::Validation | Screen::DataBrowser)
    {
        frame.render_widget(
            Paragraph::new(error.as_str())
                .wrap(Wrap { trim: true })
                .block(widgets::section_block(" Company unavailable "))
                .yellow(),
            body,
        );
    } else if matches!(app.screen, Screen::Simulation | Screen::Runway) && app.baseline.is_none() {
        empty(
            frame,
            body,
            "Financial statement",
            &app.financial_note,
            "Add a complete financial statement with income and cash balances.",
        );
    } else if app.screen == Screen::Dilution && app.dilution.scenario.is_none() {
        empty(
            frame,
            body,
            "Equity",
            &app.equity_note,
            if app.dilution.issuers.len() > 1 {
                "Press i to cycle through issuers. Each retains its own classes and currency."
            } else {
                "Record share classes and holdings to model a round."
            },
        );
    } else {
        draw_screen(frame, app, body);
    }
    let hint = match app.screen {
        Screen::Dashboard => "Tab panel  Enter open  / search  7 validation",
        Screen::DataBrowser if app.data_browser.query.is_some() => {
            "Type to filter  ↑↓ select  Enter reveal  Esc clear"
        }
        Screen::DataBrowser if app.data_browser.reading => "↑↓ scroll  Home top  Esc return",
        Screen::DataBrowser => "/ search  ←→ tree  y YAML  a report  i inventory",
        Screen::Simulation => "v table  Tab events  e add  d remove  ←→ months",
        Screen::Dilution if app.dilution.issuers.len() > 1 => {
            "i issuer  ↑↓ field  Enter edit/save  Esc cancel"
        }
        Screen::Dilution => "↑↓ field  Enter edit/save  Esc cancel",
        Screen::Runway => "↑↓ scroll  2 simulation  / search",
        Screen::Compliance => "Tab framework  Enter details  ↑↓ select",
        Screen::Consistency => "↑↓ select",
        Screen::Validation => "Enter run  ↑↓ layer  PgUp/PgDn details",
        Screen::Report => "c coverage  ↑↓ scroll  g generate  o open",
    };
    let status = app
        .status_text()
        .map_or_else(|| format!(" ? help  q quit  {hint}"), |s| format!(" {s}"));
    frame.render_widget(Paragraph::new(status).style(bar), footer);
    if app.show_help {
        help::draw_help_overlay(frame);
    }
}

fn empty(frame: &mut Frame, area: Rect, title: &str, note: &str, hint: &str) {
    frame.render_widget(
        Paragraph::new(format!("{note}\n\n{hint}\n\n8 browse fields   r reload"))
            .wrap(Wrap { trim: true })
            .block(widgets::section_block(title)),
        area,
    );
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
