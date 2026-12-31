//! Navigate the existing report as a graph. Arithmetic and evidence checks
//! stay in corpospec-report. Only field readings have a source pointer.
use crate::app::{App, Screen};
use corpospec_report::measures::Report;
use crossterm::event::KeyCode;
use std::path::PathBuf;

#[derive(Clone, Copy, Default)]
pub(crate) struct Selection {
    pub values: bool,
    pub index: usize,
    pub right: bool,
}

impl Selection {
    pub fn len(self, report: &Report) -> usize {
        if self.values {
            report.values.len()
        } else {
            report.checks.len()
        }
    }

    pub fn operands(self, report: &Report) -> Option<(&str, &str)> {
        if self.values {
            let [left, right] = report.values.get(self.index)?.inputs.as_slice() else {
                return None;
            };
            Some((left, right))
        } else {
            let check = report.checks.get(self.index)?;
            Some((&check.left, &check.right))
        }
    }
}

#[derive(Default)]
pub(crate) struct Review {
    pub path: Option<PathBuf>,
    pub active: bool,
    pub report: Option<Report>,
    pub error: Option<String>,
    pub selected: Selection,
    pub scroll: Option<u16>,
    history: Vec<Selection>,
    check: usize,
    value: usize,
}

impl Review {
    pub fn reset(&mut self) {
        *self = Self {
            path: self.path.take(),
            active: self.active,
            ..Self::default()
        };
    }

    pub fn set_report(&mut self, report: Report) {
        self.selected.index = report
            .checks
            .iter()
            .position(|c| !c.passed)
            .unwrap_or_default();
        self.report = Some(report);
    }
}

pub(crate) fn key(app: &mut App, code: KeyCode) {
    use KeyCode::*;
    match code {
        Char('q') => app.should_quit = true,
        Char('?') => app.show_help = true,
        Char('m') => app.measures.active = false,
        Char('r') => crate::data::load_all(app),
        Enter if app.measures.scroll.is_none() => follow(app),
        _ => navigate(&mut app.measures, code),
    }
}

fn follow(app: &mut App) {
    let review = &mut app.measures;
    let Some(report) = &review.report else { return };
    let item = &mut review.selected;
    if let Some((left, right)) = item.operands(report) {
        let operand = if item.right { right } else { left };
        if let Some(index) = report.values.iter().position(|v| v.id == operand) {
            if !item.values {
                review.check = item.index;
            }
            // Arrow navigation can revisit arbitrary values even
            // though calculation dependencies are acyclic.
            if review.history.len() >= 129 {
                review.history.remove(0);
            }
            review.history.push(*item);
            *item = Selection {
                values: true,
                index,
                right: false,
            };
        }
    } else if let Some(value) = report.values.get(item.index)
        && value.kind == "field"
        && let (Some(record), Some(pointer)) = (&value.record, &value.pointer)
    {
        if app.data_browser.focus_source(record, pointer) {
            app.screen = Screen::DataBrowser;
            review.active = false;
            app.status = None;
        } else {
            review.error = Some("Source field unavailable. Reload the company with r.".into());
        }
    }
}

fn navigate(review: &mut Review, code: KeyCode) {
    use KeyCode::*;
    if review.report.is_some() {
        review.error = None;
    }
    if let Some(scroll) = &mut review.scroll {
        match code {
            Esc | Enter | Char(' ') => review.scroll = None,
            Up | Char('k') => *scroll = scroll.saturating_sub(1),
            Down | Char('j') => *scroll = scroll.saturating_add(1),
            PageUp => *scroll = scroll.saturating_sub(8),
            PageDown => *scroll = scroll.saturating_add(8),
            Home => *scroll = 0,
            _ => {}
        }
        return;
    }
    if code == Esc {
        if let Some(previous) = review.history.pop() {
            review.selected = previous;
        } else {
            review.active = false;
        }
        return;
    }
    let Some(report) = &review.report else { return };
    let item = &mut review.selected;
    match code {
        Char(' ') => review.scroll = Some(0),
        Tab => {
            if item.values {
                review.value = item.index;
                item.index = review.check;
            } else {
                review.check = item.index;
                item.index = review.value;
            }
            item.values = !item.values;
            item.right = false;
            review.history.clear();
        }
        Left | Right if item.operands(report).is_some() => item.right = code == Right,
        _ => {
            let end = item.len(report).saturating_sub(1);
            item.index = match code {
                Home => 0,
                End => end,
                Up | Char('k') => item.index.saturating_sub(1),
                Down | Char('j') => (item.index + 1).min(end),
                PageUp => item.index.saturating_sub(8),
                PageDown => (item.index + 8).min(end),
                _ => return,
            };
            item.right = false;
        }
    }
}
