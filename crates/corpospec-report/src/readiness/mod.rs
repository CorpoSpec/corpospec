//! Dated review of procedures and the people recorded against them.
//! This is a private evidence summary, never an authorization to run a command.
mod review;
pub(crate) mod roster;
#[cfg(test)]
mod tests;
mod view;

use crate::{inventory::Snapshot, stock::checked_snapshot_with};
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use serde::Serialize;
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
    /// Start at one local service, process, SOP, runbook, plan or knowledge artefact
    #[arg(long)]
    from: Option<String>,
    /// Require at least one procedure or document and no unresolved findings
    #[arg(long)]
    pub check: bool,
    /// Save a new private offline review without personal details or commands
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub basis: &'static str,
    pub as_of: NaiveDate,
    pub from: Option<String>,
    pub passed: bool,
    pub records: Vec<Record>,
    pub links: Vec<Link>,
}

#[derive(Debug, Serialize)]
pub struct Record {
    /// File stem within the checkout, regardless of which alias was used.
    pub path: String,
    pub schema: &'static str,
    pub status: String,
    pub owner: Owner,
    pub due: Option<NaiveDate>,
    pub timing: Timing,
    pub drilled: Option<NaiveDate>,
    pub reviewed: Option<NaiveDate>,
    pub test: Option<Event>,
    pub execution: Option<Event>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Covered,
    /// Current coverage starts after the recorded review, drill or test.
    /// The records cannot establish a handover or the identity of a past owner.
    LaterStart,
    Unconfirmed,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    Current,
    DueToday,
    Overdue,
    Unscheduled,
}

#[derive(Debug, Serialize)]
pub struct Event {
    pub date: NaiveDate,
    pub outcome: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub field: String,
    pub message: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Link {
    pub source: String,
    pub field: String,
    pub target: String,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let report = Report::review(
            &self.root,
            &self.corpospec_dir,
            &self.as_of,
            self.from.as_deref(),
        )?;
        if let Some(path) = &self.html {
            report.write_html(path)?;
        }
        Ok(report)
    }
}

impl Report {
    /// Inspect a stable, validated company. Dates filter the evidence available
    /// on the review day. Undated status and ownership still come from this checkout.
    pub fn review(root: &Path, dir: &str, as_of: &str, from: Option<&str>) -> Result<Self> {
        let day = date(as_of)?;
        let snapshot = checked_snapshot_with(
            root,
            dir,
            &[
                ("operations/services/", "service-catalog-entry"),
                ("operations/processes/", "process-map"),
                ("operations/sops/", "sop"),
                ("operations/runbooks/", "runbook"),
                ("operations/bcp/", "business-continuity-plan"),
                ("operations/dr/", "disaster-recovery-plan"),
                ("knowledge/artefacts/", "knowledge-artefact"),
                ("knowledge/architecture/", "knowledge-artefact"),
                ("people/team/", "person"),
                ("people/roles/", "role"),
                ("people/assignments/", "work-assignment"),
                ("people/contracts/", "employment-contract"),
                ("people/terminations/", "termination"),
            ],
        )
        .map_err(|_| {
            // Parser errors can include the source line or a private filename.
            anyhow::anyhow!(
                "Check the local checkout and registered .yaml files with corpospec validate and report links."
            )
        })?;
        review::inspect(&Catalog::new(&snapshot)?, day, from)
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Review the selected procedures, current owners, deadlines and evidence. At least one document is required."
        );
        Ok(())
    }
}

fn date(raw: &str) -> Result<NaiveDate> {
    raw.parse::<NaiveDate>()
        .ok()
        .filter(|d| raw.len() == 10 && !raw.starts_with("0000") && d.to_string() == raw)
        .context("Use calendar dates in YYYY-MM-DD format for readiness.")
}

fn day(v: &Value, key: &str) -> Result<NaiveDate> {
    date(v[key].as_str().context("Missing readiness date.")?)
}

fn optional(v: &Value, key: &str) -> Result<Option<NaiveDate>> {
    v[key].as_str().map(date).transpose()
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

#[derive(Clone, Copy)]
struct Doc<'a> {
    path: &'a str,
    schema: &'static str,
    v: &'a Value,
}

// checked_snapshot_with already checks filename/ID collisions against *all*
// local records, including untyped files. Only typed rows enter this index.
pub(crate) struct Catalog<'a> {
    docs: Vec<Doc<'a>>,
    aliases: BTreeMap<&'a str, Doc<'a>>,
}
impl<'a> Catalog<'a> {
    pub(crate) fn new(snapshot: &'a Snapshot) -> Result<Self> {
        let mut docs = Vec::new();
        let mut aliases = BTreeMap::new();
        for (file, v) in snapshot.records() {
            let path = file
                .rsplit_once('.')
                .context("Expected a file extension.")?
                .0;
            let schema = corpospec_types::root_for_path(file)
                .context("Expected a registered file.")?
                .slug;
            let doc = Doc { path, schema, v };
            docs.push(doc);
            for name in [Some(file), Some(path), v["id"].as_str()]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
            {
                aliases.insert(name, doc);
            }
        }
        Ok(Self { docs, aliases })
    }

    fn resolve(&self, value: &Value) -> Option<Doc<'a>> {
        let key = value.as_str().filter(|s| !s.contains(':'))?;
        self.aliases.get(key).copied()
    }

    pub(crate) fn key(&self, value: &Value, kind: &str) -> Option<&'a str> {
        Some(self.resolve(value).filter(|r| r.schema == kind)?.path)
    }
}
