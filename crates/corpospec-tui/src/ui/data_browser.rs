use super::{multiline, safe, widgets::section_block};
use crate::{
    app::App,
    browser::{DataBrowserState, Row},
};
use ratatui::prelude::*;
use ratatui::widgets::*;

pub(super) fn field_details(b: &DataBrowserState, row: &Row, path: &str) -> String {
    let context = b
        .context(row)
        .map_or_else(String::new, |s| format!("{}\n", safe(s)));
    format!("{context}{}\n\n{}", safe(path), multiline(&row.value))
}

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let b = &app.data_browser;
    if b.links.active {
        super::links::draw(frame, b, area);
        return;
    }
    let total = b.visible.len();
    let label = match &b.query {
        Some(q) if total == 1 => format!(" /{q}_   1 match "),
        Some(q) => format!(" /{q}_   {total} matches "),
        None => format!(" Data  {} of {total} ", (b.cursor + 1).min(total)),
    };
    let outer = section_block(&label);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let Some(row) = b.selected() else {
        let text = if b.query.is_some() {
            "No matches. Backspace to edit or Esc to return."
        } else {
            app.load_error
                .as_deref()
                .unwrap_or("No data. Press r to reload.")
        };
        frame.render_widget(Paragraph::new(safe(text)).wrap(Wrap { trim: true }), inner);
        return;
    };
    let wide = area.width >= 96;
    let parts = if b.reading {
        [Rect::default(), inner]
    } else if wide {
        Layout::horizontal([Constraint::Percentage(50), Constraint::Fill(1)]).areas(inner)
    } else {
        Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length((inner.height / 3).clamp(3, 8)),
        ])
        .areas(inner)
    };
    if !b.reading {
        let height = parts[0].height as usize;
        let start = b
            .cursor
            .saturating_sub(height / 2)
            .min(total.saturating_sub(height));
        let list = b
            .visible
            .iter()
            .enumerate()
            .skip(start)
            .take(height)
            .map(|(i, &idx)| {
                let r = &b.rows[idx];
                let marker = if !r.branch {
                    "  "
                } else if b.expanded.contains(&r.pointer) {
                    "▾ "
                } else {
                    "▸ "
                };
                let padding = if b.query.is_some() {
                    0
                } else {
                    (r.depth * 2).min(12)
                };
                let mut item = format!(
                    "{}{marker}{}  {}",
                    " ".repeat(padding),
                    safe(&r.key),
                    safe(r.preview())
                );
                if b.query.is_some() {
                    let context = r
                        .pointer
                        .split('/')
                        .find(|s| s.ends_with(".yaml") || s.ends_with(".md"))
                        .unwrap_or_else(|| r.pointer.split('/').nth(1).unwrap_or_default());
                    item.push_str(&format!("  · {}", safe(context)));
                }
                let style = if i == b.cursor {
                    Style::new().black().on_cyan().bold()
                } else if r.branch {
                    Style::new().cyan()
                } else {
                    Style::new().gray()
                };
                ListItem::new(item).style(style)
            });
        frame.render_widget(List::new(list), parts[0]);
    }
    if b.reading {
        super::widgets::draw_text(
            frame,
            parts[1],
            &field_details(b, row, &row.pointer),
            b.scroll,
        );
        return;
    }
    let mut details = Vec::new();
    if let Some(value) = b.context(row) {
        details.push(Line::styled(safe(value), Style::new().cyan().bold()));
    }
    details.push(Line::styled(safe(&row.pointer), Style::new().yellow()));
    if row.branch {
        details.push(Line::from(format!(
            "{} entries",
            row.value.trim_matches(['{', '}', '[', ']'])
        )));
    } else {
        details.extend(
            row.value
                .lines()
                .take(parts[1].height as usize)
                .map(|s| Line::from(safe(s))),
        );
    }
    let edge = if wide { Borders::LEFT } else { Borders::TOP };
    let pane = Paragraph::new(details)
        .wrap(Wrap { trim: false })
        .scroll((b.scroll, 0));
    {
        frame.render_widget(
            pane.block(
                Block::new()
                    .borders(edge)
                    .border_style(Style::new().dark_gray())
                    .padding(Padding::horizontal(1)),
            ),
            parts[1],
        );
    }
}

pub fn path_at_cursor(app: &App) -> Option<String> {
    let b = &app.data_browser;
    if b.links.active {
        return b
            .rows
            .get(b.links.selected_field()?)
            .map(|r| r.pointer.clone());
    }
    b.selected().map(|r| r.pointer.clone())
}
