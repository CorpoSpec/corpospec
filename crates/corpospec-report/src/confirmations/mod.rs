//! Match independently signed readings against the exact local documents
//! used in a measurement plan or recurring-service review. No signing,
//! key discovery or provider calls are performed by the report.
mod inventory;
#[cfg(test)]
mod tests;
use crate::{inventory::Snapshot, measures};
use anyhow::{Context, Result, ensure};
use clap::Args;
use corpospec_ontology::evidence::{Bundle, BundleVersion, Expected, Policy};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    fmt::Write as _,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Args)]
#[command(group(clap::ArgGroup::new("selection").required(true).args(["record","plan","subscriptions"])))]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Local metric or impact observation ID. Repeat to select several.
    #[arg(long)]
    record: Vec<String>,
    /// Confirm the observation values used in a local measure plan.
    #[arg(long)]
    plan: Option<PathBuf>,
    /// Confirm readings covering subscription days in the policy window.
    #[arg(long)]
    subscriptions: bool,
    /// Operator-supplied trust policy, provisioned separately from observations.
    #[arg(long)]
    policy: PathBuf,
    /// Signed observations in the existing evidence bundle format.
    #[arg(long)]
    evidence: Option<PathBuf>,
    /// Review date, inclusive. Use a completed policy window.
    #[arg(long)]
    as_of: String,
    /// Export expected events into a new private JSON file for verify-events.
    #[arg(long, conflicts_with = "html")]
    inventory: Option<PathBuf>,
    /// Write a private offline review in a new file.
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require both the source checks and independent confirmations.
    #[arg(long)]
    pub check: bool,
}

/// Reading facts deliberately omit map references, customer dimensions,
/// method text, contact data, raw payloads and private key material.
#[derive(Debug, Serialize)]
pub struct Reading {
    pub id: String,
    pub record: String,
    pub entity: String,
    pub start: String,
    pub end: String,
    pub recorded_on: Option<String>,
    pub value: String,
    pub unit: String,
    pub confirmed_by: Vec<String>,
    pub contradicted_by: Vec<String>,
    pub state: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub book: String,
    pub start: String,
    pub end: String,
    pub as_of: String,
    pub basis: &'static str,
    pub source_checks: Option<bool>,
    pub quorum: u8,
    pub sources: Vec<String>,
    pub unexpected: Vec<String>,
    pub readings: Vec<Reading>,
    pub confirmed: usize,
    pub passed: bool,
}

pub(crate) fn read<T: DeserializeOwned + JsonSchema>(path: &Path) -> Result<T> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Use a regular JSON input."
    );
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= LIMIT,
        "Limit each verification input to 16 MiB."
    );
    let decoded = serde_json::from_slice(&bytes).map_err(|_: serde_json::Error| {
        anyhow::anyhow!("Check verification input fields, versions and duplicate keys.")
    })?;
    corpospec_validate::schemas::validate_profile::<T>(&serde_json::from_slice(&bytes)?)
        .map_err(|_| anyhow::anyhow!("Check the verification input schema."))?;
    Ok(decoded)
}

pub(crate) fn export(path: &Path, expected: &Expected) -> Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, expected)?;
    writeln!(tmp)?;
    tmp.flush()?;
    tmp.persist_noclobber(path)
        .context("Select a new local inventory filename.")?;
    Ok(())
}

pub struct Selection {
    ids: BTreeSet<String>,
    basis: &'static str,
    source_checks: Option<bool>,
}
impl Selection {
    pub fn records(ids: &[String]) -> Result<Self> {
        ensure!((1..=128).contains(&ids.len()), "Select 1 to 128 readings.");
        let selected: BTreeSet<_> = ids.iter().cloned().collect();
        ensure!(ids.len() == selected.len(), "Select a reading only once.");
        Ok(Self {
            ids: selected,
            basis: "selected records",
            source_checks: None,
        })
    }
    fn plan(report: &measures::Report, policy: &Policy, as_of: &str) -> Result<Self> {
        ensure!(
            report.as_of == as_of
                && report.start == policy.start
                && report.end == policy.end
                && policy.entities.contains(&report.entity),
            "Match the measurement and trust windows, entity and review date."
        );
        let mut ids = BTreeSet::new();
        for row in &report.values {
            if row.pointer.as_deref() != Some("/value") {
                continue;
            }
            if let Some(path) = row.record.as_deref()
                && supported(path)
            {
                ids.insert(
                    path.strip_suffix(".yaml")
                        .context("Select a registered observation.")?
                        .to_owned(),
                );
            }
        }
        Ok(Self {
            ids,
            basis: "measure plan",
            source_checks: Some(report.passed),
        })
    }
    fn subscriptions(snapshot: &Snapshot, policy: &Policy, as_of: &str) -> Result<Self> {
        let mut ids = BTreeSet::new();
        let mut complete = true;
        let mut seen = BTreeSet::new();
        for sub in corpospec_validate::layers::subscriptions::review(
            snapshot.records(),
            &policy.start,
            &policy.end,
            as_of,
        )? {
            if !policy.entities.contains(&sub.entity) || sub.active_days == 0 {
                continue;
            }
            seen.insert(sub.entity);
            complete &= sub.active_days == sub.observed_days && sub.active_days == sub.billed_days;
            for period in sub.periods {
                if let Some(id) = period.observation {
                    ids.insert(id);
                }
            }
        }
        complete &= seen.len() == policy.entities.len();
        Ok(Self {
            ids,
            basis: "subscription coverage",
            source_checks: Some(complete),
        })
    }
}

