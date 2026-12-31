use super::{
    safe,
    widgets::{draw_text, section_block},
};
use crate::{app::App, measures::Selection};
use corpospec_report::measures::{Comparison, Reading, Report};
use ratatui::{prelude::*, widgets::*};
use std::fmt::Write;

const HELP: &str = "Measures · ? or Esc closes help
↑↓ row     ←→ choose side
Enter      Follow input/source
m          Company / Measures
Tab        Checks / Values
Space      Details, ↑↓ scroll
Esc        Back through trace
Home End   PgUp PgDn move
r reload   q quit";

fn amount(value: &Reading) -> String {
    if value.unit == "1" {
        value.value.clone()
    } else {
        format!("{} {}", value.value, value.unit)
    }
}

fn details(report: &Report, item: Selection) -> String {
    let mut out = String::new();
    if let Some((left, right)) = item.operands(report) {
        let Some(a) = report.values.iter().find(|r| r.id == left) else {
            return "Missing left operand.".into();
        };
        let Some(b) = report.values.iter().find(|r| r.id == right) else {
            return "Missing right operand.".into();
        };
        if item.values {
            let value = &report.values[item.index];
            let symbol = match value.kind {
                "add" => "+",
                "subtract" => "−",
                "multiply" => "×",
                "divide" => "÷",
                other => other,
            };
            let _ = writeln!(out, "{} = {}", value.id, amount(value));
            let _ = writeln!(out, "{left} {symbol} {right}");
            if let Some(n) = value.round_to {
                let _ = writeln!(out, "Rounded to {n} decimal places · ties away from zero");
            }
        } else {
            let check = &report.checks[item.index];
            let symbol = match check.comparison {
                Comparison::Equals => "=",
                Comparison::AtLeast => "≥",
                Comparison::AtMost => "≤",
            };
            let _ = writeln!(out, "{} {symbol} {}", amount(a), amount(b));
            let _ = writeln!(
                out,
                "Difference {} {}",
                check.difference,
                if a.unit == "1" { "" } else { &a.unit }
            );
        }
        for (is_right, row) in [(false, a), (true, b)] {
            let arrow = if item.right == is_right { "›" } else { " " };
            let _ = writeln!(out, "{arrow} {}  {}", row.id, amount(row));
        }
        let selected = if item.right { b } else { a };
        let _ = writeln!(out, "\nEnter follows {}\n{}", selected.id, selected.label);
        let label = if item.values {
            &report.values[item.index].label
        } else {
            &report.checks[item.index].label
        };
        let _ = writeln!(out, "\n{label}");
        if !item.values {
            out.push_str("Difference is left minus right.");
        }
    } else {
        let value = &report.values[item.index];
        let _ = writeln!(out, "{} · {}", value.id, amount(value));
        match (value.kind, &value.record, &value.pointer) {
            ("field", Some(record), Some(pointer)) => {
                let _ = writeln!(out, "Field · Enter opens Data\n{record}\n{pointer}");
            }
            ("stock", Some(record), _) => {
                let _ = writeln!(out, "Calculated closing stock\nItem revision · {record}");
            }
            ("assumption", _, _) => out.push_str("Assumption · no source field\n"),
            _ => out.push_str("No source field available\n"),
        }
        if value.company_scope {
            out.push_str("Company scope\n");
        }
        let _ = writeln!(out, "{}\n\n{}", value.detail, value.label);
    }
    out
}

pub(super) fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let view = &app.measures;
    if app.show_help {
        draw_text(frame, area, HELP, 0);
        return;
    }
    let Some(report) = &view.report else {
        let reason = view
            .error
            .as_deref()
            .unwrap_or("Check the company and plan.");
        let message = format!(
            "Measures unavailable\n\nr reload   m company   q quit\n\n{}",
            safe(reason)
        );
        draw_text(frame, area, &message, 0);
        return;
    };
    let item = view.selected;
    let n = item.len(report);
    let passed = report.checks.iter().filter(|check| check.passed).count();
    let status = if report.passed { "" } else { " · Review" };
    let counts = format!("{passed}/{} passed", report.checks.len());
    let scope = format!(
        "{} · {} to {} · as of {}",
        report.entity, report.start, report.end, report.as_of
    );
    let compact = area.height < 14;
    let [header, period, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(u16::from(!compact)),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let title = format!(" Measures  {counts}{status}   {}", safe(&report.title));
    let accent = if report.passed {
        Color::Green
    } else {
        Color::Yellow
    };
    frame.render_widget(Paragraph::new(title).bold().black().bg(accent), header);
    frame.render_widget(Paragraph::new(format!(" {scope}")).cyan(), period);
    let hint = if view.scroll.is_some() {
        "↑↓ scroll  Esc back  ? keys"
    } else if area.width < 54 && item.operands(report).is_some() {
        "↑↓ row  ←→ side  Enter go  ?"
    } else if item.operands(report).is_some() {
        "↑↓ row  ←→ side  Enter follow  ? keys  Space details  Tab list  Esc back  m company"
    } else if report.values[item.index].kind == "field" {
        "Enter source  Esc back  ? keys  Space details  Tab list  m company"
    } else {
        "Esc back  ? keys  Space details  Tab list  m company"
    };
    frame.render_widget(
        Paragraph::new(view.error.as_deref().unwrap_or(hint))
            .black()
            .on_cyan(),
        footer,
    );
    let info = details(report, item);
    if let Some(scroll) = view.scroll {
        let full = format!(
            "{info}\n\n{}\n{scope}\n\nReview the completeness and independence of the evidence separately.",
            report.title
        );
        draw_text(frame, body, &full, scroll);
        return;
    }
    let wide = area.width >= 90;
    let [list, preview] = if wide {
        Layout::horizontal([Constraint::Percentage(45), Constraint::Fill(1)]).areas(body)
    } else {
        Layout::vertical([
            Constraint::Length((body.height / 3).max(3)),
            Constraint::Fill(1),
        ])
        .areas(body)
    };
    let section = if item.values { "Values" } else { "Checks" };
    let caption = format!(" {section} {}/{n} · Tab switch ", item.index + 1);
    let outer = section_block(&caption);
    let height = outer.inner(list).height as usize;
    let start = item
        .index
        .saturating_sub(height / 2)
        .min(n.saturating_sub(height));
    let items = (start..n).take(height).map(|i| {
        let (tag, label, color) = if item.values {
            let value = &report.values[i];
            (
                value.kind,
                format!("{}  {}", value.id, amount(value)),
                Color::Cyan,
            )
        } else {
            let check = &report.checks[i];
            let (tag, color) = if check.passed {
                ("Pass", Color::Green)
            } else {
                ("Review", Color::Yellow)
            };
            (tag, check.label.clone(), color)
        };
        Line::from(vec![
            Span::styled(format!("{tag}  "), Style::new().fg(color).bold()),
            Span::raw(label),
        ])
    });
    frame.render_stateful_widget(
        List::new(items)
            .block(outer)
            .highlight_symbol("› ")
            .highlight_style(Style::new().black().on_cyan().bold()),
        list,
        &mut ListState::default().with_selected(Some(item.index - start)),
    );
    let text_area = preview.inner(Margin::new(1, u16::from(wide && !compact)));
    draw_text(frame, text_area, &info, 0);
}
