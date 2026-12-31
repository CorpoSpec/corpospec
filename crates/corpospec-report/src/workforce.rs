//! Dated private checklist. No salaries, payroll, person references, notes,
//! document locations or unverified access claims enter this projection.
use crate::stock::checked_snapshot_with;
use anyhow::{Result, ensure};
use corpospec_validate::layers::workforce_entry::{self, Readiness, Timing};
use serde::Serialize;
use std::{fmt::Write as _, path::PathBuf};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// End of the review day (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Select a single employing entity by ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    /// Require current assignments, all mandatory tasks done and no uncovered appointments
    #[arg(long)]
    pub check: bool,
    /// Save a new private offline review, including when a coverage check fails
    #[arg(long)]
    html: Option<PathBuf>,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let snapshot = checked_snapshot_with(
            &self.root,
            &self.corpospec_dir,
            &[
                ("people/hiring/entries/", "workforce-entry"),
                ("people/hiring/reqs/", "job-requisition"),
                ("people/contracts/", "employment-contract"),
                ("people/terminations/", "termination"),
                ("people/assignments/", "work-assignment"),
                ("people/onboarding/", "onboarding-plan"),
                ("people/payroll/payslips/", "payslip"),
            ],
        )?;
        let report = Report(workforce_entry::review(
            snapshot.records(),
            &self.as_of,
            self.entity.as_deref(),
        )?);
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("delivery.html"), &report, path)?;
        }
        Ok(report)
    }
}

#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Report(pub workforce_entry::Report);

impl Report {
    pub fn text(&self) -> String {
        let report = &self.0;
        let mut result = format!(
            "Workforce entry · {} · {}\n{}\n{} of {} active assignments ready · {} tasks due today · {} overdue\n",
            report.as_of,
            if report.passed {
                "Ready"
            } else {
                "Review required"
            },
            report.entity.as_deref().unwrap_or("All employers"),
            report.ready,
            report.active,
            report.due,
            report.overdue
        );
        if report.active == 0 {
            result.push_str("No started appointments in service.\n");
        }
        if report.unlinked_contracts != 0 || report.unmatched_seats != 0 {
            writeln!(
                result,
                "Missing entries · {} active contracts · {} positions on filled requisitions",
                report.unlinked_contracts, report.unmatched_seats
            )
            .unwrap();
        }
        for row in &report.entries {
            let state = match row.state {
                Readiness::Scheduled => "Scheduled",
                Readiness::Ready => "Ready",
                Readiness::Pending => "Pending",
                Readiness::Due => "Due today",
                Readiness::Overdue => "Overdue",
                Readiness::Ended => "Ended",
                Readiness::NoRequirements => "No mandatory tasks",
            };
            writeln!(result, "\n{state} · {}", row.id).unwrap();
            writeln!(
                result,
                "  Employer     {}\n  Role         {}",
                row.entity, row.role
            )
            .unwrap();
            writeln!(
                result,
                "  {} · seat {}",
                row.requisition.as_deref().map_or_else(
                    || "Direct appointment".to_owned(),
                    |key| format!("Requisition  {key}")
                ),
                row.seat,
            )
            .unwrap();
            writeln!(
                result,
                "  Approved {} · signed {} · start {}",
                row.approved_on, row.signed_on, row.starts_on
            )
            .unwrap();
            writeln!(
                result,
                "  Contract     {}\n  Assignment   {}\n  Plan         {}",
                row.contract, row.assignment, row.plan
            )
            .unwrap();
            writeln!(
                result,
                "  Mandatory tasks · {} of {} complete",
                row.completed,
                row.tasks.len()
            )
            .unwrap();
            for task in &row.tasks {
                let status = match task.timing {
                    Timing::Upcoming => "upcoming",
                    Timing::Due => "due today",
                    Timing::Overdue => "overdue",
                    Timing::Completed | Timing::CompletedLate => "completed",
                    Timing::IncompleteAtEnd => "incomplete at end",
                };
                write!(result, "    Due {}  {} · {status}", task.due_on, task.key).unwrap();
                if let Some(day) = task.completed_on {
                    write!(result, " {day}").unwrap();
                }
                if task.days_late > 0 {
                    let unit = if task.days_late == 1 { "day" } else { "days" };
                    write!(result, " · {} {unit} late", task.days_late).unwrap();
                }
                result.push('\n');
            }
        }
        result.push_str(
            "\nReadiness covers the selected onboarding plan. Verify receipts separately.\n",
        );
        result
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.0.passed,
            "Require at least one active assignment, all mandatory tasks complete and no missing appointments."
        );
        Ok(())
    }
}
