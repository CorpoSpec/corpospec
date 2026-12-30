use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Baseline
            Constraint::Length(8), // Runway Comparison + Milestones
            Constraint::Min(4),    // Profitability
        ])
        .split(area);

    // Baseline
    let baseline_text = if let Some(ref b) = app.baseline {
        format!(
            "Cash: {}  Burn: {}/mo  Revenue: {}/mo  Headcount: {}",
            format_currency(b.cash),
            format_currency(b.monthly_expenses),
            format_currency(b.monthly_revenue),
            b.headcount,
        )
    } else {
        "No baseline data".to_string()
    };
    let baseline_widget = Paragraph::new(baseline_text).block(section_block("Baseline"));
    frame.render_widget(baseline_widget, chunks[0]);

    // Runway + Milestones
    let mid_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    if let Some(ref result) = app.runway_state.result {
        let static_str = if result.months_at_current_burn.is_infinite() {
            "Infinite".to_string()
        } else {
            format!("{:.1} mo", result.months_at_current_burn)
        };
        let dynamic_str = if result.months_with_trends.is_infinite() {
            "Infinite".to_string()
        } else {
            format!("{:.1} mo", result.months_with_trends)
        };

        let runway_lines = vec![
            Line::from(""),
            Line::from(format!("  Static:  {}", static_str)),
            Line::from(format!("  Dynamic: {}", dynamic_str)),
        ];
        let runway_widget = Paragraph::new(runway_lines).block(section_block("Runway Comparison"));
        frame.render_widget(runway_widget, mid_cols[0]);

        // Milestones
        let milestone_color = |cash: f64| -> Color {
            if cash > result.cash_in_6_months * 0.5 {
                Color::Green
            } else if cash > 0.0 {
                Color::Yellow
            } else {
                Color::Red
            }
        };

        let header = Row::new(vec!["Milestone", "Cash", "Status"]).style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );
        let rows = vec![
            Row::new(vec![
                Cell::from("3 months"),
                Cell::from(format_currency(result.cash_in_3_months)),
                Cell::from(if result.cash_in_3_months > 0.0 {
                    "OK"
                } else {
                    "DEPLETED"
                }),
            ])
            .style(Style::default().fg(milestone_color(result.cash_in_3_months))),
            Row::new(vec![
                Cell::from("6 months"),
                Cell::from(format_currency(result.cash_in_6_months)),
                Cell::from(if result.cash_in_6_months > 0.0 {
                    "OK"
                } else {
                    "DEPLETED"
                }),
            ])
            .style(Style::default().fg(milestone_color(result.cash_in_6_months))),
            Row::new(vec![
                Cell::from("12 months"),
                Cell::from(format_currency(result.cash_in_12_months)),
                Cell::from(if result.cash_in_12_months > 0.0 {
                    "OK"
                } else {
                    "DEPLETED"
                }),
            ])
            .style(Style::default().fg(milestone_color(result.cash_in_12_months))),
        ];
        let table = Table::new(
            rows,
            [
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(10),
            ],
        )
        .header(header)
        .block(section_block("Cash Milestones"));
        frame.render_widget(table, mid_cols[1]);
    } else {
        let placeholder = Paragraph::new("No runway data").block(section_block("Runway"));
        frame.render_widget(placeholder, mid_cols[0]);
        let placeholder2 = Paragraph::new("No data").block(section_block("Milestones"));
        frame.render_widget(placeholder2, mid_cols[1]);
    }

    // Profitability
    let prof_lines = if let Some(ref result) = app.runway_state.result {
        let reaches = if result.reaches_profitability {
            "YES"
        } else {
            "NO"
        };
        let month_str = result
            .profitability_month
            .map(|m| format!(" (month {})", m))
            .unwrap_or_default();
        let confidence = format!("{:?}", result.confidence);
        let note = result.note.as_deref().unwrap_or("");
        vec![
            Line::from(format!("Reaches profitability: {}{}", reaches, month_str)),
            Line::from(format!("Confidence: {}", confidence)),
            if !note.is_empty() {
                Line::from(format!("Note: {}", note))
            } else {
                Line::from("")
            },
        ]
    } else {
        vec![Line::from("No data")]
    };
    let prof_widget = Paragraph::new(prof_lines).block(section_block("Profitability"));
    frame.render_widget(prof_widget, chunks[2]);
}
