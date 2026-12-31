//! Reconcile the complete set of finished import attempts on one binding.
//! No connector access, record writes or untrusted key material in the report.
mod replay;
use crate::inventory::Snapshot;
use anyhow::{Context, Result, anyhow, ensure};
use corpospec_validate::{InsightFilter, runner::run_structured_with_dir};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fmt::Write as _,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Expected rows and receipts in a private local JSON file
    #[arg(long, required_unless_present = "schema")]
    manifest: Option<PathBuf>,
    /// Print the import manifest schema without reading a checkout
    #[arg(long, conflicts_with_all = ["manifest","html","check"])]
    pub schema: bool,
    /// Write a new offline review without source keys or identifiers
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require every expected row exactly once and all attempts reconciled
    #[arg(long)]
    pub check: bool,
}

/// Supply separately reviewed expectations. Hashes pin the entire record
/// revision under the same canonicalization used by the content-hash CLI.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[schemars(range(min = 1, max = 1))]
    pub version: u8,
    /// Canonical ID of one import binding.
    pub binding: String,
    pub binding_hash: String,
    pub integration_hash: String,
    /// Inclusive first and last finish dates, in YYYY-MM-DD form.
    pub from: String,
    pub as_of: String,
    #[schemars(length(min = 1, max = 10000))]
    pub expected: Vec<Expected>,
    /// Every receipt in the window, including failures.
    #[schemars(length(max = 1024))]
    pub attempts: Vec<Attempt>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    /// Nonempty strings in the exact order of the binding's key_fields.
    #[schemars(length(min = 1, max = 32))]
    pub key: Vec<String>,
    /// Canonical local ID for this revision.
    pub record: String,
    pub content_hash: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    pub run_key: String,
    pub receipt_hash: String,
    #[schemars(length(max = 10000))]
    pub accepted: Vec<Vec<String>>,
    #[schemars(length(max = 10000))]
    pub rejected: Vec<Vec<String>>,
}

impl Manifest {
    pub fn schema() -> Value {
        schemars::schema_for!(Self).into()
    }
    fn read(path: &Path) -> Result<Self> {
        const LIMIT: u64 = 8 * 1024 * 1024;
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Use a regular JSON file for the import manifest."
        );
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "Limit the manifest to 8 MiB.");
        // Deserialize directly so duplicate properties fail before a JSON
        // map can silently collapse two assertions into the last one.
        serde_json::from_slice(&bytes)
            .map_err(|_| anyhow!("Check import manifest fields, types and duplicate properties."))
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub passed: bool,
    pub from: String,
    pub as_of: String,
    pub target_schema: String,
    pub expected: usize,
    /// Unique accepted source keys with matching target ID and revision.
    pub accepted: usize,
    pub missing: usize,
    /// Accepted after an earlier dated rejection.
    pub recovered: usize,
    /// All rejected rows across attempts. One key can be rejected repeatedly.
    pub rejections: u64,
    pub attempts: Vec<Receipt>,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Serialize)]
pub struct Receipt {
    pub number: usize,
    pub started_on: String,
    pub finished_on: String,
    pub outcome: String,
    pub rows: u64,
    pub accepted: usize,
    pub rejected: u64,
    pub recovered: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub attempt: Option<usize>,
    pub reason: &'static str,
}

fn guard(path: &str) -> Result<()> {
    for (prefix, slug) in [
        ("integrations/runs/", "integration-run"),
        ("integrations/bindings/", "integration-binding"),
    ] {
        if path.to_ascii_lowercase().starts_with(prefix) {
            ensure!(
                path.starts_with(prefix)
                    && path.ends_with(".yaml")
                    && corpospec_types::root_for_path(path).is_some_and(|r| r.slug == slug),
                "Use registered .yaml files for bindings and receipts."
            );
        }
    }
    Ok(())
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let manifest = Manifest::read(self.manifest.as_deref().context("Specify --manifest.")?)?;
        let report = review(&self.root, &self.corpospec_dir, &manifest)?;
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("imports.html"), &report, path)?;
        }
        Ok(report)
    }
}

/// Check a stable local checkout. Only source keys declared in the manifest
/// can supply coverage. A valid review cannot establish upstream completeness.
pub fn review(root: &Path, dir: &str, manifest: &Manifest) -> Result<Report> {
    corpospec_validate::schemas::validate_profile::<Manifest>(&serde_json::to_value(manifest)?)
        .map_err(|_| anyhow!("Check the manifest version, list sizes and required fields."))?;
    let invalid = || {
        anyhow!("Check registered records, IDs, file paths and references with corpospec validate.")
    };
    let snapshot = Snapshot::load_guarded(&root.join(dir), guard).map_err(|_| invalid())?;
    if snapshot.inventory().invalid != 0
        || !run_structured_with_dir(root, None, dir, InsightFilter::None)
            .map_err(|_| invalid())?
            .passed
        || crate::links::Report::all(&snapshot)
            .map_err(|_| invalid())?
            .has_blocking_references()
    {
        return Err(invalid());
    }
    replay::reconcile(&snapshot, manifest)
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Review unresolved imports before relying on this batch."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut out = format!(
            "{}   {} import   {} through {}\n{} of {} expected rows matched   {} missing   {} recovered   {} rejections\n",
            if self.passed { "MATCH" } else { "HOLD" },
            self.target_schema,
            self.from,
            self.as_of,
            self.accepted,
            self.expected,
            self.missing,
            self.recovered,
            self.rejections
        );
        for r in &self.attempts {
            writeln!(
                out,
                "  Attempt {}   {}   {}   {} accepted   {} rejected   {} recovered",
                r.number, r.finished_on, r.outcome, r.accepted, r.rejected, r.recovered
            )
            .unwrap();
        }
        for issue in &self.issues {
            if let Some(attempt) = issue.attempt {
                write!(out, "  Attempt {attempt}   ").unwrap();
            }
            writeln!(out, "{}", issue.reason).unwrap();
        }
        out.push_str("Compared with the supplied manifest. Verify the source population and key mapping separately.\n");
        out
    }
}
