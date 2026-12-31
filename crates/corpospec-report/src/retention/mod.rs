//! Private operational review of dated retention actions. This reads records
//! only. A recorded completion cannot establish that disposal actually happened.

use crate::inventory::Snapshot;
use anyhow::{Context, Result, anyhow, ensure};
use chrono::{Datelike, NaiveDate};
use corpospec_types::{
    IsoDate, retention_schedule::DispositionAction, root_for_path, stewardship::RetentionAction,
};
use corpospec_validate::{
    InsightFilter, layers::stock::visible_label, runner::run_structured_with_dir,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// End of the operational review day (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Select one legal entity by ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    /// Write a new private HTML timeline without batch details or evidence locators
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require triggered actions, none due, with no elapsed unheld days past their deadlines
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub basis: &'static str,
    pub as_of: NaiveDate,
    pub entity: Option<String>,
    pub passed: bool,
    pub actions: Vec<Action>,
}

#[derive(Debug, Serialize)]
pub struct Action {
    pub id: String,
    pub entity: String,
    pub asset: String,
    pub schedule: String,
    pub scheduled_disposition: DispositionAction,
    #[serde(flatten)]
    pub timing: Timing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Pending,
    Held,
    Due,
    Completed,
}

/// Only dates known by the cutoff. Reasons and evidence locators remain private.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Hold {
    pub placed_on: NaiveDate,
    pub released_on: Option<NaiveDate>,
}

/// Consecutive elapsed days. End is exclusive. No part of a hold before
/// the deadline or after completion counts toward these intervals.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Interval {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub held: bool,
    pub days: i64,
}

fn elapsed(holds: &[Hold], due: NaiveDate, stop: NaiveDate) -> Vec<Interval> {
    let mut intervals: Vec<Interval> = Vec::new();
    let mut cursor = due;
    let mut push = |start, end, held| {
        if start >= end {
            return;
        }
        if let Some(last) = intervals.last_mut()
            && last.end == start
            && last.held == held
        {
            last.end = end;
            last.days = (end - last.start).num_days();
        } else {
            intervals.push(Interval {
                start,
                end,
                held,
                days: (end - start).num_days(),
            });
        }
    };
    for hold in holds {
        let start = hold.placed_on.max(cursor);
        let end = hold.released_on.unwrap_or(stop).min(stop);
        if start < end {
            push(cursor, start, false);
            push(start, end, true);
            cursor = end;
        }
    }
    push(cursor, stop, false);
    intervals
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Timing {
    pub state: State,
    pub triggered_on: NaiveDate,
    pub due_on: NaiveDate,
    pub holds: Vec<Hold>,
    pub completed_on: Option<NaiveDate>,
    pub days_after_due: i64,
    pub unheld_days: i64,
    pub intervals: Vec<Interval>,
}

fn day(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|date| raw.len() == 10 && date.year() > 0 && date.to_string() == raw)
        .context("Expected a calendar date in YYYY-MM-DD format.")
}

impl Timing {
    fn project(a: &RetentionAction, as_of: NaiveDate) -> Result<Self> {
        let triggered_on = day(&a.triggered_on.0)?;
        let due_on = day(&a.due_on.0)?;
        let completed_on = a
            .completion
            .as_ref()
            .map(|done| day(&done.completed_on.0))
            .transpose()?
            .filter(|&d| d <= as_of);
        let state = if completed_on.is_some() {
            State::Completed
        } else if a.held_on(&IsoDate(as_of.to_string())) {
            State::Held
        } else if as_of >= due_on {
            State::Due
        } else {
            State::Pending
        };
        let mut holds = Vec::new();
        for entry in &a.holds {
            let placed_on = day(&entry.placed_on.0)?;
            if placed_on <= as_of {
                let released_on = entry
                    .released_on
                    .as_ref()
                    .map(|release| day(&release.0))
                    .transpose()?
                    .filter(|&d| d <= as_of);
                holds.push(Hold {
                    placed_on,
                    released_on,
                });
            }
        }
        // Elapsed days run from the deadline (inclusive) to today's date or
        // completion (exclusive). Subtract the union of [placement, release)
        // intervals. A later hold cannot remove an earlier uncovered day.
        holds.sort_unstable();
        let stop = completed_on.unwrap_or(as_of);
        let days_after_due = (stop - due_on).num_days().max(0);
        let intervals = elapsed(&holds, due_on, stop);
        let unheld_days = intervals.iter().filter(|i| !i.held).map(|i| i.days).sum();
        Ok(Self {
            state,
            triggered_on,
            due_on,
            holds,
            completed_on,
            days_after_due,
            unheld_days,
            intervals,
        })
    }

