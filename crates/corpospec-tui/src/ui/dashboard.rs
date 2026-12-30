use super::widgets::*;
use crate::app::App;
use ratatui::prelude::*;
use ratatui::widgets::*;

/// One active panel on compact terminals, all six at a glance on larger ones.
pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let Some(data) = &app.data else {
        frame.render_widget(
            Paragraph::new("No company loaded. Press r to reload."),
            area,
        );
        return;
    };
    let active = app.dashboard.active_panel;
    let docs = &app.data_browser.documents;
    let [header, grid] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    let company = data.manifest.company_id.as_str();
    let summary = if app.data_browser.excluded + app.data_browser.unmapped > 0 {
        format!(
            " {company}   {} YAML   {} invalid   {} unmapped   7 validate",
            docs.values().sum::<usize>(),
            app.data_browser.excluded,
            app.data_browser.unmapped
        )
    } else {
        format!(
            " {company}   {} YAML files   {} decisions   {} team records",
            docs.values().sum::<usize>(),
            data.governance.decisions.len(),
            data.people.team.len()
        )
    };
    frame.render_widget(Paragraph::new(summary).bold(), header);
    let compact = area.width < 74 || area.height < 19;
    let wide = Layout::vertical([Constraint::Fill(1); 3]).split(grid);
    for (i, title) in [
        "Company",
        "Financials",
        "Checks",
        "YAML by folder",
        "People",
        "Decisions",
    ]
    .iter()
    .enumerate()
    {
        if compact && i != active {
            continue;
        }
        let area = if compact {
            grid
        } else {
            Layout::horizontal([Constraint::Fill(1); 2]).split(wide[i / 2])[i % 2]
        };
        let height = area.height.saturating_sub(2) as usize;
        let mut lines = Vec::new();
        match i {
            0 => {
                if let Some(e) = data.entities.first() {
                    lines.push(Line::styled(
                        e.legal_name.as_str(),
                        Style::new().white().bold(),
                    ));
                    lines.push(Line::from(format!(
                        "{:?}  ·  {:?}",
                        e.entity_type, e.status
                    )));
                } else {
                    lines.push(Line::from("No entity recorded"))
                }
                lines.push(Line::from(format!(
                    "{} entities   {} products   {} metrics",
                    data.entities.len(),
                    data.products.len(),
                    data.metrics.len()
                )));
                lines.push(Line::from(format!(
                    "Schema {}",
                    data.manifest.schema_version.0
                )));
            }
            1 => {
                if let Some(b) = &app.baseline {
                    lines.push(Line::from(format!(
                        "{}  {}",
                        app.currency,
                        app.financial_note.trim_start_matches("financials/")
                    )));
                    lines.push(Line::from(format!(
                        "Cash {:>10}   Staff {}",
                        format_currency(b.cash),
                        app.simulation
                            .headcount_source
                            .map_or_else(|| "n/a".to_owned(), |_| b.headcount.to_string())
                    )));
                    lines.push(Line::from(format!(
                        "Revenue / mo {:>11}",
                        format_currency(b.monthly_revenue)
                    )));
                    lines.push(Line::from(format!(
                        "Expenses / mo{:>11}",
                        format_currency(b.monthly_expenses)
                    )));
                    if let Some(r) = &app.runway_state.result {
                        let span = if r.months_at_current_burn.is_finite() {
                            format!("{:.1} months", r.months_at_current_burn)
                        } else {
                            "No net burn".into()
                        };
                        lines.push(Line::styled(
                            format!("Runway  {span}"),
                            Style::new().yellow(),
                        ));
                    }
                } else {
                    lines.push(Line::from("No usable financial statement"));
                    lines.push(Line::from("8 browse fields   7 validate"));
                }
            }
            2 => {
                let (validation, color) = match &app.validation.result {
                    None => ("Not run · 7 Enter", Color::Yellow),
                    Some(r) if r.passed => ("Pass", Color::Green),
                    Some(_) => ("Failed", Color::Red),
                };
                lines.push(Line::from(vec![
                    Span::raw("Validation   "),
                    Span::styled(validation, Style::new().fg(color)),
                ]));
                if let Some(r) = &app.consistency.result {
                    lines.push(Line::from(format!(
                        "Consistency  {:?} ({} checks)",
                        r.status, r.checks_run
                    )))
                } else {
                    lines.push(Line::styled(
                        "Consistency  Review screen 6",
                        Style::new().yellow(),
                    ));
                }
                if let Some(r) = &app.compliance.result {
                    lines.push(Line::from(format!(
                        "{:?} files   {}/{} controls",
                        app.compliance.framework, r.controls_present, r.controls_total
                    )))
                }
                let mut results = data
                    .governance
                    .okrs
                    .iter()
                    .flat_map(|o| &o.objectives)
                    .flat_map(|o| &o.key_results)
                    .peekable();
                if results.peek().is_some() {
                    let mut done = 0;
                    let mut targets = 0;
                    for k in results {
                        if let Some(start) = k.start_value {
                            targets += 1;
                            done += usize::from(if start > k.target_value {
                                k.current_value <= k.target_value
                            } else {
                                k.current_value >= k.target_value
                            });
                        }
                    }
                    if targets > 0 {
                        lines.push(Line::from(format!(
                            "KRs with baseline   {done}/{targets} met"
                        )))
                    }
                }
            }
            3 => {
                let mut counts: Vec<_> =
                    docs.iter().filter(|(k, _)| !k.ends_with(".yaml")).collect();
                counts.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
                let max = counts.first().map_or(1, |(_, n)| **n);
                let width = usize::from(area.width.saturating_sub(26));
                for (name, n) in counts.into_iter().take(height) {
                    lines.push(Line::from(vec![
                        Span::raw(format!("{name:<15}{n:>5}  ")),
                        Span::styled("▰".repeat((n * width).div_ceil(max)), Style::new().cyan()),
                    ]));
                }
            }
            4 => {
                for p in data.people.team.iter().take(height) {
                    let role = data
                        .people
                        .roles
                        .iter()
                        .find(|r| Some(&r.id) == p.role.as_ref())
                        .map_or("", |r| r.title.as_str());
                    lines.push(Line::from(vec![
                        Span::raw(&p.name.full),
                        Span::styled(format!("  {role}"), Style::new().cyan()),
                    ]));
                }
            }
            _ => {
                for d in data.governance.decisions.iter().rev().take(height) {
                    lines.push(Line::from(vec![
                        Span::styled(
                            format!("{:?}  ", d.frontmatter.status),
                            Style::new().yellow(),
                        ),
                        Span::raw(&d.title),
                    ]));
                }
            }
        }
        if lines.is_empty() {
            lines.push(Line::from("No records"))
        }
        let title = if i == active {
            format!(" ▸ {title}  ·  Enter ")
        } else {
            format!(" {title} ")
        };
        let block = section_block(&title).padding(Padding::horizontal(1));
        let block = if i == active {
            block.border_style(Style::new().cyan())
        } else {
            block
        };
        frame.render_widget(Paragraph::new(lines).block(block), area);
    }
}
