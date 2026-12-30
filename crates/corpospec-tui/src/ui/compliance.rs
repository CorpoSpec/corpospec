use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let show_detail = app.compliance.show_detail && app.compliance.result.is_some();

    let chunks = if show_detail {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Readiness gauge
                Constraint::Min(6),    // Controls table (smaller)
                Constraint::Length(8), // Detail panel
            ])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Readiness gauge
                Constraint::Min(8),    // Controls table
                Constraint::Length(6), // Next steps
            ])
            .split(area)
    };

    let framework_name = format!("{:?}", app.compliance.framework);

    if let Some(ref result) = app.compliance.result {
        // Readiness gauge
        let pct = if result.controls_total > 0 {
            (result.controls_present as f64 / result.controls_total as f64 * 100.0) as u16
        } else {
            0
        };
        let gauge_title = format!("File checks · {} · Tab to switch", framework_name);
        let gauge = Gauge::default()
            .block(section_block(&gauge_title))
            .gauge_style(Style::default().fg(Color::Cyan))
            .percent(pct.min(100))
            .label(format!(
                "{}/{} ({}%)",
                result.controls_present, result.controls_total, pct
            ));
        frame.render_widget(gauge, chunks[0]);

        // Controls table
        let header = Row::new(vec!["Status", "ID", "Name", "Required For"]).style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );

        let rows: Vec<Row> = result
            .controls
            .iter()
            .enumerate()
            .map(|(i, ctrl)| {
                let (status_text, color) = match ctrl.status {
                    corpospec_ontology::ComplianceCheckStatus::Present => ("FOUND", Color::Green),
                    corpospec_ontology::ComplianceCheckStatus::Missing => ("MISS", Color::Red),
                    corpospec_ontology::ComplianceCheckStatus::Partial => ("PART", Color::Yellow),
                };
                let style = if i == app.compliance.selected_control {
                    Style::default().fg(color).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(color)
                };
                Row::new(vec![
                    Cell::from(status_text),
                    Cell::from(ctrl.id.as_str()),
                    Cell::from(ctrl.name.as_str()),
                    Cell::from(ctrl.required_for.as_str()),
                ])
                .style(style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(6),
                Constraint::Length(10),
                Constraint::Length(30),
                Constraint::Min(20),
            ],
        )
        .header(header)
        .block(section_block("Controls (Enter for detail)"));
        frame.render_stateful_widget(
            table.highlight_symbol("› "),
            chunks[1],
            &mut TableState::default().with_selected(Some(app.compliance.selected_control)),
        );

        // Bottom panel: detail or next steps
        if show_detail {
            draw_detail(frame, app, chunks[2]);
        } else {
            let next_lines: Vec<Line> = result
                .next_steps
                .iter()
                .enumerate()
                .map(|(i, step)| Line::from(format!("{}. {}", i + 1, step)))
                .collect();
            let next_widget = Paragraph::new(next_lines).block(section_block("Next Steps"));
            frame.render_widget(next_widget, chunks[2]);
        }
    } else {
        let placeholder_title = format!("Framework: {}", framework_name);
        let placeholder =
            Paragraph::new("No compliance data").block(section_block(&placeholder_title));
        frame.render_widget(placeholder, area);
    }
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(ref result) = app.compliance.result
        && let Some(ctrl) = result.controls.get(app.compliance.selected_control)
    {
        let (status_text, color) = match ctrl.status {
            corpospec_ontology::ComplianceCheckStatus::Present => ("PRESENT", Color::Green),
            corpospec_ontology::ComplianceCheckStatus::Missing => ("MISSING", Color::Red),
            corpospec_ontology::ComplianceCheckStatus::Partial => ("PARTIAL", Color::Yellow),
        };
        let lines = vec![
            Line::from(vec![
                Span::styled(
                    &ctrl.id,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(&ctrl.name, Style::default().add_modifier(Modifier::BOLD)),
            ]),
            Line::from(vec![
                Span::raw("Status:        "),
                Span::styled(
                    status_text,
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(format!("Required for:  {}", ctrl.required_for)),
            Line::from(format!("Expected path: {}", ctrl.expected_path)),
            Line::from(""),
            Line::from(ctrl.description.as_str()),
        ];
        let widget = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(section_block("Control Detail (Enter to close)"));
        frame.render_widget(widget, area);
    }
}
