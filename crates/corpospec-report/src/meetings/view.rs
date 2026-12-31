use super::{Comparison, Report, Status};
use chrono::NaiveDate;
use std::fmt::Write as _;

fn date(day: Option<NaiveDate>) -> String {
    day.map_or_else(|| "unconfirmed".into(), |d| d.to_string())
}

fn label(value: &impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
        .unwrap_or_default()
}

impl Report {
    pub fn text(&self) -> String {
        let a = &self.actions;
        let mut out = format!(
            "Meeting follow-up · {} · {}\n{}\nMeetings {} · Actions {} open ({} upcoming, {} due today, {} overdue) · {} completed ({} late)\n",
            self.as_of,
            if self.passed {
                "Checks met"
            } else {
                "Review required"
            },
            self.basis,
            self.meetings.len(),
            a.open,
            a.upcoming,
            a.due,
            a.overdue,
            a.completed,
            a.late
        );
        if self.meetings.is_empty() {
            out.push_str("No held meetings in the selected scope.\n");
        }
        for m in &self.meetings {
            let attendance = &m.attendance;
            writeln!(
                out,
                "\nMeeting {} · entity {} · {} · {} · minutes approval {}",
                m.number,
                m.entity_number,
                label(&m.kind),
                m.held_on,
                date(m.minutes_approved_on)
            )
            .unwrap();
            let state = |yes| if yes { "present" } else { "unconfirmed" };
            writeln!(out, "  Attendance {} of {} · chair {} · secretary {} · present units {} · listed units {} · missing weights {}",
                attendance.present, attendance.listed, state(attendance.chair_present),
                attendance.secretary_present.map_or("unlisted", state),
                attendance.present_units.as_deref().unwrap_or("unknown"),
                attendance.listed_units.as_deref().unwrap_or("unknown"), attendance.missing_weights).unwrap();
            for motion in &m.motions {
                let check = match motion.comparison {
                    Comparison::WithinPresentUnits => "within present units",
                    Comparison::UnknownWeights => "voting units unknown",
                    Comparison::CheckProxy => "review proxy evidence",
                };
                let majority = match motion.matches_simple_majority {
                    Some(true) => "matches simple majority",
                    Some(false) => "check decision rule",
                    None => "undecided",
                };
                writeln!(
                    out,
                    "  Motion {} · recorded {} · {} including abstentions · {} · {}",
                    motion.number,
                    label(&motion.recorded_outcome),
                    motion.cast,
                    check,
                    majority
                )
                .unwrap();
            }
            for item in &m.actions {
                let status = match item.status {
                    Status::Upcoming => "upcoming",
                    Status::Due => "due today",
                    Status::Overdue => "overdue",
                    Status::Completed => "completed",
                    Status::CompletedLate => "completed late",
                };
                write!(
                    out,
                    "  Action {} · due {} · {}",
                    item.number, item.due_date, status
                )
                .unwrap();
                if let Some(done) = item.completed_on {
                    write!(out, " {done}").unwrap();
                }
                if let Some(covered) = item.owner_in_service {
                    out.push_str(if covered {
                        " · owner in service"
                    } else {
                        " · owner unconfirmed"
                    });
                }
                if item.undated_completion {
                    out.push_str(" · completion date missing");
                }
                out.push('\n');
            }
            for finding in &m.findings {
                writeln!(out, "  Check · {finding}").unwrap();
            }
        }
        out
    }
}
