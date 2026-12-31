//! Follow-up on a validated local meeting register. Only report-local numbers,
//! dates, aggregate counts and review states leave the source checkout.
mod view;

use crate::{
    readiness::{Catalog, roster::Roster},
    stock::checked_snapshot_with,
};
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use corpospec_types::meeting_record::{
    MeetingFormat, MeetingKind, MeetingRecord, MeetingResolutionOutcome,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Inclusive review day (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Select a local entity by ID or record path
    #[arg(long)]
    entity: Option<String>,
    /// Require dated minutes approval and no outstanding review findings
    #[arg(long)]
    pub check: bool,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        Report::review(
            &self.root,
            &self.corpospec_dir,
            &self.as_of,
            self.entity.as_deref(),
        )
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub basis: &'static str,
    pub as_of: NaiveDate,
    /// Operational follow-up only. This never approves a motion.
    pub passed: bool,
    pub actions: Counts,
    pub meetings: Vec<Meeting>,
}

#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub open: usize,
    pub upcoming: usize,
    pub due: usize,
    pub overdue: usize,
    /// Includes late completions.
    pub completed: usize,
    pub late: usize,
}

#[derive(Debug, Serialize)]
pub struct Meeting {
    /// Ordinals in this report only. They are not reference keys.
    pub number: usize,
    pub entity_number: usize,
    pub held_on: NaiveDate,
    pub kind: MeetingKind,
    pub minutes_approved_on: Option<NaiveDate>,
    pub attendance: Attendance,
    pub motions: Vec<Motion>,
    pub actions: Vec<Action>,
    pub findings: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Attendance {
    pub listed: usize,
    pub present: usize,
    pub chair_present: bool,
    pub secretary_present: Option<bool>,
    pub missing_weights: usize,
    /// Includes absentees. A ceiling on the declared list, not proxy evidence.
    pub listed_units: Option<String>,
    pub present_units: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Motion {
    pub number: usize,
    pub recorded_outcome: MeetingResolutionOutcome,
    /// For, against and abstentions. Never add across motions.
    pub cast: String,
    pub comparison: Comparison,
    pub matches_simple_majority: Option<bool>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    WithinPresentUnits,
    UnknownWeights,
    CheckProxy,
}

#[derive(Debug, Serialize)]
pub struct Action {
    pub number: usize,
    pub due_date: NaiveDate,
    pub status: Status,
    pub completed_on: Option<NaiveDate>,
    pub undated_completion: bool,
    /// An owner is checked on the review day only while the work remains open.
    pub owner_in_service: Option<bool>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Upcoming,
    Due,
    Overdue,
    Completed,
    CompletedLate,
}

fn day(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && !raw.starts_with("0000") && d.to_string() == raw)
        .context("Use calendar dates in YYYY-MM-DD format for meetings.")
}

fn decimal(n: i128) -> String {
    const UNIT: i128 = 1_000_000_000;
    format!("{}.{:09}", n / UNIT, n % UNIT)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

impl Meeting {
    fn project(
        value: &Value,
        catalog: &Catalog<'_>,
        roster: &Roster<'_>,
        cutoff: NaiveDate,
        number: usize,
        entity_number: usize,
    ) -> Result<Self> {
        let meeting = MeetingRecord::deserialize(value)
            .map_err(|_| anyhow::anyhow!("Check the meeting record schema."))?;
        let entity = catalog
            .key(&value["entity"], "entity")
            .context("Unknown meeting entity.")?;
        let weights = meeting
            .voting_units()
            .context("Review attendance and voting weights.")?;
        let attended = |key: &Value| {
            let Some(person) = catalog.key(key, "person") else {
                return false;
            };
            meeting.attendees.iter().enumerate().any(|(i, a)| {
                a.attended
                    && catalog.key(&value["attendees"][i]["person"], "person") == Some(person)
            })
        };
        let attendance = Attendance {
            listed: meeting.attendees.len(),
            present: meeting.attendees.iter().filter(|a| a.attended).count(),
            chair_present: attended(&value["chair"]),
            secretary_present: meeting
                .secretary
                .as_ref()
                .map(|_| attended(&value["secretary"])),
            missing_weights: meeting
                .attendees
                .iter()
                .filter(|a| a.voting_units.is_none())
                .count(),
            listed_units: weights.listed.map(decimal),
            present_units: weights.present.map(decimal),
        };
        let minutes_approved_on = meeting
            .minutes_approved_on
            .as_ref()
            .map(|date| day(&date.0))
            .transpose()?
            .filter(|d| *d <= cutoff);
        let mut findings = Vec::new();
        if minutes_approved_on.is_none() {
            findings.push("No dated minutes approval through this day.");
        }
        if meeting.format != MeetingFormat::WrittenConsent && !attendance.chair_present {
            findings.push("Confirm attendance by the recorded chair.");
        }

        let mut motions = Vec::new();
        let mut has_votes = false;
        for (i, motion) in meeting.resolutions.iter().enumerate() {
            let cast = motion
                .cast_nanos()
                .context("Check the recorded vote counts.")?;
            has_votes |= cast > 0;
            let comparison = match weights.present {
                None => Comparison::UnknownWeights,
                Some(n) if cast > n => Comparison::CheckProxy,
                Some(_) => Comparison::WithinPresentUnits,
            };
            motions.push(Motion {
                number: i + 1,
                recorded_outcome: motion.outcome,
                cast: decimal(cast),
                comparison,
                matches_simple_majority: motion.matches_simple_majority(),
            });
        }
        if has_votes && attendance.listed == 0 {
            findings.push("Record participation for the reported votes.");
        }
        if motions
            .iter()
            .any(|m| m.comparison == Comparison::CheckProxy)
        {
            findings.push("Votes exceed present units. Check representation or proxy evidence.");
        }
        if motions
            .iter()
            .any(|m| m.matches_simple_majority == Some(false))
        {
            findings.push(
                "Check the decision rule. The recorded outcome differs from a simple majority.",
            );
        }
        let mut actions = Vec::new();
        for (i, item) in meeting.action_items.iter().enumerate() {
            let due_date = day(&item.due_date.0)?;
            let completed_on = item
                .completed_on
                .as_ref()
                .map(|date| day(&date.0))
                .transpose()?
                .filter(|d| *d <= cutoff);
            let status = match completed_on {
                Some(done) if done > due_date => Status::CompletedLate,
                Some(_) => Status::Completed,
                None if due_date > cutoff => Status::Upcoming,
                None if due_date == cutoff => Status::Due,
                None => Status::Overdue,
            };
            let owner_in_service = completed_on.is_none().then(|| {
                roster
                    .coverage(catalog, Some(entity), &value["action_items"][i]["owner"])
                    .is_some()
            });
            actions.push(Action {
                number: i + 1,
                due_date,
                status,
                completed_on,
                owner_in_service,
                undated_completion: item.completed && item.completed_on.is_none(),
            });
        }
        if actions.iter().any(|a| a.undated_completion) {
            findings
                .push("Confirm a date for each reported completion. Undated items remain open.");
        }
        if actions.iter().any(|a| a.status == Status::Overdue) {
            findings.push("Follow up overdue work.");
        }
        if actions.iter().any(|a| a.owner_in_service == Some(false)) {
            findings.push("Confirm a current owner for open work in this entity.");
        }
        Ok(Self {
            number,
            entity_number,
            held_on: day(&meeting.held_on.0)?,
            kind: meeting.kind,
            minutes_approved_on,
            attendance,
            motions,
            actions,
            findings,
        })
    }
}

impl Report {
    /// Validate the complete checkout, then select held meetings and dated
    /// evidence through the end of the given day. Keep the checkout stable.
    pub fn review(root: &Path, dir: &str, as_of: &str, entity: Option<&str>) -> Result<Self> {
        let as_of = day(as_of)?;
        let snapshot = checked_snapshot_with(root, dir, &[
            ("knowledge/meetings/", "meeting-record"),
            ("people/team/", "person"),
            ("people/assignments/", "work-assignment"),
            ("people/contracts/", "employment-contract"),
            ("people/terminations/", "termination"),
        ]).map_err(|_| anyhow::anyhow!("Check the company, meeting records and links with corpospec validate and report links."))?;
        let catalog = Catalog::new(&snapshot)?;
        let selection = entity
            .map(|key| {
                catalog
                    .key(&Value::from(key), "entity")
                    .context("Select a local entity by ID or filename.")
            })
            .transpose()?;
        let roster = Roster::build(&catalog, as_of)?;
        let mut scope = Vec::new();
        let mut rows = 0;
        for (file, v) in snapshot.records() {
            if !corpospec_types::root_for_path(file).is_some_and(|r| r.slug == "meeting-record") {
                continue;
            }
            let owner = catalog
                .key(&v["entity"], "entity")
                .context("Unknown meeting entity.")?;
            let held = day(v["held_on"].as_str().context("Missing meeting date.")?)?;
            if held > as_of || selection.is_some_and(|key| key != owner) {
                continue;
            }
            for field in ["attendees", "resolutions", "action_items"] {
                rows += v[field].as_array().context("Missing meeting rows.")?.len();
            }
            ensure!(
                scope.len() < 4096 && rows <= 65_536,
                "Reduce the scope to at most 4,096 meetings and 65,536 detail rows."
            );
            scope.push((held, file, owner, v));
        }
        scope.sort_unstable_by_key(|&(held, file, _, _)| (held, file));
        let mut entities = BTreeMap::new();
        let mut meetings = Vec::new();
        let mut actions = Counts::default();
        for (_, _, owner, value) in scope {
            let next = entities.len() + 1;
            let entity_number = *entities.entry(owner).or_insert(next);
            let record = Meeting::project(
                value,
                &catalog,
                &roster,
                as_of,
                meetings.len() + 1,
                entity_number,
            )?;
            for action in &record.actions {
                match action.status {
                    Status::Upcoming => actions.upcoming += 1,
                    Status::Due => actions.due += 1,
                    Status::Overdue => actions.overdue += 1,
                    Status::Completed => actions.completed += 1,
                    Status::CompletedLate => {
                        actions.completed += 1;
                        actions.late += 1;
                    }
                }
            }
            meetings.push(record);
        }
        actions.open = actions.upcoming + actions.due + actions.overdue;
        let passed = !meetings.is_empty() && meetings.iter().all(|m| m.findings.is_empty());
        Ok(Self {
            as_of,
            passed,
            actions,
            meetings,
            basis: "Operational follow-up in the current checkout. Minutes approval and vote counts are recorded claims. Missing voting weights stay unknown. Voting authority, quorum and legal effect are not assessed.",
        })
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Select at least one held meeting and resolve the follow-up findings."
        );
        Ok(())
    }
}
