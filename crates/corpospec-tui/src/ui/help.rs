use super::widgets::section_block;
use ratatui::prelude::*;
use ratatui::widgets::*;

pub fn draw_help_overlay(frame: &mut Frame) {
    let area = frame.area();
    frame.render_widget(Clear, area);
    let lines = if area.height < 16 || area.width < 54 {
        vec![
            "1 Home     2 Sim    3 Runway",
            "4 Equity   5 Rules  6 Checks",
            "7 Validate 8 Data   9 Report",
            "/ search   r reload   q quit",
            "Tab links in Data  m measures",
            "? or Esc closes help",
        ]
    } else {
        vec![
            "1 Dashboard   Tab panel, Enter open",
            "2 Simulation  ← → horizon, v table, e event",
            "              Tab events, ↑ ↓ select, d delete",
            "3 Runway      Cash at 3, 6 and 12 months",
            "4 Dilution    ↑ ↓ field, Enter edit/save, Esc cancel",
            "5 Compliance  Tab framework, Enter details",
            "6 Consistency ↑ ↓ select a finding",
            "7 Validation  Enter run, PgUp/PgDn details",
            "8 Data        / search fields and values, Enter reveal",
            "              ← parent, → open, Home/End, PgUp/PgDn",
            "              y YAML, a aggregate, i inventory",
            "              Tab links, f fields, Enter follow",
            "9 Report      c coverage, g generate PDF, o open",
            "m Measures    review a supplied --measure-plan",
            "[ ] screen   r reload   q quit   ? or Esc close help",
        ]
    };
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(section_block(" Keyboard shortcuts ")),
        area,
    );
}

pub(super) fn draw_links_help(frame: &mut Frame) {
    let area = frame.area();
    frame.render_widget(Clear, area);
    let lines = [
        "↑↓ move   Enter follow / read",
        "o out   i in   b boundaries",
        "f fields   Space details",
        "/ find fields in this record",
        "Esc back   Tab return to Data",
        "? help   q quit   r reload",
        "Home End PgUp PgDn move",
        "",
        "Only typed records can open.",
        "Outgoing fields belong here.",
        "Incoming fields belong to",
        "the referring record.",
        "Broken links are included",
        "in the boundary count.",
    ];
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(section_block(" Record links · Esc closes ")),
        area,
    );
}
