use super::{Owner, Report, Result, Timing};
use std::{fmt::Write as _, path::Path};

impl Report {
    pub fn text(&self) -> String {
        let mut out = format!(
            "Procedure readiness · {} · {}\n{}\nScope  {} · {} records · {} links\n",
            self.as_of,
            if self.passed {
                "Checks met"
            } else {
                "Review required"
            },
            self.basis,
            self.from.as_deref().unwrap_or("Current procedures"),
            self.records.len(),
            self.links.len()
        );
        if self.records.is_empty() {
            out.push_str("No current procedures or knowledge artefacts in scope.\n");
        }
        for row in &self.records {
            let owner = match row.owner {
                Owner::Covered => "in service",
                Owner::Unconfirmed => "unconfirmed",
                Owner::LaterStart => "current coverage starts after the evidence, confirm handover",
            };
            writeln!(
                out,
                "\n{} · {} · owner {owner}",
                row.path,
                row.status.replace('_', " ")
            )
            .unwrap();
            if let Some(d) = row.due {
                let kind = if row.schema == "runbook" {
                    "Drill"
                } else {
                    "Review"
                };
                let state = match row.timing {
                    Timing::Overdue => "overdue",
                    Timing::DueToday => "due today",
                    _ => "due",
                };
                writeln!(out, "  {kind} {state}  {d}").unwrap();
            }
            if let Some(d) = row.drilled {
                writeln!(out, "  Drilled  {d}").unwrap();
            }
            if let Some(d) = row.reviewed {
                writeln!(out, "  Reviewed  {d}").unwrap();
            }
            for (name, event) in [("Plan test", &row.test), ("Execution", &row.execution)] {
                if let Some(e) = event {
                    writeln!(
                        out,
                        "  {name}  {} · {}",
                        e.date,
                        e.outcome.replace('_', " ")
                    )
                    .unwrap();
                }
            }
            for f in &row.findings {
                writeln!(out, "  Check {} · {}", f.field, f.message).unwrap();
            }
        }
        if !self.links.is_empty() {
            out.push_str("\nRecorded links\n");
        }
        for e in &self.links {
            writeln!(out, "  {}  →  {}  [{}]", e.source, e.target, e.field).unwrap();
        }
        out
    }

    pub fn write_html(&self, path: &Path) -> Result<()> {
        crate::private_html::write(include_str!("explorer.html"), self, path)
    }
}
