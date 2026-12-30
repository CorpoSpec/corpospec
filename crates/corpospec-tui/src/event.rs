use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};

use corpospec_ontology::ComplianceFramework;

use crate::app::{App, InputMode, Screen};
use crate::error::TuiResult as Result;

/// Poll for a crossterm event with the given timeout.
pub fn poll_event(timeout: Duration) -> Result<Option<Event>> {
    if event::poll(timeout)? {
        Ok(Some(event::read()?))
    } else {
        Ok(None)
    }
}

/// Handle a key event in the application.
pub fn handle_key(app: &mut App, key: KeyEvent) {
    // Ctrl+C always quits
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    // Help overlay toggle
    if app.show_help {
        if key.code == KeyCode::Esc || key.code == KeyCode::Char('?') {
            app.show_help = false;
        }
        return;
    }

    // Event form overlay in simulation
    if app.screen == Screen::Simulation && app.simulation.show_event_form {
        handle_event_form_key(app, key);
        return;
    }

    match app.input_mode {
        InputMode::Normal => handle_normal_key(app, key),
        InputMode::Editing => handle_editing_key(app, key),
    }
}

fn handle_normal_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('?') => app.show_help = true,

        // Screen switching (1-9)
        KeyCode::Char(c @ '1'..='9') => {
            let idx = (c as usize) - ('1' as usize);
            if let Some(s) = Screen::from_index(idx) {
                app.screen = s;
            }
        }

        // Scrolling
        KeyCode::Char('j') | KeyCode::Down => handle_scroll_down(app),
        KeyCode::Char('k') | KeyCode::Up => handle_scroll_up(app),

        // Reload
        KeyCode::Char('r') => {
            crate::data::load_all(app);
            app.set_status("Data reloaded".to_string());
        }

        // Tab for panel/field cycling
        KeyCode::Tab => handle_tab(app),

        // Enter for actions
        KeyCode::Enter => handle_enter(app),

        // Screen-specific keys
        _ => handle_screen_key(app, key),
    }
}

fn handle_editing_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            app.input_mode = InputMode::Normal;
        }
        KeyCode::Enter => {
            app.input_mode = InputMode::Normal;
            handle_edit_confirm(app);
        }
        KeyCode::Backspace => {
            handle_edit_backspace(app);
        }
        KeyCode::Left if app.screen == Screen::Dilution => {
            app.dilution.cursor_pos = app.dilution.cursor_pos.saturating_sub(1);
        }
        KeyCode::Right if app.screen == Screen::Dilution => {
            let len = app.dilution.active_field_text().len();
            app.dilution.cursor_pos = (app.dilution.cursor_pos + 1).min(len);
        }
        KeyCode::Up if app.screen == Screen::Dilution => {
            if app.dilution.active_field == 0 {
                app.dilution.active_field = 2;
            } else {
                app.dilution.active_field -= 1;
            }
            app.dilution.cursor_to_end();
        }
        KeyCode::Down if app.screen == Screen::Dilution => {
            app.dilution.active_field = (app.dilution.active_field + 1) % 3;
            app.dilution.cursor_to_end();
        }
        KeyCode::Home if app.screen == Screen::Dilution => {
            app.dilution.cursor_pos = 0;
        }
        KeyCode::End if app.screen == Screen::Dilution => {
            app.dilution.cursor_to_end();
        }
        KeyCode::Char(c) => {
            handle_edit_char(app, c);
        }
        _ => {}
    }
}

fn handle_event_form_key(app: &mut App, key: KeyEvent) {
    let form = &mut app.simulation.event_form;
    match key.code {
        KeyCode::Esc => {
            app.simulation.show_event_form = false;
            form.reset();
        }
        KeyCode::Tab => {
            form.active_field = (form.active_field + 1) % form.field_count().max(1);
        }
        KeyCode::BackTab => {
            if form.active_field == 0 {
                form.active_field = form.field_count().saturating_sub(1);
            } else {
                form.active_field -= 1;
            }
        }
        KeyCode::Left if form.event_type > 0 => {
            form.event_type -= 1;
            form.active_field = 0;
        }
        KeyCode::Right if form.event_type < 3 => {
            form.event_type += 1;
            form.active_field = 0;
        }
        KeyCode::Enter => {
            if let Some(event) = form.build_event() {
                app.simulation.events.push(event);
                app.simulation.show_event_form = false;
                form.reset();
                crate::data::recompute_simulation(app);
                app.set_status("Event added".to_string());
            } else {
                app.set_status("Invalid event fields".to_string());
            }
        }
        KeyCode::Backspace => {
            let idx = form.active_field;
            if idx < form.fields.len() {
                form.fields[idx].pop();
            }
        }
        KeyCode::Char(c) => {
            let idx = form.active_field;
            if idx < form.fields.len() {
                form.fields[idx].push(c);
            }
        }
        _ => {}
    }
}

