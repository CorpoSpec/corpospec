use ratatui::prelude::*;
use ratatui::widgets::*;

/// Compact amount. Panels state the currency once.
pub fn format_currency(value: f64) -> String {
    let abs = value.abs();
    let sign = if value < 0.0 { "-" } else { "" };
    if abs >= 1_000_000.0 {
        format!("{}{:.1}M", sign, abs / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{}{:.0}k", sign, abs / 1_000.0)
    } else {
        format!("{}{:.0}", sign, abs)
    }
}

/// Format a percentage value.
pub fn format_pct(value: f64) -> String {
    format!("{:.1}%", value)
}

/// Create a centered rectangle overlay (for popups, help screens).
pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

/// Create a section block with title.
pub fn section_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(
            title,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))
}

/// Keep long paths, field values and diagnostics readable, including wide glyphs.
/// A resize or reaching the last page must never produce a blank pane.
pub(super) fn draw_text(frame: &mut Frame, area: Rect, text: &str, offset: u16) {
    if area.is_empty() {
        return;
    }
    let mut lines = Vec::new();
    // Long descriptions and grouped reference fields can be far larger than
    // the viewport. Only wrap through the requested page.
    let page_end = offset as usize + area.height as usize;
    'source: for line in text.lines() {
        if lines.len() == page_end {
            break;
        }
        let mut part = String::new();
        let mut width = 0;
        for g in Line::raw(line).styled_graphemes(Style::new()) {
            let w = Span::raw(g.symbol).width();
            if width + w > area.width as usize {
                lines.push(Line::from(std::mem::take(&mut part)));
                if lines.len() == page_end {
                    break 'source;
                }
                width = 0;
            }
            width += w;
            part.push_str(g.symbol);
        }
        lines.push(Line::from(part));
    }
    let scroll = (offset as usize).min(lines.len().saturating_sub(area.height as usize));
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), area);
}