    pub fn passed(&self) -> bool {
        self.state != State::Due && self.unheld_days == 0
    }
}

struct Catalog<'a>(BTreeMap<&'a str, (&'static str, &'a Value)>);

impl<'a> Catalog<'a> {
    fn build(snapshot: &'a Snapshot) -> Result<Self> {
        let mut names = BTreeMap::new();
        for (path, doc) in snapshot.records() {
            let slug = root_for_path(path).context("Unknown source type.")?.slug;
            if !matches!(slug, "entity" | "asset-inventory" | "retention-schedule") {
                continue;
            }
            let stem = path
                .strip_suffix(".yaml")
                .context("Expected a YAML source.")?;
            for key in [stem, identity(doc)?] {
                if let Some((_, prior)) = names.insert(key, (slug, doc)) {
                    ensure!(std::ptr::eq(doc, prior), "Ambiguous retention reference.");
                }
            }
        }
        Ok(Self(names))
    }

    fn record(&self, key: &str, expected: &str) -> Result<&'a Value> {
        let (slug, doc) = self
            .0
            .get(key)
            .with_context(|| format!("Missing local {expected} reference."))?;
        ensure!(
            *slug == expected && !key.contains(':'),
            "Expected a local {expected} reference."
        );
        Ok(*doc)
    }

    fn entity(&self, key: &str) -> Result<&'a str> {
        identity(self.record(key, "entity")?)
    }
}

fn identity(doc: &Value) -> Result<&str> {
    doc["id"]
        .as_str()
        .filter(|s| s.len() <= 1024 && visible_label(s) && !s.contains(':'))
        .context("Expected a bounded local record ID.")
}

fn disposition_label(method: DispositionAction) -> &'static str {
    match method {
        DispositionAction::CryptoErase => "cryptographic erase",
        DispositionAction::PhysicalDestruction => "physical destruction",
        DispositionAction::SecureWipe => "secure wipe",
        DispositionAction::Anonymise => "anonymisation",
        DispositionAction::Pseudonymise => "pseudonymisation",
        DispositionAction::ArchiveColdStorage => "archive to cold storage",
        DispositionAction::TransferOut => "transfer out",
        DispositionAction::NoAction => "no action",
    }
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let report = Report::review(
            &self.root,
            &self.corpospec_dir,
            &self.as_of,
            self.entity.as_deref(),
        )?;
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("timeline.html"), &report, path)?;
        }
        Ok(report)
    }
}

