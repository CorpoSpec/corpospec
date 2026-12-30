use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(ref report) = app.validation.result {
        // Determine if the selected layer has errors or warnings to show
        let selected = app.validation.selected_layer;
        let selected_layer = report.layers.get(selected);
        let has_details = selected_layer
            .map(|l| !l.errors.is_empty() || !l.warnings.is_empty())
            .unwrap_or(false);

        let detail_height = if has_details { 8 } else { 3 };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(10),               // Layer results table
                Constraint::Length(detail_height), // Detail pane or spacer
                Constraint::Length(3),             // Result summary
            ])
            .split(area);

        // Layer results table
        let header = Row::new(vec![
            "Layer", "Name", "Status", "Errors", "Warnings", "Files",
        ])
        .style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );

        let rows: Vec<Row> = report
            .layers
            .iter()
            .enumerate()
            .map(|(i, layer)| {
                let (status, color) = if layer.passed {
                    ("PASS", Color::Green)
                } else {
                    ("FAIL", Color::Red)
                };
                let style = if i == selected {
                    Style::default().add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                let files = layer
                    .file_count
                    .map(|c| format!("{} files", c))
                    .unwrap_or_default();
                Row::new(vec![
                    Cell::from(format!("{}", layer.layer)),
                    Cell::from(layer.name.as_str()),
                    Cell::from(Span::styled(status, Style::default().fg(color))),
                    Cell::from(format!("{}", layer.errors.len())),
                    Cell::from(format!("{}", layer.warnings.len())),
                    Cell::from(files),
                ])
                .style(style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(6),
                Constraint::Length(22),
                Constraint::Length(6),
                Constraint::Length(8),
                Constraint::Length(10),
                Constraint::Min(10),
            ],
        )
        .header(header)
        .block(section_block(
            "Validation Results (Enter to run, j/k to select)",
        ));
        frame.render_widget(table, chunks[0]);

        // Detail pane: show errors/warnings for selected layer
        if has_details {
            if let Some(layer) = selected_layer {
                let mut lines: Vec<Line> = Vec::new();
                for err in &layer.errors {
                    lines.push(Line::from(Span::styled(
                        format!("  ERR: {}", err),
                        Style::default().fg(Color::Red),
                    )));
                }
                for warn in &layer.warnings {
                    lines.push(Line::from(Span::styled(
                        format!("  WRN: {}", warn),
                        Style::default().fg(Color::Yellow),
                    )));
                }
                let title = format!("Layer {} Details", layer.layer);
                let detail = Paragraph::new(lines)
                    .block(section_block(&title))
                    .wrap(Wrap { trim: false });
                frame.render_widget(detail, chunks[1]);
            }
        } else {
            // Empty detail area with hint
            let hint = Paragraph::new("Select a layer with errors/warnings to see details")
                .style(Style::default().fg(Color::DarkGray))
                .block(section_block("Details"));
            frame.render_widget(hint, chunks[1]);
        }

        // Result summary
        let (result_text, color) = if report.passed {
            ("PASS", Color::Green)
        } else {
            ("FAIL", Color::Red)
        };
        let summary = Paragraph::new(Line::from(vec![
            Span::raw("Result: "),
            status_badge(result_text, color),
            Span::raw(format!(
                "  {} errors, {} warnings",
                report.total_errors, report.total_warnings
            )),
        ]))
        .block(section_block("Result"));
        frame.render_widget(summary, chunks[2]);
    } else {
        let placeholder =
            Paragraph::new("Press Enter to run validation").block(section_block("Validation"));
        frame.render_widget(placeholder, area);
    }
}