fn supported(path: &str) -> bool {
    corpospec_types::root_for_path(path)
        .is_some_and(|s| matches!(s.slug, "metric-observation" | "impact-observation"))
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let policy = read::<Policy>(&self.policy)?;
        let bundle = self
            .evidence
            .as_ref()
            .map(|p| read::<Bundle>(p))
            .transpose()?;
        let (snapshot, selection) = if let Some(path) = &self.plan {
            let (result, snapshot) = measures::review(&self.root, &self.corpospec_dir, path)?;
            (snapshot, Selection::plan(&result, &policy, &self.as_of)?)
        } else {
            let snapshot = crate::stock::checked_snapshot(&self.root, &self.corpospec_dir)?;
            let selection = if self.subscriptions {
                Selection::subscriptions(&snapshot, &policy, &self.as_of)?
            } else {
                Selection::records(&self.record)?
            };
            (snapshot, selection)
        };
        let (review, expected) =
            review(&snapshot, &selection, &policy, bundle.as_ref(), &self.as_of)?;
        if let Some(path) = &self.inventory {
            export(path, &expected)?;
        }
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("review.html"), &review, path)?;
        }
        Ok(review)
    }
}

/// Use a complete validated snapshot and a separately trusted policy. An
/// inventory is a list of claims for comparison, never a confirmation.
pub fn review(
    snapshot: &Snapshot,
    selection: &Selection,
    policy: &Policy,
    bundle: Option<&Bundle>,
    as_of: &str,
) -> Result<(Report, Expected)> {
    ensure!(
        snapshot.inventory().invalid == 0,
        "Check the company records before reviewing readings."
    );
    let (events, mut records) = inventory::build(snapshot, &selection.ids, policy, as_of)?;
    let expected = policy.inventory(events)?;
    let empty = Bundle {
        version: BundleVersion::V1,
        envelopes: vec![],
    };
    let checked = policy.verify(&expected, bundle.unwrap_or(&empty), as_of)?;
    // Policy::verify authenticates the exact bytes before we read any
    // envelope metadata here. A signature made before a reading was
    // recorded cannot attest to that particular record revision.
    let mut issued = std::collections::BTreeMap::new();
    for envelope in &bundle.unwrap_or(&empty).envelopes {
        let statement: corpospec_ontology::evidence::Statement =
            serde_json::from_str(&envelope.payload)
                .context("Check the verified statement date.")?;
        issued.insert(envelope.source.as_str(), statement.issued_on);
    }
    let mut readings = Vec::new();
    let mut confirmed = 0;
    for c in checked.checks {
        let mut row = records
            .remove(&c.id)
            .context("Unexpected confirmation identifier.")?;
        for source in &c.confirmed_by {
            ensure!(
                issued.get(source.as_str()).is_some_and(|date| row
                    .recorded_on
                    .as_ref()
                    .is_none_or(|recorded| recorded <= date)),
                "Require a confirmation issued on or after the recording date."
            );
        }
        row.state = if c.passed {
            confirmed += 1;
            "confirmed"
        } else if !c.contradicted_by.is_empty() {
            "contradicted"
        } else if c.confirmed_by.is_empty() {
            "unconfirmed"
        } else {
            "partial"
        };
        row.confirmed_by = c.confirmed_by;
        row.contradicted_by = c.contradicted_by;
        readings.push(row);
    }
    readings.sort_by(|a, b| a.record.cmp(&b.record));
    let report = Report {
        book: checked.book,
        start: policy.start.clone(),
        end: policy.end.clone(),
        as_of: checked.as_of,
        basis: selection.basis,
        source_checks: selection.source_checks,
        quorum: checked.quorum,
        sources: checked.sources,
        unexpected: checked.unexpected,
        readings,
        confirmed,
        passed: checked.passed && selection.source_checks != Some(false),
    };
    Ok((report, expected))
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Check the source review, authority agreement, quorum and unexpected events."
        );
        Ok(())
    }
    pub fn text(&self) -> String {
        let mut s = format!(
            "Measurement confirmations · {} · {} to {} · reviewed {}\n",
            self.book, self.start, self.end, self.as_of
        );
        writeln!(
            s,
            "Scope  {} · {} confirmations required per reading",
            self.basis, self.quorum
        )
        .unwrap();
        if let Some(checks) = self.source_checks {
            writeln!(
                s,
                "Source checks  {}",
                if checks { "passed" } else { "needs review" }
            )
            .unwrap();
        }
        for r in &self.readings {
            writeln!(s, "\n{}  {} {} · {}", r.record, r.value, r.unit, r.state).unwrap();
            writeln!(
                s,
                "  {} to {} · {} · {} agreed · {} disagreed",
                r.start,
                r.end,
                r.entity,
                r.confirmed_by.len(),
                r.contradicted_by.len()
            )
            .unwrap();
        }
        writeln!(
            s,
            "\n{} of {} confirmed · {} unexpected events · {}",
            self.confirmed,
            self.readings.len(),
            self.unexpected.len(),
            if self.passed {
                "Passed"
            } else {
                "Needs review"
            }
        )
        .unwrap();
        s.push_str("Only selected readings are covered. Verify source independence and real-world collection separately.\n");
        s
    }
}
