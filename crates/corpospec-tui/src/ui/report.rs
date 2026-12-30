use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(8),    // Coverage
            Constraint::Length(5), // Actions
        ])
        .split(area);

    // Coverage
    if let Some(ref coverage) = app.report.coverage {
        draw_coverage_table(frame, coverage, chunks[0], app.report.scroll);
    } else {
        let placeholder =
            Paragraph::new("Press 'c' to run coverage check").block(section_block("Coverage"));
        frame.render_widget(placeholder, chunks[0]);
    }

    // Actions
    let last_pdf = app.report.last_generated.as_deref().unwrap_or("(none)");
    let actions_lines = vec![
        Line::from(vec![
            Span::styled(
                "[c]",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" Run coverage    "),
            Span::styled(
                "[g]",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" Generate PDF    "),
            Span::styled(
                "[o]",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" Open PDF"),
        ]),
        Line::from(""),
        Line::from(format!("Last PDF: {}", last_pdf)),
    ];
    let actions_widget = Paragraph::new(actions_lines).block(section_block("Actions"));
    frame.render_widget(actions_widget, chunks[1]);
}

fn draw_coverage_table(frame: &mut Frame, coverage: &str, area: Rect, scroll: u16) {
    let header = Row::new(vec!["Status", "Schema", "Coverage"]).style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );

    let mut rows: Vec<Row> = Vec::new();
    let mut summary_lines: Vec<Line> = Vec::new();
    let mut in_summary = false;

    for line in coverage.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            in_summary = true;
            continue;
        }

        if in_summary {
            // Summary lines (Coverage: X/Y, "All schema fields covered", etc.)
            let style = if trimmed.starts_with("Coverage:") {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else if trimmed.contains("missing") {
                Style::default().fg(Color::Red)
            } else {
                Style::default().fg(Color::Green)
            };
            summary_lines.push(Line::from(Span::styled(trimmed.to_string(), style)));
            continue;
        }

        // Schema rows: "  ok   slug (N fields)" or "  MISS slug (X/Y covered, Z missing)"
        if trimmed.starts_with("ok") {
            let rest = trimmed.strip_prefix("ok").unwrap_or("").trim();
            let (slug, detail) = split_slug_detail(rest);
            rows.push(Row::new(vec![
                Cell::from(Span::styled(
                    "OK",
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(slug.to_string()),
                Cell::from(detail.to_string()),
            ]));
        } else if trimmed.starts_with("MISS") {
            let rest = trimmed.strip_prefix("MISS").unwrap_or("").trim();
            let (slug, detail) = split_slug_detail(rest);
            rows.push(Row::new(vec![
                Cell::from(Span::styled(
                    "MISS",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )),
                Cell::from(slug.to_string()),
                Cell::from(Span::styled(
                    detail.to_string(),
                    Style::default().fg(Color::Red),
                )),
            ]));
        }
    }

    let mut state = TableState::default()
        .with_selected(Some((scroll as usize).min(rows.len().saturating_sub(1))));
    let has_table = !rows.is_empty();
    let has_summary = !summary_lines.is_empty();

    if has_table && has_summary {
        let inner = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(4), Constraint::Length(3)])
            .split(area);

        let table = Table::new(
            rows,
            [
                Constraint::Length(6),
                Constraint::Length(30),
                Constraint::Min(20),
            ],
        )
        .header(header)
        .block(section_block("Coverage"));
        frame.render_stateful_widget(table.highlight_symbol("› "), inner[0], &mut state);

        let summary = Paragraph::new(summary_lines).block(section_block("Summary"));
        frame.render_widget(summary, inner[1]);
    } else if has_table {
        let table = Table::new(
            rows,
            [
                Constraint::Length(6),
                Constraint::Length(30),
                Constraint::Min(20),
            ],
        )
        .header(header)
        .block(section_block("Coverage"));
        frame.render_stateful_widget(table.highlight_symbol("› "), area, &mut state);
    } else {
        // Fallback: render raw lines
        let lines: Vec<Line> = coverage
            .lines()
            .map(|l| Line::from(l.to_string()))
            .collect();
        let widget = Paragraph::new(lines).block(section_block("Coverage"));
        frame.render_widget(widget, area);
    }
}

/// Split "slug (detail)" into (slug, detail).
fn split_slug_detail(s: &str) -> (&str, &str) {
    if let Some(paren_pos) = s.find('(') {
        let slug = s[..paren_pos].trim();
        let detail = s[paren_pos..].trim();
        (slug, detail)
    } else {
        (s.trim(), "")
    }
}
