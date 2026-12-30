use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, InputMode};

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // Round Terms
            Constraint::Min(8),    // Cap Tables
            Constraint::Length(5), // Ownership bars
        ])
        .split(area);

    draw_round_terms(frame, app, chunks[0]);
    draw_cap_tables(frame, app, chunks[1]);
    draw_ownership_bars(frame, app, chunks[2]);
}

fn draw_round_terms(frame: &mut Frame, app: &App, area: Rect) {
    let editing = app.input_mode == InputMode::Editing;
    let active = app.dilution.active_field;

    let selected_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD);
    let editing_style = Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    let cursor_style = Style::default().fg(Color::Black).bg(Color::Yellow);
    let normal_style = Style::default();

    let field_spans = |idx: usize, text: &str, prefix: &str, suffix: &str| -> Vec<Span> {
        let is_active = active == idx;
        let is_editing = editing && is_active;

        let base_style = if is_editing {
            editing_style
        } else if is_active {
            selected_style
        } else {
            normal_style
        };

        let mut spans = vec![Span::raw(prefix.to_string())];

        if is_editing {
            let cursor_pos = app.dilution.cursor_pos.min(text.len());
            let before = &text[..cursor_pos];
            let after = &text[cursor_pos..];

            spans.push(Span::styled(before.to_string(), base_style));
            // Cursor block: show char under cursor or a space if at end
            if after.is_empty() {
                spans.push(Span::styled(" ", cursor_style));
            } else {
                let (cursor_char, rest) = after.split_at(1);
                spans.push(Span::styled(cursor_char.to_string(), cursor_style));
                spans.push(Span::styled(rest.to_string(), base_style));
            }
            spans.push(Span::styled(suffix.to_string(), base_style));
        } else {
            spans.push(Span::styled(format!("{}{}", text, suffix), base_style));
        }

        spans
    };

    let lines = vec![
        Line::from(field_spans(
            0,
            &app.dilution.investment,
            "Investment:  $",
            "",
        )),
        Line::from(field_spans(
            1,
            &app.dilution.pre_money,
            "Pre-money:   $",
            "",
        )),
        Line::from(field_spans(
            2,
            &app.dilution.option_pool,
            "Option Pool:  ",
            "%",
        )),
    ];
    let hint = if editing {
        " (Enter: confirm, Esc: cancel, Arrows: navigate)"
    } else {
        " (Up/Down: select, Enter: edit)"
    };
    let title = format!("Round Terms{}", hint);
    let widget = Paragraph::new(lines).block(section_block(&title));
    frame.render_widget(widget, area);
}

fn draw_cap_tables(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Before
    let before_header = Row::new(vec!["Stakeholder", "Shares", "%"]).style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    let before_rows = if let Some(ref scenario) = app.dilution.scenario {
        let total = scenario.total_outstanding.max(1) as f64;
        vec![
            Row::new(vec![
                Cell::from("Founder"),
                Cell::from(format!("{:>12}", scenario.founder_shares)),
                Cell::from(format_pct(scenario.founder_shares as f64 / total * 100.0)),
            ]),
            Row::new(vec![
                Cell::from("Pool"),
                Cell::from(format!("{:>12}", scenario.option_pool_shares)),
                Cell::from(format_pct(
                    scenario.option_pool_shares as f64 / total * 100.0,
                )),
            ]),
            Row::new(vec![
                Cell::from("Total"),
                Cell::from(format!("{:>12}", scenario.total_outstanding)),
                Cell::from("100.0"),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD)),
        ]
    } else {
        vec![Row::new(vec![Cell::from("No data")])]
    };
    let before_table = Table::new(
        before_rows,
        [
            Constraint::Length(14),
            Constraint::Length(14),
            Constraint::Length(8),
        ],
    )
    .header(before_header)
    .block(section_block("Cap Table Before"));
    frame.render_widget(before_table, cols[0]);

    // After
    let after_header = Row::new(vec!["Stakeholder", "Shares", "%"]).style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    let after_rows = if let Some(ref result) = app.dilution.result {
        let scenario = app
            .dilution
            .scenario
            .as_ref()
            .expect("invariant: dilution.result is only Some after recompute_dilution succeeds, which early-returns when scenario is None");
        vec![
            Row::new(vec![
                Cell::from("Founder"),
                Cell::from(format!("{:>12}", scenario.founder_shares)),
                Cell::from(format_pct(result.founder_ownership_pct)),
            ]),
            Row::new(vec![
                Cell::from("Investors"),
                Cell::from(format!("{:>12}", result.new_investor_shares)),
                Cell::from(format_pct(result.investor_ownership_pct)),
            ]),
            Row::new(vec![
                Cell::from("Option Pool"),
                Cell::from(format!("{:>12}", result.new_option_pool_shares)),
                Cell::from(format_pct(result.option_pool_pct)),
            ]),
            Row::new(vec![
                Cell::from("Total"),
                Cell::from(format!("{:>12}", result.total_post_round_shares)),
                Cell::from("100.0"),
            ])
            .style(Style::default().add_modifier(Modifier::BOLD)),
        ]
    } else {
        vec![Row::new(vec![Cell::from("Enter round terms")])]
    };
    let after_table = Table::new(
        after_rows,
        [
            Constraint::Length(14),
            Constraint::Length(14),
            Constraint::Length(8),
        ],
    )
    .header(after_header)
    .block(section_block("Cap Table After"));
    frame.render_widget(after_table, cols[1]);
}

fn draw_ownership_bars(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(ref result) = app.dilution.result {
        let items = [
            ("Founder", result.founder_ownership_pct, Color::Green),
            ("Investor", result.investor_ownership_pct, Color::Blue),
            ("Pool", result.option_pool_pct, Color::Yellow),
        ];

        let lines: Vec<Line> = items
            .iter()
            .map(|(name, pct, color)| {
                let bar_width = (*pct * 0.4) as usize; // scale to ~40 chars
                let bar: String = "\u{2588}".repeat(bar_width);
                Line::from(vec![
                    Span::raw(format!("{:<10}", name)),
                    Span::styled(bar, Style::default().fg(*color)),
                    Span::raw(format!(" {}", format_pct(*pct))),
                ])
            })
            .collect();

        let widget = Paragraph::new(lines).block(section_block("Ownership"));
        frame.render_widget(widget, area);
    } else {
        let widget = Paragraph::new("No dilution data").block(section_block("Ownership"));
        frame.render_widget(widget, area);
    }
}
