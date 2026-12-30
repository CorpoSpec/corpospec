use ratatui::prelude::*;
use ratatui::widgets::*;

use super::widgets::section_block;
use crate::app::App;

/// Draw the DataBrowser screen — a navigable JSON tree of CompanyData.
pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = section_block("Data Browser");

    let data = match &app.data {
        Some(d) => d,
        None => {
            let msg = Paragraph::new("No data loaded. Press 'r' to reload.")
                .block(block)
                .style(Style::default().fg(Color::DarkGray));
            frame.render_widget(msg, area);
            return;
        }
    };

    let json = match serde_json::to_value(data) {
        Ok(v) => v,
        Err(e) => {
            let msg = Paragraph::new(format!("Serialization error: {}", e))
                .block(block)
                .style(Style::default().fg(Color::Red));
            frame.render_widget(msg, area);
            return;
        }
    };

    let state = &app.data_browser;
    let mut lines: Vec<Line> = Vec::new();
    render_value(&json, "", 0, state, &mut lines);

    let visible_height = area.height.saturating_sub(2) as usize; // block borders
    let total = lines.len();
    let offset = state.scroll as usize;

    // Clamp scroll
    let effective_offset = offset.min(total.saturating_sub(visible_height));

    let display_lines: Vec<Line> = lines
        .into_iter()
        .skip(effective_offset)
        .take(visible_height)
        .enumerate()
        .map(|(i, line)| {
            let abs_idx = effective_offset + i;
            if abs_idx == state.cursor as usize {
                // Highlight cursor line
                Line::from(
                    line.spans
                        .into_iter()
                        .map(|s| s.style(Style::default().bg(Color::DarkGray).fg(Color::White)))
                        .collect::<Vec<_>>(),
                )
            } else {
                line
            }
        })
        .collect();

    let paragraph = Paragraph::new(display_lines).block(
        block.title_bottom(
            Line::from(format!(
                " {}/{} | j/k:nav Enter:expand /:search ",
                (state.cursor as usize).min(total.saturating_sub(1)) + 1,
                total,
            ))
            .right_aligned(),
        ),
    );

    frame.render_widget(paragraph, area);
}

/// Recursively render a JSON value into styled Lines.
fn render_value(
    value: &serde_json::Value,
    key: &str,
    depth: usize,
    state: &crate::app::DataBrowserState,
    out: &mut Vec<Line<'static>>,
) {
    let indent = "  ".repeat(depth);
    let path = key.to_string();

    match value {
        serde_json::Value::Object(map) => {
            let collapsed = !state.expanded.contains(&path);
            let prefix = if collapsed { "▸ " } else { "▾ " };
            let label = if key.is_empty() {
                format!("{}{}{{{} fields}}", indent, prefix, map.len())
            } else {
                let short_key = key.rsplit('.').next().unwrap_or(key);
                format!(
                    "{}{}{}: {{{} fields}}",
                    indent,
                    prefix,
                    short_key,
                    map.len()
                )
            };
            out.push(Line::from(Span::styled(
                label,
                Style::default().fg(Color::Cyan),
            )));

            if !collapsed {
                for (k, v) in map {
                    let child_path = if key.is_empty() {
                        k.clone()
                    } else {
                        format!("{}.{}", key, k)
                    };
                    render_value(v, &child_path, depth + 1, state, out);
                }
            }
        }
        serde_json::Value::Array(arr) => {
            let collapsed = !state.expanded.contains(&path);
            let prefix = if collapsed { "▸ " } else { "▾ " };
            let short_key = key.rsplit('.').next().unwrap_or(key);
            let label = format!("{}{}{}  [{} items]", indent, prefix, short_key, arr.len());
            out.push(Line::from(Span::styled(
                label,
                Style::default().fg(Color::Yellow),
            )));

            if !collapsed {
                for (i, v) in arr.iter().enumerate() {
                    let child_path = format!("{}[{}]", key, i);
                    render_value(v, &child_path, depth + 1, state, out);
                }
            }
        }
        serde_json::Value::String(s) => {
            let short_key = key.rsplit('.').next().unwrap_or(key);
            let display = if s.len() > 80 {
                format!("{}...", &s[..77])
            } else {
                s.clone()
            };
            out.push(Line::from(vec![
                Span::styled(
                    format!("{}{}: ", indent, short_key),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled(
                    format!("\"{}\"", display),
                    Style::default().fg(Color::Green),
                ),
            ]));
        }
        serde_json::Value::Number(n) => {
            let short_key = key.rsplit('.').next().unwrap_or(key);
            out.push(Line::from(vec![
                Span::styled(
                    format!("{}{}: ", indent, short_key),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled(n.to_string(), Style::default().fg(Color::Magenta)),
            ]));
        }
        serde_json::Value::Bool(b) => {
            let short_key = key.rsplit('.').next().unwrap_or(key);
            out.push(Line::from(vec![
                Span::styled(
                    format!("{}{}: ", indent, short_key),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled(b.to_string(), Style::default().fg(Color::Blue)),
            ]));
        }
        serde_json::Value::Null => {
            let short_key = key.rsplit('.').next().unwrap_or(key);
            out.push(Line::from(vec![
                Span::styled(
                    format!("{}{}: ", indent, short_key),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled("null", Style::default().fg(Color::DarkGray)),
            ]));
        }
    }
}

/// Get the path of the line at cursor position.
pub fn path_at_cursor(app: &App) -> Option<String> {
    let data = app.data.as_ref()?;
    let json = serde_json::to_value(data).ok()?;
    let state = &app.data_browser;
    let mut paths: Vec<String> = Vec::new();
    collect_paths(&json, "", state, &mut paths);
    paths.get(state.cursor as usize).cloned()
}

fn collect_paths(
    value: &serde_json::Value,
    key: &str,
    state: &crate::app::DataBrowserState,
    out: &mut Vec<String>,
) {
    let path = key.to_string();
    out.push(path.clone());

    match value {
        serde_json::Value::Object(map) if state.expanded.contains(&path) => {
            for (k, v) in map {
                let child_path = if key.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", key, k)
                };
                collect_paths(v, &child_path, state, out);
            }
        }
        serde_json::Value::Array(arr) if state.expanded.contains(&path) => {
            for (i, v) in arr.iter().enumerate() {
                let child_path = format!("{}[{}]", key, i);
                collect_paths(v, &child_path, state, out);
            }
        }
        _ => {}
    }
}
