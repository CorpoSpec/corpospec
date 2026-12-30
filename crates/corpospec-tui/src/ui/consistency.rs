use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Status banner
            Constraint::Min(8),    // Violations/checks
        ])
        .split(area);

    if let Some(ref report) = app.consistency.result {
        // Status banner
        let (status_text, color) = match report.status {
            corpospec_ontology::ConsistencyStatus::Healthy => ("HEALTHY", Color::Green),
            corpospec_ontology::ConsistencyStatus::Attention => ("ATTENTION", Color::Yellow),
            corpospec_ontology::ConsistencyStatus::Critical => ("CRITICAL", Color::Red),
        };
        let banner = Paragraph::new(Line::from(vec![
            Span::raw("Status: "),
            status_badge(status_text, color),
            Span::raw(format!(
                "  |  Checks: {}  Errors: {}  Warnings: {}",
                report.checks_run, report.errors, report.warnings
            )),
        ]))
        .block(section_block("Consistency"));
        frame.render_widget(banner, chunks[0]);

        // Violations
        if report.violations.is_empty() {
            let text = Paragraph::new("All cross-pillar checks passed.")
                .style(Style::default().fg(Color::Green))
                .block(section_block("Checks"));
            frame.render_widget(text, chunks[1]);
        } else {
            let header = Row::new(vec!["Severity", "Check", "Pillars", "Description"]).style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            );

            let rows: Vec<Row> = report
                .violations
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let (sev_text, sev_color) = match v.severity {
                        corpospec_ontology::ViolationSeverity::Error => ("ERROR", Color::Red),
                        corpospec_ontology::ViolationSeverity::Warning => ("WARN", Color::Yellow),
                    };
                    let style = if i == app.consistency.selected_violation {
                        Style::default().add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    };
                    Row::new(vec![
                        Cell::from(Span::styled(sev_text, Style::default().fg(sev_color))),
                        Cell::from(v.check.as_str()),
                        Cell::from(v.pillars.join(", ")),
                        Cell::from(v.description.as_str()),
                    ])
                    .style(style)
                })
                .collect();

            let table = Table::new(
                rows,
                [
                    Constraint::Length(8),
                    Constraint::Length(25),
                    Constraint::Length(20),
                    Constraint::Min(30),
                ],
            )
            .header(header)
            .block(section_block("Violations"));
            frame.render_widget(table, chunks[1]);
        }
    } else {
        let placeholder = Paragraph::new("No consistency data. Press 'r' to reload.")
            .block(section_block("Consistency"));
        frame.render_widget(placeholder, area);
    }
}
