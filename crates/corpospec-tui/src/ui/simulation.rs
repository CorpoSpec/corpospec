use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Controls
            Constraint::Min(10),   // Chart + Table
            Constraint::Length(6), // Events
        ])
        .split(area);

    draw_controls(frame, app, chunks[0]);
    draw_chart_and_table(frame, app, chunks[1]);
    draw_events(frame, app, chunks[2]);

    if app.simulation.show_event_form {
        draw_event_form(frame, app);
    }
}

fn draw_controls(frame: &mut Frame, app: &App, area: Rect) {
    let baseline_info = if let Some(ref result) = app.simulation.result {
        let burn = if !result.months.is_empty() {
            result.months[0].burn_rate
        } else {
            0.0
        };
        let rev = if !result.months.is_empty() {
            result.months[0].revenue
        } else {
            0.0
        };
        let zero_str = result
            .zero_cash_month
            .map(|m| format!("Zero: mo {}", m))
            .unwrap_or_else(|| "No zero-cash".to_string());
        let cash = app.baseline.as_ref().map(|b| b.cash).unwrap_or(0.0);
        format!(
            "Horizon: {} mo | Cash: {} | Burn: {}/mo | Rev: {}/mo | {} | Events: {}",
            app.simulation.horizon,
            format_currency(cash),
            format_currency(burn),
            format_currency(rev),
            zero_str,
            app.simulation.events.len(),
        )
    } else if let Some(ref b) = app.baseline {
        format!(
            "Horizon: {} mo | Cash: {} | Rev: {}/mo | Exp: {}/mo | Events: {}",
            app.simulation.horizon,
            format_currency(b.cash),
            format_currency(b.monthly_revenue),
            format_currency(b.monthly_expenses),
            app.simulation.events.len(),
        )
    } else {
        "No baseline data".to_string()
    };
    let widget = Paragraph::new(baseline_info).block(section_block(
        "Controls (h/l: horizon, e: add event, d: delete)",
    ));
    frame.render_widget(widget, area);
}

fn draw_chart_and_table(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    // Cash Position Chart
    if let Some(ref result) = app.simulation.result {
        let cash_data: Vec<(f64, f64)> = result
            .months
            .iter()
            .map(|m| (m.month as f64, m.cash_position))
            .collect();

        let rev_data: Vec<(f64, f64)> = result
            .months
            .iter()
            .map(|m| (m.month as f64, m.revenue))
            .collect();

        let exp_data: Vec<(f64, f64)> = result
            .months
            .iter()
            .map(|m| (m.month as f64, m.expenses))
            .collect();

        // Calculate Y bounds across all datasets
        let all_values = cash_data
            .iter()
            .map(|(_, v)| *v)
            .chain(rev_data.iter().map(|(_, v)| *v))
            .chain(exp_data.iter().map(|(_, v)| *v));
        let max_y = all_values
            .clone()
            .fold(f64::NEG_INFINITY, f64::max)
            .max(1.0);
        let min_y = all_values.fold(f64::INFINITY, f64::min).min(0.0);

        let mut datasets = vec![
            Dataset::default()
                .name("Cash")
                .marker(symbols::Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(Color::Cyan))
                .data(&cash_data),
        ];

        let has_revenue = result.total_revenue > 0.0;
        if has_revenue {
            datasets.push(
                Dataset::default()
                    .name("Revenue")
                    .marker(symbols::Marker::Braille)
                    .graph_type(GraphType::Line)
                    .style(Style::default().fg(Color::Green))
                    .data(&rev_data),
            );
        }

        datasets.push(
            Dataset::default()
                .name("Expenses")
                .marker(symbols::Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(Color::Red))
                .data(&exp_data),
        );

        let zero_str = result
            .zero_cash_month
            .map(|m| format!("Zero: mo {}", m))
            .unwrap_or_else(|| "No zero-cash".to_string());
        let chart_title = format!("Cash Position | {}", zero_str);

        let chart = Chart::new(datasets)
            .block(section_block(&chart_title))
            .x_axis(
                Axis::default()
                    .title("Month")
                    .bounds([0.0, app.simulation.horizon as f64])
                    .labels(vec![
                        Line::from("0"),
                        Line::from(format!("{}", app.simulation.horizon / 2)),
                        Line::from(format!("{}", app.simulation.horizon)),
                    ]),
            )
            .y_axis(
                Axis::default()
                    .title("$")
                    .bounds([min_y, max_y])
                    .labels(vec![
                        Line::from(format_currency(min_y)),
                        Line::from(format_currency(max_y / 2.0)),
                        Line::from(format_currency(max_y)),
                    ]),
            );
        frame.render_widget(chart, cols[0]);
    } else {
        let placeholder =
            Paragraph::new("No simulation data").block(section_block("Cash Position"));
        frame.render_widget(placeholder, cols[0]);
    }

    // Projections Table
    if let Some(ref result) = app.simulation.result {
        let total = result.months.len();
        let scroll_indicator = if total > 0 {
            format!(
                "Projections [{}/{}]",
                app.simulation.selected_row + 1,
                total
            )
        } else {
            "Projections".to_string()
        };

        let header = Row::new(vec![
            "Mo", "Revenue", "Expenses", "Net", "Cash", "Burn", "HC",
        ])
        .style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        );

        let rows: Vec<Row> = result
            .months
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let selected = i == app.simulation.selected_row;
                let row_style = if m.cash_position <= 0.0 {
                    Style::default().fg(Color::Red)
                } else if m.net_income < 0.0 {
                    Style::default().fg(Color::DarkGray)
                } else {
                    Style::default().fg(Color::Green)
                };
                let row_style = if selected {
                    row_style.add_modifier(Modifier::BOLD).bg(Color::DarkGray)
                } else {
                    row_style
                };
                Row::new(vec![
                    Cell::from(format!("{:>3}", m.month)),
                    Cell::from(format_currency(m.revenue)),
                    Cell::from(format_currency(m.expenses)),
                    Cell::from(format_currency(m.net_income)),
                    Cell::from(format_currency(m.cash_position)),
                    Cell::from(format_currency(m.burn_rate)),
                    Cell::from(format!("{}", m.headcount)),
                ])
                .style(row_style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(4),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(4),
            ],
        )
        .header(header)
        .block(section_block(&scroll_indicator));

        frame.render_widget(table, cols[1]);
    } else {
        let placeholder = Paragraph::new("No data").block(section_block("Projections"));
        frame.render_widget(placeholder, cols[1]);
    }
}

