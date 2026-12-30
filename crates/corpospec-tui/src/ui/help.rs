use ratatui::prelude::*;
use ratatui::widgets::*;

use super::widgets::centered_rect;

pub fn draw_help_overlay(frame: &mut Frame) {
    let area = centered_rect(60, 70, frame.area());
    frame.render_widget(Clear, area);

    let lines = vec![
        Line::styled(
            "CorpoSpec TUI -- Keyboard Reference",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Line::from(""),
        Line::styled("Navigation", Style::default().add_modifier(Modifier::BOLD)),
        Line::from("  1-8        Switch to screen N"),
        Line::from("  q          Quit"),
        Line::from("  ?          Toggle this help"),
        Line::from("  j/Down     Scroll down / next row"),
        Line::from("  k/Up       Scroll up / prev row"),
        Line::from("  r          Reload all data"),
        Line::from("  Tab        Cycle panels / fields"),
        Line::from("  Enter      Activate / run / edit"),
        Line::from(""),
        Line::styled(
            "Simulation (Screen 2)",
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Line::from("  e          Add simulation event"),
        Line::from("  d          Delete selected event"),
        Line::from("  h/l        Decrease/increase horizon"),
        Line::from(""),
        Line::styled(
            "Dilution (Screen 4)",
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Line::from("  Up/Down    Select input field"),
        Line::from("  Tab        Cycle input fields"),
        Line::from("  Enter      Edit active field"),
        Line::from("  Left/Right Move cursor in field"),
        Line::from("  Home/End   Jump to start/end"),
        Line::from("  Esc        Cancel editing"),
        Line::from(""),
        Line::styled(
            "Compliance (Screen 5)",
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Line::from("  Tab        Toggle SOC2 / GDPR"),
        Line::from("  Enter      Toggle control detail"),
        Line::from(""),
        Line::styled(
            "Report (Screen 8)",
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Line::from("  c          Run coverage check"),
        Line::from("  g          Generate PDF report"),
        Line::from("  o          Open generated PDF"),
        Line::from(""),
        Line::from("Press ? or Esc to close"),
    ];

    let widget = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " Help ",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ))
            .style(Style::default().bg(Color::Black)),
    );
    frame.render_widget(widget, area);
}