impl Report {
    /// Review one stable, validated company checkout. Interpret the supplied
    /// schedules as recorded. This reconstructs dated events, not revisions
    /// of the policy or the existence of files in an earlier checkout.
    pub fn review(
        root: &Path,
        corpospec_dir: &str,
        as_of: &str,
        entity: Option<&str>,
    ) -> Result<Self> {
        let as_of = day(as_of)?;
        let snapshot = Snapshot::load_guarded(&root.join(corpospec_dir), |path| {
            if path
                .to_ascii_lowercase()
                .starts_with("privacy/retention-actions/")
            {
                ensure!(
                    path.ends_with(".yaml")
                        && root_for_path(path).is_some_and(|r| r.slug == "retention-action"),
                    "Use registered .yaml files in privacy/retention-actions/."
                );
            }
            Ok(())
        })?;
        ensure!(
            snapshot.inventory().invalid == 0,
            "Invalid records. Run corpospec validate before reviewing retention."
        );
        let validation = run_structured_with_dir(root, None, corpospec_dir, InsightFilter::All)?;
        ensure!(
            validation.total_errors == 0,
            "Company validation failed. Run corpospec validate before reviewing retention."
        );
        ensure!(
            !crate::links::Report::all(&snapshot)?.has_blocking_references(),
            "Fix broken record references before reviewing retention."
        );
        let catalog = Catalog::build(&snapshot)?;
        let entity = entity.map(|key| catalog.entity(key)).transpose()?;
        let mut actions = Vec::new();
        for doc in snapshot
            .documents
            .get("retention-action")
            .into_iter()
            .flatten()
        {
            let a = RetentionAction::deserialize(doc)
                .map_err(|_| anyhow!("Cannot read a retention action."))?;
            if day(&a.triggered_on.0)? > as_of {
                continue;
            }
            let owner = catalog.entity(&a.entity.0)?;
            if entity.is_some_and(|e| e != owner) {
                continue;
            }
            let policy = catalog.record(&a.schedule.0, "retention-schedule")?;
            let asset = catalog.record(&a.asset.0, "asset-inventory")?;
            let scheduled_disposition = DispositionAction::deserialize(&policy["disposition"])
                .map_err(|_| anyhow!("Cannot read the scheduled disposition."))?;
            actions.push(Action {
                id: identity(doc)?.to_owned(),
                entity: owner.to_owned(),
                schedule: identity(policy)?.to_owned(),
                asset: identity(asset)?.to_owned(),
                scheduled_disposition,
                timing: Timing::project(&a, as_of)?,
            });
        }
        actions.sort_by(|a, b| (a.timing.due_on, &a.id).cmp(&(b.timing.due_on, &b.id)));
        Ok(Self {
            basis: "operational_review",
            as_of,
            entity: entity.map(str::to_owned),
            passed: !actions.is_empty() && actions.iter().all(|a| a.timing.passed()),
            actions,
        })
    }

    pub fn text(&self) -> String {
        let count = self.actions.len();
        let mut out = format!(
            "Operational retention review as of {} · {count} action{}\n",
            self.as_of,
            if count == 1 { "" } else { "s" }
        );
        if count == 0 {
            out.push_str("\nNo actions triggered by the review date in this scope.\n");
        }
        for a in &self.actions {
            let t = &a.timing;
            writeln!(out, "\n{:?}  {}  ·  {}", t.state, a.id, a.entity).unwrap();
            writeln!(
                out,
                "  {}  ·  {}  ·  Scheduled {}",
                a.asset,
                a.schedule,
                disposition_label(a.scheduled_disposition)
            )
            .unwrap();
            writeln!(
                out,
                "  Trigger {}  ·  Due {}  ·  Elapsed days {}  ·  Unheld days {}",
                t.triggered_on, t.due_on, t.days_after_due, t.unheld_days
            )
            .unwrap();
            for interval in &t.holds {
                write!(out, "  Held from {}", interval.placed_on).unwrap();
                if let Some(day) = interval.released_on {
                    write!(out, "  ·  Released {day}").unwrap();
                }
                out.push('\n');
            }
            if let Some(day) = t.completed_on {
                writeln!(out, "  Completion recorded {day}").unwrap();
            }
        }
        out.push_str(if self.passed {
            "\nOperational check passed. "
        } else {
            "\nOperational check needs review. "
        });
        out.push_str("No disposal performed or independently verified.\n");
        out
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Operational review requires triggered actions, none due, with no elapsed unheld days after their deadlines."
        );
        Ok(())
    }
}