fn handle_scroll_down(app: &mut App) {
    match app.screen {
        Screen::Dashboard => app.dashboard.scroll = app.dashboard.scroll.saturating_add(1),
        Screen::Simulation => {
            let max = app
                .simulation
                .result
                .as_ref()
                .map(|r| r.months.len().saturating_sub(1))
                .unwrap_or(0);
            app.simulation.selected_row = (app.simulation.selected_row + 1).min(max);
        }
        Screen::Runway => app.runway_state.scroll = app.runway_state.scroll.saturating_add(1),
        Screen::Dilution => {
            app.dilution.active_field = (app.dilution.active_field + 1) % 3;
            app.dilution.cursor_to_end();
        }
        Screen::Compliance => {
            let max = app
                .compliance
                .result
                .as_ref()
                .map(|r| r.controls.len().saturating_sub(1))
                .unwrap_or(0);
            app.compliance.selected_control = (app.compliance.selected_control + 1).min(max);
        }
        Screen::Consistency => {
            let max = app
                .consistency
                .result
                .as_ref()
                .map(|r| r.violations.len().saturating_sub(1))
                .unwrap_or(0);
            app.consistency.selected_violation = (app.consistency.selected_violation + 1).min(max);
        }
        Screen::Validation => {
            let max = app
                .validation
                .result
                .as_ref()
                .map(|r| r.layers.len().saturating_sub(1))
                .unwrap_or(0);
            app.validation.selected_layer = (app.validation.selected_layer + 1).min(max);
        }
        Screen::DataBrowser => {
            app.data_browser.cursor = app.data_browser.cursor.saturating_add(1);
        }
        Screen::Report => app.report.scroll = app.report.scroll.saturating_add(1),
    }
}

fn handle_scroll_up(app: &mut App) {
    match app.screen {
        Screen::Dashboard => app.dashboard.scroll = app.dashboard.scroll.saturating_sub(1),
        Screen::Simulation => {
            app.simulation.selected_row = app.simulation.selected_row.saturating_sub(1)
        }
        Screen::Runway => app.runway_state.scroll = app.runway_state.scroll.saturating_sub(1),
        Screen::Dilution => {
            if app.dilution.active_field == 0 {
                app.dilution.active_field = 2;
            } else {
                app.dilution.active_field -= 1;
            }
            app.dilution.cursor_to_end();
        }
        Screen::Compliance => {
            app.compliance.selected_control = app.compliance.selected_control.saturating_sub(1)
        }
        Screen::Consistency => {
            app.consistency.selected_violation =
                app.consistency.selected_violation.saturating_sub(1)
        }
        Screen::Validation => {
            app.validation.selected_layer = app.validation.selected_layer.saturating_sub(1)
        }
        Screen::DataBrowser => {
            app.data_browser.cursor = app.data_browser.cursor.saturating_sub(1);
        }
        Screen::Report => app.report.scroll = app.report.scroll.saturating_sub(1),
    }
}

fn handle_tab(app: &mut App) {
    match app.screen {
        Screen::Dashboard => {
            app.dashboard.active_panel = (app.dashboard.active_panel + 1) % 6;
        }
        Screen::Dilution => {
            app.dilution.active_field = (app.dilution.active_field + 1) % 3;
            app.dilution.cursor_to_end();
        }
        Screen::Compliance => {
            app.compliance.framework = match app.compliance.framework {
                ComplianceFramework::Soc2 => ComplianceFramework::Gdpr,
                ComplianceFramework::Gdpr => ComplianceFramework::Soc2,
            };
            crate::data::recompute_compliance(app);
        }
        _ => {}
    }
}

fn handle_enter(app: &mut App) {
    match app.screen {
        Screen::Dilution => {
            app.input_mode = InputMode::Editing;
            app.dilution.cursor_to_end();
        }
        Screen::Validation => {
            crate::data::run_validation(app);
        }
        Screen::Compliance => {
            app.compliance.show_detail = !app.compliance.show_detail;
        }
        Screen::DataBrowser => {
            if let Some(path) = crate::ui::data_browser::path_at_cursor(app) {
                let expanded = &mut app.data_browser.expanded;
                if expanded.contains(&path) {
                    expanded.remove(&path);
                } else {
                    expanded.insert(path);
                }
            }
        }
        _ => {}
    }
}

fn handle_screen_key(app: &mut App, key: KeyEvent) {
    match app.screen {
        Screen::Simulation => match key.code {
            KeyCode::Char('e') => {
                app.simulation.show_event_form = true;
                app.simulation.event_form.reset();
            }
            KeyCode::Char('d') if !app.simulation.events.is_empty() => {
                let idx = app
                    .simulation
                    .selected_row
                    .min(app.simulation.events.len().saturating_sub(1));
                app.simulation.events.remove(idx);
                if app.simulation.selected_row > 0 {
                    app.simulation.selected_row -= 1;
                }
                crate::data::recompute_simulation(app);
                app.set_status("Event removed".to_string());
            }
            KeyCode::Char('h') | KeyCode::Left => {
                app.simulation.horizon = app.simulation.horizon.saturating_sub(6).max(6);
                crate::data::recompute_simulation(app);
            }
            KeyCode::Char('l') | KeyCode::Right => {
                app.simulation.horizon = (app.simulation.horizon + 6).min(120);
                crate::data::recompute_simulation(app);
            }
            _ => {}
        },
        Screen::Report => match key.code {
            KeyCode::Char('c') => {
                crate::data::run_coverage(app);
            }
            KeyCode::Char('g') => {
                crate::data::run_generate_report(app);
            }
            KeyCode::Char('o') => {
                crate::data::open_last_report(app);
            }
            _ => {}
        },
        _ => {}
    }
}

fn handle_edit_confirm(app: &mut App) {
    if app.screen == Screen::Dilution {
        crate::data::recompute_dilution(app);
    }
}

fn handle_edit_backspace(app: &mut App) {
    if app.screen == Screen::Dilution {
        let pos = app.dilution.cursor_pos;
        if pos > 0 {
            let text = app.dilution.active_field_text_mut();
            text.remove(pos - 1);
            app.dilution.cursor_pos -= 1;
        }
    }
}

fn handle_edit_char(app: &mut App, c: char) {
    if app.screen == Screen::Dilution {
        let pos = app.dilution.cursor_pos;
        let text = app.dilution.active_field_text_mut();
        text.insert(pos, c);
        app.dilution.cursor_pos += 1;
    }
}
