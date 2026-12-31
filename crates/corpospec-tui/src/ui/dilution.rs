use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, InputMode};

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let d = &app.dilution;
    let mut notes = Vec::new();
    if let Some((id, excess)) = d.overissued.first() {
        let short = id.rsplit('/').next().unwrap_or(id);
        let more = if d.overissued.len() > 1 {
            " · 6 all classes"
        } else {
            ""
        };
        notes.push(Line::styled(
            format!(" {short} authorization shortfall {excess}{more}"),
            Style::new().red().bold(),
        ));
    }
    if let Some(r) = &d.result {
        let gap = d
            .overissued
            .iter()
            .map(|(_, n)| u128::from(*n))
            .sum::<u128>()
            + u128::from(r.new_investor_shares)
            + u128::from(r.new_option_pool_shares);
        if gap > 0 {
            notes.push(Line::styled(
                format!(" Authorize {gap} shares to cover shortfalls and new classes"),
                Style::new().yellow(),
            ));
        }
    }
    if area.height >= 16 {
        notes.push(Line::raw(
            " Outstanding shares only. Excludes treasury, options, convertibles and reserves.",
        ));
    }
    let [terms, warnings, ownership] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Length(notes.len() as u16),
        Constraint::Fill(1),
    ])
    .areas(area);
    draw_round_terms(frame, app, terms);
    frame.render_widget(Paragraph::new(notes), warnings);
    let (Some(s), Some(r)) = (&d.scenario, &d.result) else {
        frame.render_widget(
            Paragraph::new("Check the proposed terms.").block(section_block("Ownership")),
            ownership,
        );
        return;
    };
    let total = s.total_outstanding;
    let other = total
        .saturating_sub(s.founder_shares)
        .saturating_sub(s.option_pool_shares);
    let pool = s.option_pool_shares + r.new_option_pool_shares;
    let wide = area.width >= 64;
    let fields = [
        (
            "Founder",
            s.founder_shares,
            s.founder_shares,
            r.founder_ownership_pct,
        ),
        ("Existing", other, other, r.other_pct),
        (
            "Investor",
            0,
            r.new_investor_shares,
            r.investor_ownership_pct,
        ),
        ("Pool", s.option_pool_shares, pool, r.option_pool_pct),
        ("Total", total, r.total_post_round_shares, 100.),
    ];
    let rows = fields.into_iter().map(|(name, before, after, pct)| {
        let mut row = vec![Cell::from(name)];
        if wide {
            row.extend([
                Cell::from(before.to_string()),
                Cell::from(after.to_string()),
            ]);
        }
        row.push(Cell::from(format_pct(
            before as f64 / total.max(1) as f64 * 100.0,
        )));
        row.push(Cell::from(format_pct(pct)));
        let count = (pct.clamp(0., 100.)
            * f64::from(area.width.saturating_sub(if wide { 61 } else { 31 }))
            / 100.) as usize;
        row.push(Cell::from("█".repeat(count)).cyan());
        Row::new(row)
    });
    let mut header = vec!["Holder"];
    let mut widths = vec![Constraint::Length(9)];
    if wide {
        header.extend(["Old shares", "New total"]);
        widths.extend([Constraint::Length(14); 2]);
    }
    header.extend(["Before", "After", ""]);
    widths.extend([
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Fill(1),
    ]);
    let title = if app.input_mode == InputMode::Editing {
        " Last saved ownership "
    } else {
        " Ownership after investment "
    };
    let table = Table::new(rows, widths)
        .header(Row::new(header).yellow().bold())
        .block(section_block(title));
    frame.render_widget(table, ownership);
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
            "Investment:   ",
            "",
        )),
        Line::from(field_spans(
            1,
            &app.dilution.pre_money,
            "Pre-money:    ",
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
    let title = format!(" Round terms · {}{}", app.equity_note, hint);
    let widget = Paragraph::new(lines).block(section_block(&title));
    frame.render_widget(widget, area);
}
