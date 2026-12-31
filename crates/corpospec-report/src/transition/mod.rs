//! Private review of effective entity changes and unresolved work.
//! Never substitute the checkout's undated scalar status for a missing event.
mod operational;
mod work;

use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use corpospec_types::{
    StatusActive,
    entity_lifecycle::{self, Decision},
    root_for_path,
};
use corpospec_validate::{
    InsightFilter, layers::transition::Register, runner::run_structured_with_dir,
};
use serde::Serialize;
use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};
pub use work::{Quantity, Review};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Inclusive effective date (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Inclusive recording cutoff for lifecycle events, defaults to --as-of
    #[arg(long)]
    known_on: Option<String>,
    /// Select a single local entity ID or file path without the extension
    #[arg(long)]
    entity: Option<String>,
    /// Save a new private offline review
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require anchored histories and no outstanding review items
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub as_of: String,
    pub known_on: String,
    pub work_through: String,
    pub basis: &'static str,
    pub entities: Vec<Entity>,
    pub work: Vec<Review>,
    pub manual_review: Vec<Review>,
    pub passed: bool,
}

#[derive(Debug, Serialize)]
pub struct Entity {
    pub entity: String,
    pub history: &'static str,
    pub status: Option<StatusActive>,
    pub terminal_on: Option<String>,
    pub reason: Option<&'static str>,
    pub events: Vec<Decision>,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let report = Report::review(
            &self.root,
            &self.corpospec_dir,
            &self.as_of,
            self.known_on.as_deref().unwrap_or(&self.as_of),
            self.entity.as_deref(),
        )?;
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("transition.html"), &report, path)?;
        }
        Ok(report)
    }
}

fn guard(path: &str) -> Result<()> {
    let lower = path.to_ascii_lowercase();
    if [
        "entity/lifecycle/",
        "entity/company",
        "legal/contracts/",
        "legal/agreements/obligations/",
        "financials/subledger/invoices-issued/",
        "financials/subledger/invoices-received/",
        "financials/subledger/bank-transactions/",
        "commercial/subscriptions/",
        "operations/service-series/",
        "operations/returns/",
        "operations/stock-movements/",
        "governance/board/",
        "governance/delegations/",
        "people/hiring/entries/",
        "people/contracts/",
        "people/assignments/",
        "people/terminations/",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
    {
        ensure!(
            path.ends_with(".yaml") && root_for_path(path).is_some(),
            "Use registered .yaml paths for transition evidence."
        );
    }
    Ok(())
}

impl Report {
    pub fn review(
        root: &Path,
        dir: &str,
        as_of: &str,
        known_on: &str,
        entity: Option<&str>,
    ) -> Result<Self> {
        entity_lifecycle::replay(&[], as_of, known_on).map_err(anyhow::Error::msg)?;
        let snapshot = Snapshot::load_guarded(&root.join(dir), guard)?;
        ensure!(
            snapshot.inventory().invalid == 0
                && run_structured_with_dir(root, None, dir, InsightFilter::All)?.total_errors == 0,
            "Invalid company records. Run corpospec validate before reviewing a transition."
        );
        ensure!(
            !crate::links::Report::all(&snapshot)?.has_blocking_references(),
            "Resolve broken or ambiguous references before reviewing a transition."
        );
        let register = Register::from_documents(snapshot.records()).map_err(anyhow::Error::msg)?;
        let select = entity
            .map(|key| {
                register
                    .identity(key, "entity")
                    .context("Unknown or ambiguous entity.")
            })
            .transpose()?;
        let mut entities = Vec::new();
        for doc in snapshot.documents.get("entity").into_iter().flatten() {
            let key = doc["id"]
                .as_str()
                .and_then(|s| register.identity(s, "entity"))
                .context("Invalid entity identity.")?;
            if select.is_some_and(|id| id != key) {
                continue;
            }
            let mut item = Entity {
                entity: key.to_owned(),
                history: "unsupported",
                status: None,
                terminal_on: None,
                reason: None,
                events: Vec::new(),
            };
            match register.replay(key, as_of, known_on) {
                Ok(timeline) => {
                    item.history = if timeline.anchored {
                        "anchored"
                    } else if timeline.events.is_empty() {
                        "unobserved"
                    } else {
                        "partial"
                    };
                    item.status = timeline.status;
                    item.terminal_on = timeline.terminal_on;
                    item.events = timeline.events;
                }
                Err(reason) => item.reason = Some(reason),
            }
            entities.push(item);
        }
        entities.sort_unstable_by(|a, b| a.entity.cmp(&b.entity));
        let through = as_of.min(known_on);
        let (work, manual_review) = work::outstanding(&snapshot, &register, &entities, through)?;
        let passed = !entities.is_empty()
            && entities.iter().all(|e| e.history == "anchored")
            && work.is_empty()
            && manual_review.is_empty();
        Ok(Self {
            as_of: as_of.into(),
            known_on: known_on.into(),
            work_through: through.into(),
            entities,
            work,
            manual_review,
            passed,
            basis: "Lifecycle events use both cutoffs. Work uses current checkout records dated through the earlier cutoff. Contract and invoice statuses have no recording dates. Review future commitments, ownership and settlement separately. This review cannot confirm authority, counterparty acceptance or a transfer.",
        })
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Transition review needs an observed formation or registration for each selected entity and no outstanding review items."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut out = format!(
            "Entity transitions   Effective {}   Known {}   {}\n{}\n",
            self.as_of,
            self.known_on,
            if self.passed { "PASS" } else { "REVIEW" },
            self.basis
        );
        if self.entities.is_empty() {
            out.push_str("No entity records.\n");
        }
        for entry in &self.entities {
            let _ = writeln!(
                out,
                "\n{}   {}   {}",
                entry.entity,
                entry.history,
                entry
                    .status
                    .as_ref()
                    .map(label)
                    .unwrap_or_else(|| "unknown".into())
            );
            if let Some(reason) = entry.reason {
                let _ = writeln!(out, "  {reason}");
            }
            for step in &entry.events {
                let _ = writeln!(
                    out,
                    "  {}   recorded {}   {}   {}   {}",
                    step.effective_date,
                    step.recorded_date.as_deref().unwrap_or("unknown"),
                    label(&step.event),
                    label(&step.disposition),
                    step.id
                );
                if let Some(prior) = &step.corrects {
                    let _ = writeln!(out, "    Replaces {prior}");
                }
            }
        }
        let _ = writeln!(out, "\nWork through {}", self.work_through);
        for (heading, queue) in [
            ("Handoff review", &self.work),
            ("Manual verification", &self.manual_review),
        ] {
            let _ = writeln!(out, "\n{heading}   {}", queue.len());
            for row in queue {
                let _ = write!(
                    out,
                    "  {}   {}   {}   {}",
                    row.date,
                    row.entity.as_deref().unwrap_or("Owner unassigned"),
                    row.id,
                    row.reason
                );
                if let Some(q) = &row.quantity {
                    let _ = write!(out, "   {} × {}", q.value, q.unit);
                }
                out.push('\n');
            }
        }
        out
    }
}

fn label(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
        .unwrap_or_default()
}
