use super::widgets::*;
use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let (Some(b), Some(r)) = (&app.baseline, &app.runway_state.result) else {
        frame.render_widget(
            Paragraph::new("No runway projection. Check cash and expenses."),
            area,
        );
        return;
    };
    let horizon = |months: f64| {
        if months.is_infinite() {
            "No net burn".into()
        } else {
            format!("{months:.1} months")
        }
    };
    let label = format!(" Runway · {} ", app.currency);
    let pane = section_block(&label);
    let inner = pane.inner(area);
    frame.render_widget(pane, area);
    let mut lines = vec![
        format!("Current rate    {}", horizon(r.months_at_current_burn)),
        format!("With trends     {}", horizon(r.months_with_trends)),
    ];
    let points = [
        ("Now", b.cash),
        ("Month 3", r.cash_in_3_months),
        ("Month 6", r.cash_in_6_months),
        ("Month 12", r.cash_in_12_months),
    ];
    let max = points.iter().map(|(_, n)| n.abs()).fold(1., f64::max);
    for (name, n) in points {
        let width =
            (n.abs() / max * f64::from(inner.width.saturating_sub(32).min(60))).round() as usize;
        let marker = if n > 0.0 { "█" } else { "░" };
        lines.push(format!(
            "{name:<9} {:>10} {:<9} {}",
            format_currency(n),
            if n > 0.0 { "" } else { "Depleted" },
            marker.repeat(width)
        ));
    }
    lines.push(format!(
        "Operating profit    {}",
        if r.reaches_profitability { "Yes" } else { "No" }
    ));
    lines.push(format!("Confidence          {:?}", r.confidence));
    lines.push(app.financial_note.clone());
    if let Some(note) = &r.note {
        lines.push(note.clone())
    }
    draw_text(frame, inner, &lines.join("\n"), app.runway_state.scroll);
}
