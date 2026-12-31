use super::{
    safe,
    widgets::{draw_text, section_block},
};
use crate::{
    browser::DataBrowserState,
    links::{Entry, Inspector, Relation},
};
use corpospec_report::links::Kind;
use ratatui::{prelude::*, widgets::*};

fn label(relation: &Relation) -> (&'static str, Color) {
    match relation {
        Relation::Outgoing(_) => ("Outgoing", Color::Cyan),
        Relation::Incoming(_) => ("Incoming", Color::Green),
        Relation::Boundary(kind, _) if kind.broken() => ("Broken", Color::Red),
        Relation::Boundary(Kind::Local, _) => ("Untyped", Color::Yellow),
        Relation::Boundary(Kind::Artifact, _) => ("Artifact", Color::Yellow),
        Relation::Boundary(..) => ("External", Color::Yellow),
    }
}

fn entry_details(index: &Inspector, entry: &Entry) -> String {
    let (direction, _) = label(&entry.relation);
    let fields = entry
        .fields
        .iter()
        .map(|name| safe(name))
        .collect::<Vec<_>>()
        .join("\n");
    match &entry.relation {
        Relation::Outgoing(id) | Relation::Incoming(id) => {
            let other = &index.nodes[*id].record;
            format!(
                "{direction} · {}\n{}\n\nSource fields\n{fields}\n\nEnter follows this record.",
                other.schema,
                safe(&other.path)
            )
        }
        Relation::Boundary(kind, target) => {
            let path = target
                .as_deref()
                .map(|s| format!("\n{}", safe(s)))
                .unwrap_or_default();
            format!(
                "{direction} · {}{path}\n\nSource field\n{fields}\n\nNo typed link to follow.",
                kind.label()
            )
        }
    }
}

fn entry_line(index: &Inspector, entry: &Entry, compact: bool) -> Line<'static> {
    let (direction, color) = label(&entry.relation);
    let name = match entry.relation {
        Relation::Outgoing(i) | Relation::Incoming(i) => {
            let path = &index.nodes[i].record.path;
            if compact {
                path.rsplit('/').next().unwrap_or(path)
            } else {
                path
            }
        }
        Relation::Boundary(kind, _) => kind.label(),
    };
    let first = entry.fields.first().map_or("", String::as_str);
    let count = entry.fields.len();
    let extra = if count > 1 {
        format!(" +{}", count - 1)
    } else {
        String::new()
    };
    Line::from(vec![
        Span::styled(format!("{direction:<9}"), Style::new().fg(color).bold()),
        Span::raw(safe(name).into_owned()),
        Span::styled(
            format!("  {}{extra}", safe(first)),
            Style::new().dark_gray(),
        ),
    ])
}

pub(super) fn draw(frame: &mut Frame, b: &DataBrowserState, area: Rect) {
    let inspector = &b.links;
    let Some((visit, node)) = inspector.current() else {
        let message = inspector.error.as_deref().unwrap_or(
            "Select a registered YAML record or one of its fields. Untyped files, folders and report summaries have no typed links.",
        );
        frame.render_widget(
            Paragraph::new(format!("{}\n\nEsc returns to Data.", safe(message)))
                .block(section_block(" Links unavailable "))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    };
    let (title, cursor, total) = if let Some(field) = visit.field {
        ("Fields", field, node.fields.len())
    } else {
        ("Links", visit.edge, node.entries.len())
    };
    let caption = format!(
        " {title}  {}/{} · {} ",
        (cursor + 1).min(total),
        total,
        node.record.schema
    );
    let outer = section_block(&caption);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let path = safe(&node.record.path);
    let details = if let Some(field) = visit.field {
        if let Some(row) = b
            .rows
            .get(node.fields.start + field)
            .filter(|_| field < total)
        {
            format!("{}\n\n{}", safe(&row.pointer), super::multiline(&row.value))
        } else {
            "No fields recorded.".to_owned()
        }
    } else if let Some(entry) = node.entries.get(cursor) {
        entry_details(inspector, entry)
    } else {
        "No typed links or reference boundaries. Press f to inspect the fields.".into()
    };
    if let Some(scroll) = visit.scroll {
        draw_text(frame, inner, &format!("{path}\n\n{details}"), scroll);
        return;
    }
    let [header, summary, body] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);
    let short = if Span::raw(&*path).width() > header.width as usize {
        format!("…/{}", path.rsplit('/').next().unwrap_or(&path))
    } else {
        path.into_owned()
    };
    frame.render_widget(Paragraph::new(short).bold(), header);
    let boundaries = node.entries.len() - node.outgoing - node.incoming;
    let status = if summary.width < 52 {
        format!(
            "Out {}  In {}  Other {}  ! {}",
            node.outgoing, node.incoming, boundaries, node.broken
        )
    } else {
        format!(
            "Outgoing {}   Incoming {}   Boundaries {}   Broken {}",
            node.outgoing, node.incoming, boundaries, node.broken
        )
    };
    frame.render_widget(
        Paragraph::new(status).fg(if node.broken > 0 {
            Color::Yellow
        } else {
            Color::Cyan
        }),
        summary,
    );
    if total == 0 {
        draw_text(frame, body, &details, 0);
        return;
    }
    let wide = area.width >= 90;
    let [list, preview] = if wide {
        Layout::horizontal([Constraint::Percentage(56), Constraint::Fill(1)]).areas(body)
    } else {
        Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length((body.height / 3).clamp(2, 7)),
        ])
        .areas(body)
    };
    let height = list.height as usize;
    let start = cursor
        .saturating_sub(height / 2)
        .min(total.saturating_sub(height));
    let items = (start..total).take(height).map(|i| {
        let line = if visit.field.is_some() {
            let row = &b.rows[node.fields.start + i];
            let level = row
                .depth
                .saturating_sub(b.rows[node.fields.start].depth)
                .min(6);
            Line::from(vec![
                Span::styled(
                    format!("{}{}  ", "  ".repeat(level), safe(&row.key)),
                    Style::new().cyan(),
                ),
                Span::raw(safe(row.value.lines().next().unwrap_or_default()).into_owned()),
            ])
        } else {
            entry_line(inspector, &node.entries[i], list.width < 42)
        };
        ListItem::new(line)
    });
    frame.render_stateful_widget(
        List::new(items)
            .highlight_style(Style::new().black().on_cyan().bold())
            .highlight_symbol("› "),
        list,
        &mut ListState::default().with_selected(Some(cursor - start)),
    );
    let divider = if wide {
        Borders::LEFT
    } else if preview.height > 2 {
        Borders::TOP
    } else {
        Borders::NONE
    };
    let pane = Block::new()
        .borders(divider)
        .border_style(Style::new().dark_gray());
    let text_area = pane.inner(preview);
    frame.render_widget(pane, preview);
    draw_text(frame, text_area, &details, 0);
}
