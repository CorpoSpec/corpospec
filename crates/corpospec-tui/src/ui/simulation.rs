use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let sim = &app.simulation;
    let Some(result) = &sim.result else {
        frame.render_widget(
            Paragraph::new("No projection. Review the financial inputs.").wrap(Wrap { trim: true }),
            area,
        );
        return;
    };
    let event_height = if sim.events.is_empty() {
        0
    } else if area.height < 14 {
        3
    } else {
        5
    };
    let [header, content, events] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(event_height),
    ])
    .areas(area);
    let depletion = result
        .zero_cash_month
        .map_or("Cash stays positive".to_string(), |m| {
            format!("Depleted in month {m}")
        });
    let staff = sim.headcount_source.map_or_else(
        || "New hires only".to_owned(),
        |s| format!("Staff from {s}"),
    );
    frame.render_widget(
        Paragraph::new(format!(
            " {}  ·  {} mo  ·  {depletion}  ·  {staff}",
            app.currency, sim.horizon
        ))
        .bold(),
        header,
    );
    let table_area = if !sim.table_only && area.width >= 80 && content.height >= 10 {
        let [chart, table] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(if area.width < 108 { 37 } else { 62 }),
        ])
        .areas(content);
        draw_chart(frame, app, chart, result);
        table
    } else {
        content
    };
    let wide = table_area.width >= 61;
    let staff = if sim.headcount_source.is_some() {
        "Staff"
    } else {
        "Hires"
    };
    let header = if wide {
        vec!["Mo", "Cash", "Burn", "Revenue", "Costs", "Net", staff]
    } else {
        vec!["Mo", "Cash", "Burn", staff]
    };
    let rows = result.months.iter().map(|m| {
        let mut cells = vec![
            m.month.to_string(),
            format_currency(m.cash_position),
            format_currency(m.burn_rate),
        ];
        if wide {
            cells.extend([
                format_currency(m.revenue),
                format_currency(m.expenses),
                format_currency(m.net_income),
            ]);
        }
        cells.push(m.headcount.to_string());
        Row::new(cells).style(if m.cash_position <= 0.0 {
            Style::new().red()
        } else {
            Style::new()
        })
    });
    let widths = if wide {
        vec![4, 9, 9, 9, 8, 8, 5]
    } else {
        vec![4, 8, 8, 5]
    };
    let title = format!(" Monthly projection · {} ", app.currency);
    let table = Table::new(rows, widths.into_iter().map(Constraint::Length))
        .header(Row::new(header).yellow().bold())
        .row_highlight_style(Style::new().black().on_cyan().bold())
        .block(section_block(&title));
    let mut state = TableState::default().with_selected(Some(sim.selected_row));
    frame.render_stateful_widget(table, table_area, &mut state);
    if event_height > 0 {
        draw_events(frame, app, events);
    }
    if sim.show_event_form {
        draw_event_form(frame, app);
    }
}

fn draw_chart(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    result: &corpospec_ontology::SimulationOutput,
) {
    let points: Vec<_> = result
        .months
        .iter()
        .map(|m| (m.month as f64, m.cash_position))
        .collect();
    let low = points.iter().map(|p| p.1).fold(0.0, f64::min);
    let high = points.iter().map(|p| p.1).fold(1.0, f64::max);
    let last = points.len().saturating_sub(1).max(1);
    let label = format!(" Closing cash · {} ", app.currency);
    let chart = Chart::new(vec![
        Dataset::default()
            .marker(symbols::Marker::Braille)
            .graph_type(GraphType::Line)
            .cyan()
            .data(&points),
    ])
    .block(section_block(&label))
    .x_axis(
        Axis::default()
            .bounds([0., last as f64])
            .labels(["0".into(), last.to_string()]),
    )
    .y_axis(Axis::default().bounds([low, high]).labels([
        format_currency(low),
        format_currency(low.midpoint(high)),
        format_currency(high),
    ]));
    frame.render_widget(chart, area);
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
                let selected = Some(i) == app.simulation.selected_event;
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

    let events_widget = Paragraph::new(event_lines)
        .scroll((
            app.simulation
                .selected_event
                .unwrap_or(0)
                .saturating_sub(area.height.saturating_sub(3) as usize) as u16,
            0,
        ))
        .block(section_block(" Events · Tab to switch "));
    frame.render_widget(events_widget, area);
}

fn draw_event_form(frame: &mut Frame, app: &App) {
    let area = if frame.area().height < 18 || frame.area().width < 60 {
        frame.area()
    } else {
        centered_rect(75, 65, frame.area())
    };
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
            Span::raw("] (← →)"),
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

    let widget = Paragraph::new(lines).block(section_block(" Add event · months start at 0 "));
    frame.render_widget(widget, area);
}
