use super::widgets::*;
use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let Some(report) = &app.consistency.result else {
        frame.render_widget(
            Paragraph::new(
                app.consistency
                    .error
                    .as_deref()
                    .unwrap_or("No consistency report. Press r to reload."),
            )
            .wrap(Wrap { trim: true })
            .block(section_block(" Consistency unavailable ")),
            area,
        );
        return;
    };
    let skipped = format!(" Skipped  {}", app.consistency.skipped.join(", "));
    let skipped_height = if area.height < 13 {
        0
    } else {
        skipped.len().div_ceil(usize::from(area.width)).min(4) as u16
    };
    let [banner, list, details, scope] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(((area.height - skipped_height) / 2).max(3)),
        Constraint::Fill(1),
        Constraint::Length(skipped_height),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(skipped).wrap(Wrap { trim: true }), scope);
    frame.render_widget(
        Paragraph::new(format!(
            " {:?} · Checks {} · Errors {} · Warnings {}",
            report.status, report.checks_run, report.errors, report.warnings
        ))
        .bold(),
        banner,
    );
    let selected = app.consistency.selected_violation;
    if report.violations.is_empty() {
        frame.render_widget(
            Paragraph::new(if report.checks_run == 0 {
                "Insufficient data to run checks."
            } else {
                "No violations in the checks performed."
            })
            .block(section_block(" Checks ")),
            list,
        );
        return;
    }
    let rows = report
        .violations
        .iter()
        .map(|v| ListItem::new(format!(" {:?}  {}", v.severity, v.description)));
    let items = List::new(rows)
        .highlight_style(Style::new().black().on_cyan())
        .block(section_block(" Findings "));
    frame.render_stateful_widget(
        items,
        list,
        &mut ListState::default().with_selected(Some(selected)),
    );
    if let Some(v) = report.violations.get(selected) {
        frame.render_widget(
            Paragraph::new(v.description.as_str())
                .wrap(Wrap { trim: true })
                .block(section_block(&format!(
                    " {} · {} ",
                    v.check,
                    v.pillars.join(", ")
                ))),
            details,
        );
    }
}
