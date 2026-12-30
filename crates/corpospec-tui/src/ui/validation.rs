use super::widgets::*;
use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let Some(report) = &app.validation.result else {
        let hint = "Press Enter to validate the selected directory.\n\nUse ↑ and ↓ to select a layer. Page through the findings with PgUp and PgDn.";
        frame.render_widget(
            Paragraph::new(hint)
                .wrap(Wrap { trim: true })
                .block(section_block(" Validation ")),
            area,
        );
        return;
    };
    let selected = app.validation.selected_layer;
    let [status, list, details] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length((area.height / 2).min(9)),
        Constraint::Fill(1),
    ])
    .areas(area);
    let summary = format!(
        " {} · {} errors · {} warnings · {} insights",
        if report.passed { "PASS" } else { "FAIL" },
        report.total_errors,
        report.total_warnings,
        report.total_insights
    );
    frame.render_widget(Paragraph::new(summary).bold(), status);
    let rows = report.layers.iter().map(|l| {
        let state = if !l.passed {
            "FAIL"
        } else if !l.warnings.is_empty() {
            "WARN"
        } else {
            "PASS"
        };
        let n = l.errors.len() + l.warnings.len() + l.insights.len();
        ListItem::new(format!(" {}  {state:<5} {n:>3}   {}", l.layer, l.name))
    });
    let items = List::new(rows)
        .highlight_style(Style::new().black().on_cyan())
        .block(section_block(" Validation layers "));
    frame.render_stateful_widget(
        items,
        list,
        &mut ListState::default().with_selected(Some(selected)),
    );
    if let Some(l) = report.layers.get(selected) {
        let mut text = Vec::new();
        text.extend(l.errors.iter().map(|e| format!("Error  {e}")));
        text.extend(l.warnings.iter().map(|e| format!("Warning  {e}")));
        text.extend(
            l.insights
                .iter()
                .map(|i| format!("{:?}  {}\n{} {}", i.severity, i.path, i.message, i.reason)),
        );
        if text.is_empty() {
            text.push("No findings in this layer.".into());
        }
        let title = format!(" {} · PgUp/PgDn ", l.name);
        let block = section_block(&title);
        let inner = block.inner(details);
        frame.render_widget(block, details);
        draw_text(frame, inner, &text.join("\n\n"), app.validation.scroll);
    }
}
