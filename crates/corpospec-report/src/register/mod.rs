//! Value-minimized, current-checkout register. This view has no historical
//! cutoff. A populated field does not establish that its contents are true.
mod policy;
mod summaries;
#[cfg(test)]
mod tests;

use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use clap::Args;
pub use policy::{Treatment, verify_paths};
use serde::Serialize;
use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

#[derive(Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Limit to one published pillar, or root for the company manifest.
    #[arg(long, conflicts_with = "schema")]
    pillar: Option<String>,
    /// Inspect one registered record type, including unused fields.
    #[arg(long)]
    schema: Option<String>,
    /// Include types without registered documents in this checkout.
    #[arg(long)]
    include_unused: bool,
    /// Expand every field decision in terminal output.
    #[arg(long)]
    fields: bool,
    /// Write a private interactive review to a new local HTML file.
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require at least one valid registered document in the selected scope.
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub path: String,
    pub treatment: Treatment,
    /// None means intentionally withheld, not zero.
    pub records: Option<usize>,
    /// Repeated rows inside a single document contribute separate observations.
    pub samples: usize,
    pub summary: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub schema: String,
    pub pillar: &'static str,
    pub description: &'static str,
    pub records: usize,
    pub summarized: usize,
    pub presence: usize,
    pub withheld: usize,
    pub fields: Vec<Field>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub records: usize,
    pub populated_types: usize,
    pub field_paths: usize,
    pub summarized: usize,
    pub presence: usize,
    pub withheld: usize,
    pub entries: Vec<Entry>,
    #[serde(skip)]
    expanded: bool,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let mut report = Report::load(
            &self.root.join(&self.corpospec_dir),
            self.pillar.as_deref(),
            self.schema.as_deref(),
            self.include_unused,
        )?;
        report.expanded |= self.fields;
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("review.html"), &report, path)?;
        }
        Ok(report)
    }
}

impl Report {
    pub fn load(
        dir: &Path,
        pillar: Option<&str>,
        schema: Option<&str>,
        include_unused: bool,
    ) -> Result<Self> {
        let snapshot = Snapshot::load_guarded(dir, |path| {
            let lower = path.to_ascii_lowercase();
            let canonical = lower
                .strip_suffix(".yml")
                .map(|stem| format!("{stem}.yaml"));
            if let Some(expected) =
                corpospec_types::root_for_path(canonical.as_deref().unwrap_or(&lower))
            {
                ensure!(
                    path.ends_with(".yaml")
                        && corpospec_types::root_for_path(path)
                            .is_some_and(|s| s.slug == expected.slug),
                    "Use canonical YAML paths."
                );
            }
            Ok(())
        })
        .map_err(|_| {
            anyhow::anyhow!(
                "Check the company directory, YAML records, unique IDs and registered paths."
            )
        })?;
        Self::project(&snapshot, pillar, schema, include_unused)
    }

    /// Check every schema and path, including those outside the requested
    /// filter. Sensitive fields are discarded before serialization.
    pub fn project(
        snapshot: &Snapshot,
        pillar: Option<&str>,
        schema: Option<&str>,
        include_unused: bool,
    ) -> Result<Self> {
        let catalog = &snapshot.inventory().roots;
        ensure!(
            snapshot.inventory().invalid == 0,
            "Invalid company records. Run corpospec validate before reviewing the register."
        );
        ensure!(
            pillar.is_none() || schema.is_none(),
            "Select a pillar or a schema."
        );
        ensure!(
            pillar.is_none_or(|p| catalog.values().any(|d| d.pillar == p)),
            "Unknown register pillar."
        );
        ensure!(
            schema.is_none_or(|s| catalog.contains_key(s)),
            "Unknown register schema."
        );
        let policy = policy::policy()?;
        ensure!(
            catalog
                .keys()
                .map(String::as_str)
                .eq(policy.keys().copied()),
            "Register schema list requires review."
        );
        let mut entries = Vec::new();
        for (slug, usage) in catalog {
            let rules = policy::expand(slug, &policy[slug.as_str()], usage.fields.keys())?;
            if pillar.is_some_and(|s| usage.pillar != s)
                || schema.is_some_and(|s| s != slug)
                || (!include_unused && schema.is_none() && usage.records == 0)
            {
                continue;
            }
            let docs = snapshot.evidence(slug);
            let mut fields = Vec::new();
            for (path, rule) in &rules {
                let records = (rule.kind != Treatment::Withhold).then(|| usage.fields[*path]);
                let (samples, summary) = summaries::summarize(docs, path, *rule)
                    .with_context(|| format!("Review the register treatment of {slug}.{path}."))?;
                fields.push(Field {
                    path: (*path).into(),
                    treatment: rule.kind,
                    records,
                    samples,
                    summary,
                });
            }
            let withheld = fields
                .iter()
                .filter(|f| f.treatment == Treatment::Withhold)
                .count();
            let presence = fields
                .iter()
                .filter(|f| f.treatment == Treatment::Presence)
                .count();
            entries.push(Entry {
                schema: slug.clone(),
                pillar: usage.pillar,
                description: usage.summary,
                records: usage.records,
                summarized: fields.len() - withheld - presence,
                presence,
                withheld,
                fields,
            });
        }
        entries.sort_by(|a, b| a.pillar.cmp(b.pillar).then_with(|| a.schema.cmp(&b.schema)));
        Ok(Self {
            records: entries.iter().map(|r| r.records).sum(),
            populated_types: entries.iter().filter(|r| r.records > 0).count(),
            field_paths: entries.iter().map(|r| r.fields.len()).sum(),
            summarized: entries.iter().map(|r| r.summarized).sum(),
            presence: entries.iter().map(|r| r.presence).sum(),
            withheld: entries.iter().map(|r| r.withheld).sum(),
            entries,
            expanded: schema.is_some(),
        })
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.records > 0,
            "No registered documents in the selection."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let count = |n, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let mut out = format!(
            "Private field register · current checkout\n{} · {} · {}\n{} summary rules · {} presence only · {} withheld\n",
            count(self.records, "document"),
            count(self.populated_types, "populated type"),
            count(self.field_paths, "field path"),
            self.summarized,
            self.presence,
            self.withheld
        );
        for entry in &self.entries {
            writeln!(
                out,
                "\n{} / {} · {}",
                entry.pillar,
                entry.schema,
                count(entry.records, "document")
            )
            .unwrap();
            for field in &entry.fields {
                if self.expanded || field.summary.is_some() {
                    let result = match (&field.records, &field.summary) {
                        (None, _) => "withheld".to_owned(),
                        (Some(n), Some(s)) => {
                            format!(
                                "{s} · {} in {}",
                                count(field.samples, "observation"),
                                count(*n, "document")
                            )
                        }
                        (Some(0), None) => "no recorded value".to_owned(),
                        (Some(n), None) => format!("{} · presence only", count(*n, "document")),
                    };
                    writeln!(out, "  {}  {result}", field.path).unwrap();
                }
            }
        }
        out.push_str("\nCounts cover registered documents. Empty optional fields are allowed. A status is a declaration. Use the dated reports to verify an outcome.\n");
        out
    }
}
