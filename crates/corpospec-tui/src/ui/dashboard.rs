use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::App;

use super::widgets::*;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = section_block("Dashboard");

    if let Some(ref error) = app.load_error {
        let text = Paragraph::new(format!("Error loading data: {}", error))
            .style(Style::default().fg(Color::Red))
            .block(block);
        frame.render_widget(text, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // Entity + Financial Summary
            Constraint::Length(7), // Validation & Health + OKR Progress
            Constraint::Min(5),    // Team + Recent Decisions
        ])
        .split(area);

    draw_top_row(frame, app, chunks[0]);
    draw_middle_row(frame, app, chunks[1]);
    draw_bottom_row(frame, app, chunks[2]);
}

fn draw_top_row(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Entity panel
    let entity_lines = if let Some(ref data) = app.data {
        let entity = data.entities.first();
        let name = entity.map(|e| e.legal_name.as_str()).unwrap_or("Unknown");
        let entity_type = entity
            .map(|e| format!("{:?}", e.entity_type))
            .unwrap_or_default();
        let status = entity
            .map(|e| format!("{:?}", e.status))
            .unwrap_or_default();
        vec![
            Line::from(vec![
                Span::raw("Legal Name: "),
                Span::styled(
                    name,
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(format!("Type:       {}", entity_type)),
            Line::from(format!("Status:     {}", status)),
            Line::from(format!("Team:       {} members", data.people.team.len())),
        ]
    } else {
        vec![Line::from("No data loaded")]
    };
    let entity_widget = Paragraph::new(entity_lines).block(section_block("Entity"));
    frame.render_widget(entity_widget, cols[0]);

    // Financial Summary panel
    let fin_lines = if let Some(ref baseline) = app.baseline {
        let runway = app
            .runway_state
            .result
            .as_ref()
            .map(|r| {
                if r.months_at_current_burn.is_infinite() {
                    "Infinite".to_string()
                } else {
                    format!("{:.1} months", r.months_at_current_burn)
                }
            })
            .unwrap_or_else(|| "N/A".to_string());
        vec![
            Line::from(format!("Cash:      {}", format_currency(baseline.cash))),
            Line::from(format!(
                "Burn:      {}/mo",
                format_currency(baseline.monthly_expenses)
            )),
            Line::from(format!(
                "Revenue:   {}/mo",
                format_currency(baseline.monthly_revenue)
            )),
            Line::from(format!("Headcount: {}", baseline.headcount)),
            Line::from(format!("Runway:    {}", runway)),
        ]
    } else {
        vec![Line::from("No financial data")]
    };
    let fin_widget = Paragraph::new(fin_lines).block(section_block("Financial Summary"));
    frame.render_widget(fin_widget, cols[1]);
}

fn draw_middle_row(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Validation & Health
    let health_lines = {
        let validation_status = app
            .validation
            .result
            .as_ref()
            .map(|r| if r.passed { "PASS" } else { "FAIL" })
            .unwrap_or("Not run");
        let consistency_status = app
            .consistency
            .result
            .as_ref()
            .map(|r| format!("{:?}", r.status))
            .unwrap_or_else(|| "Unknown".to_string());
        let compliance_str = app
            .compliance
            .result
            .as_ref()
            .map(|r| format!("{}/{}", r.controls_present, r.controls_total))
            .unwrap_or_else(|| "N/A".to_string());
        vec![
            Line::from(format!("Validation:  {}", validation_status)),
            Line::from(format!("Consistency: {}", consistency_status)),
            Line::from(format!("Compliance:  {}", compliance_str)),
        ]
    };
    let health_widget = Paragraph::new(health_lines).block(section_block("Health"));
    frame.render_widget(health_widget, cols[0]);

    // OKR Progress
    let okr_lines = if let Some(ref data) = app.data {
        if data.governance.okrs.is_empty() {
            vec![Line::from("No OKRs defined")]
        } else {
            data.governance
                .okrs
                .iter()
                .take(3)
                .map(|okr| {
                    let total_krs: usize = okr.objectives.iter().map(|o| o.key_results.len()).sum();
                    let completed_krs: usize = okr
                        .objectives
                        .iter()
                        .flat_map(|o| &o.key_results)
                        .filter(|kr| kr.current_value >= kr.target_value)
                        .count();
                    Line::from(format!("{}: {}/{} KRs", okr.id.0, completed_krs, total_krs))
                })
                .collect()
        }
    } else {
        vec![Line::from("No data")]
    };
    let okr_widget = Paragraph::new(okr_lines).block(section_block("OKR Progress"));
    frame.render_widget(okr_widget, cols[1]);
}

fn draw_bottom_row(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

    // Team
    let team_lines = if let Some(ref data) = app.data {
        if data.people.team.is_empty() {
            vec![Line::from("No team members")]
        } else {
            data.people
                .team
                .iter()
                .take(10)
                .map(|member| {
                    let role_title = member
                        .role
                        .as_ref()
                        .and_then(|role_ref| {
                            data.people
                                .roles
                                .iter()
                                .find(|r| r.id == *role_ref)
                                .map(|r| r.title.as_str())
                        })
                        .unwrap_or("");
                    Line::from(format!("{} {}", member.name.full, role_title))
                })
                .collect()
        }
    } else {
        vec![Line::from("No data")]
    };
    let team_widget = Paragraph::new(team_lines).block(section_block("Team"));
    frame.render_widget(team_widget, cols[0]);

    // Recent Decisions
    let bdr_lines = if let Some(ref data) = app.data {
        if data.governance.decisions.is_empty() {
            vec![Line::from("No decisions recorded")]
        } else {
            data.governance
                .decisions
                .iter()
                .rev()
                .take(10)
                .map(|bdr| {
                    Line::from(vec![
                        Span::styled(
                            format!("{:>4} ", bdr.frontmatter.id.0),
                            Style::default().fg(Color::Yellow),
                        ),
                        Span::raw(&bdr.title),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:?}", bdr.frontmatter.status),
                            Style::default().fg(Color::DarkGray),
                        ),
                    ])
                })
                .collect()
        }
    } else {
        vec![Line::from("No data")]
    };
    let bdr_widget = Paragraph::new(bdr_lines).block(section_block("Recent Decisions"));
    frame.render_widget(bdr_widget, cols[1]);
}
