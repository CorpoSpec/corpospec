use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, Screen};

pub mod compliance;
pub mod consistency;
pub mod dashboard;
pub mod data_browser;
pub mod dilution;
pub mod help;
mod links;
mod measures;
pub mod report;
pub mod runway;
pub mod simulation;
pub mod validation;
mod widgets;

pub(crate) fn unsafe_character(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
}

fn safe(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(unsafe_character) {
        text.replace(unsafe_character, "�").into()
    } else {
        text.into()
    }
}

fn multiline(text: &str) -> std::borrow::Cow<'_, str> {
    let disallowed = |c| c != '\n' && unsafe_character(c);
    if text.contains(disallowed) {
        text.replace(disallowed, "�").into()
    } else {
        text.into()
    }
}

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
    if app.measures.active {
        measures::draw(frame, app);
    } else {
        draw_company(frame, app, area);
    }
    // Never pass repository-supplied terminal commands or bidi controls to the backend.
    for cell in &mut frame.buffer_mut().content {
        if cell.symbol().contains(unsafe_character) {
            cell.set_symbol("�");
        }
    }
}

fn draw_company(frame: &mut Frame, app: &App, area: Rect) {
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
        Screen::DataBrowser if app.data_browser.links.filter.is_some() => {
            "↑↓ select  Enter reveal  Esc cancel  Tab close"
        }
        Screen::DataBrowser if app.data_browser.links.active => {
            match app.data_browser.links.current() {
                Some((visit, _)) if visit.scroll.is_some() => "↑↓ scroll  Esc back  Tab close",
                Some((visit, _)) if visit.field.is_some() => {
                    "Enter read  / find  f links  Esc back  Tab close"
                }
                Some((visit, node))
                    if node
                        .entries
                        .get(visit.edge)
                        .and_then(|e| e.relation.neighbor())
                        .is_none() =>
                {
                    "Space details  f fields  / find  Esc back  Tab close  ? keys"
                }
                Some(_) if area.width < 52 => "Enter go  f fields  / find  Esc",
                Some(_) => {
                    "Enter follow  f fields  / find  Esc back  Tab close  Space details  o out  i in  b boundary"
                }
                None => "Esc back  7 validation",
            }
        }
        Screen::DataBrowser if app.data_browser.query.is_some() => {
            "Tab links  ↑↓ select  Enter reveal  Esc clear"
        }
        Screen::DataBrowser if app.data_browser.reading => {
            "Tab links  ↑↓ scroll  Home top  Esc return"
        }
        Screen::DataBrowser => "/ search  Tab links  ←→ tree  y YAML  a report  i inventory",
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
    let status = app.status_text().map_or_else(
        || {
            if app.measures.path.is_some()
                && app.input_mode == crate::app::InputMode::Normal
                && !(app.screen == Screen::DataBrowser
                    && (app.data_browser.links.filter.is_some()
                        || app.data_browser.query.is_some()))
                && !(app.screen == Screen::Simulation && app.simulation.show_event_form)
            {
                format!(" m measures  {hint}  ? help")
            } else if app.screen == Screen::DataBrowser {
                format!(" {hint}  ? help")
            } else {
                format!(" ? help  q quit  {hint}")
            }
        },
        |s| format!(" {s}"),
    );
    frame.render_widget(Paragraph::new(status).style(bar), footer);
    if app.show_help {
        if app.screen == Screen::DataBrowser && app.data_browser.links.active {
            help::draw_links_help(frame);
        } else {
            help::draw_help_overlay(frame);
        }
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
