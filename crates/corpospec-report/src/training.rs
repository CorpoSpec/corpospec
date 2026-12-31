//! Aggregate training coverage. No personal identifiers, scores, receipts,
//! module labels or operator assignments enter the report or CLI diagnostics.
use crate::stock::checked_snapshot_with;
use anyhow::{Result, anyhow, ensure};
use corpospec_validate::layers::training::{self, Coverage};
use serde::Serialize;
use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// End of the review day (YYYY-MM-DD, UTC)
    #[arg(long)]
    as_of: String,
    /// Select one employer by local ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    /// Require dated completions for every applicable role and delivered session day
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
#[serde(transparent)]
pub struct Report(pub training::Report);

impl Report {
    /// Validate a stable local checkout, resolve aliases, then review the
    /// selected scope. The same public calculation also accepts a validated
    /// in-memory inventory via `corpospec_validate::layers::training::review`.
    pub fn review(
        root: &Path,
        corpospec_dir: &str,
        as_of: &str,
        entity: Option<&str>,
    ) -> Result<Self> {
        let snapshot = checked_snapshot_with(
            root,
            corpospec_dir,
            &[
                ("people/training/", "training-module"),
                ("people/training-completions/", "training-completion"),
                ("people/team/", "person"),
                ("people/roles/", "role"),
                ("people/assignments/", "work-assignment"),
                ("people/contracts/", "employment-contract"),
                ("people/terminations/", "termination"),
                ("operations/service-series/", "service-series"),
            ],
        ).map_err(|_| anyhow!("Check the local records with corpospec validate and report links before reviewing training."))?;
        Ok(Self(training::review(snapshot.records(), as_of, entity)?))
    }
}

fn summary(text: &mut String, heading: &str, coverage: &Coverage) {
    writeln!(
        text,
        "{heading} · {} {} · {} unassessed · {} outside scope",
        coverage.subjects,
        if coverage.subjects == 1 {
            "subject"
        } else {
            "subjects"
        },
        coverage.unassessed,
        coverage.outside_scope
    )
    .unwrap();
    writeln!(text, "  Requirements · {} of {} completed · {} waived · {} expired · {} overdue · {} pending · {} missing",
        coverage.completed, coverage.required, coverage.waived, coverage.expired,
        coverage.overdue, coverage.pending, coverage.missing).unwrap();
}

impl Report {
    pub fn text(&self) -> String {
        let r = &self.0;
        let mut text = format!(
            "Training coverage · {} · {} · {}\n",
            r.as_of,
            if r.single_entity {
                "Selected employer"
            } else {
                "All employers"
            },
            if r.passed {
                "Covered"
            } else {
                "Review required"
            }
        );
        summary(&mut text, "Current staff by employer", &r.current);
        writeln!(
            text,
            "{} delivered sessions through cutoff",
            r.delivered_sessions
        )
        .unwrap();
        summary(&mut text, "Operator session-days (UTC)", &r.delivered);
        for (date, row) in &r.days {
            summary(&mut text, date, row);
        }
        text.push_str("Based on recorded policies and completions. Receipts are unverified. Waivers do not establish training.\n");
        text
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.0.passed,
            "Training coverage requires review. Supply applicable policies and dated completions for all mandatory requirements."
        );
        Ok(())
    }
}