fn draw_events(frame: &mut Frame, app: &App, area: Rect) {
    let event_lines: Vec<Line> = if app.simulation.events.is_empty() {
        vec![Line::from("(none) -- press 'e' to add event")]
    } else {
        app.simulation
            .events
            .iter()
            .enumerate()
            .map(|(i, evt)| {
                let selected = i == app.simulation.selected_row;
                let prefix = if selected { "> " } else { "  " };
                let desc = match evt {
                    corpospec_ontology::SimulationEvent::CapitalInjection { month, amount } => {
                        format!(
                            "{}Mo {}: Capital Injection {}",
                            prefix,
                            month,
                            format_currency(*amount)
                        )
                    }
                    corpospec_ontology::SimulationEvent::Hire {
                        month,
                        role,
                        monthly_salary,
                    } => {
                        format!(
                            "{}Mo {}: Hire {} ({}/mo)",
                            prefix,
                            month,
                            role,
                            format_currency(*monthly_salary)
                        )
                    }
                    corpospec_ontology::SimulationEvent::RevenueStart {
                        month,
                        monthly,
                        growth_rate,
                    } => {
                        format!(
                            "{}Mo {}: Revenue Start {}/mo ({:.0}% growth)",
                            prefix,
                            month,
                            format_currency(*monthly),
                            growth_rate * 100.0
                        )
                    }
                    corpospec_ontology::SimulationEvent::OneTimeExpense {
                        month,
                        amount,
                        description,
                    } => {
                        let desc_str = description.as_deref().unwrap_or("");
                        format!(
                            "{}Mo {}: Expense {} {}",
                            prefix,
                            month,
                            format_currency(*amount),
                            desc_str
                        )
                    }
                };
                let style = if selected {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                };
                Line::styled(desc, style)
            })
            .collect()
    };

    let events_widget =
        Paragraph::new(event_lines).block(section_block("Events (e: add, d: delete)"));
    frame.render_widget(events_widget, area);
}

fn draw_event_form(frame: &mut Frame, app: &App) {
    let area = centered_rect(50, 40, frame.area());
    frame.render_widget(Clear, area);

    let form = &app.simulation.event_form;
    let labels = form.field_labels();
    let mut lines = vec![
        Line::from(vec![
            Span::raw("Type: ["),
            Span::styled(
                form.event_type_label(),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("] (</>: cycle)"),
        ]),
        Line::from(""),
    ];

    for (i, label) in labels.iter().enumerate() {
        let active = i == form.active_field;
        let value = &form.fields[i];
        let style = if active {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let cursor = if active { "_" } else { "" };
        lines.push(Line::from(vec![
            Span::styled(format!("{}: ", label), style),
            Span::styled(format!("{}{}", value, cursor), style),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("[Tab: next] [Enter: save] [Esc: cancel]"));

    let widget = Paragraph::new(lines).block(section_block("Add Event"));
    frame.render_widget(widget, area);
}
