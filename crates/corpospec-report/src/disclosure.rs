//! Private comparison of dated inventories and additive impact observations.
//! The exported data omits personnel, raw evidence and free-text claims.
use crate::inventory::Snapshot;
use anyhow::{Result, ensure};
use corpospec_validate::{
    InsightFilter,
    layers::disclosure::{self, Assurance, Review, Totals},
    runner::run_structured_with_dir,
};
use serde::Serialize;
use std::{fmt::Write as _, path::PathBuf};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Review completed periods and available records through YYYY-MM-DD
    #[arg(long)]
    as_of: String,
    /// Limit to one local entity ID or record path without its extension
    #[arg(long)]
    entity: Option<String>,
    /// Select one disclosure by ID or record path without its extension
    #[arg(long)]
    disclosure: Option<String>,
    /// Treat the metric as additive and compare linked impact periods with this observation
    #[arg(long, value_name = "METRIC_OBSERVATION")]
    sum_impact: Option<String>,
    /// Require scope coverage, consistent metadata and any requested impact match
    #[arg(long)]
    pub check: bool,
    /// Write a new private offline review
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Report(pub Review);

impl Options {
    pub fn run(&self) -> Result<Report> {
        let snapshot = Snapshot::load_guarded(&self.root.join(&self.corpospec_dir), |path| {
            let lower = path.to_ascii_lowercase();
            for (prefix, slug) in [
                ("sustainability/disclosures/", "sustainability-disclosure"),
                ("sustainability/emissions/", "emissions-inventory"),
                ("sustainability/observations/", "impact-observation"),
            ] {
                if lower.starts_with(prefix) {
                    ensure!(
                        path.ends_with(".yaml")
                            && path.starts_with(prefix)
                            && corpospec_types::root_for_path(path).is_some_and(|r| r.slug == slug),
                        "Use registered .yaml files in {prefix}."
                    );
                }
            }
            Ok(())
        })?;
        ensure!(
            snapshot.inventory().invalid == 0
                && run_structured_with_dir(
                    &self.root,
                    None,
                    &self.corpospec_dir,
                    InsightFilter::All
                )?
                .total_errors
                    == 0,
            "Company validation failed. Run corpospec validate before reviewing a disclosure."
        );
        ensure!(
            !crate::links::Report::all(&snapshot)?.has_blocking_references(),
            "Resolve broken or ambiguous references before reviewing a disclosure."
        );
        let report = Report(disclosure::review(
            snapshot.records(),
            &self.as_of,
            self.entity.as_deref(),
            self.disclosure.as_deref(),
            self.sum_impact.as_deref(),
        )?);
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("disclosure.html"), &report, path)?;
        }
        Ok(report)
    }
}

fn amount(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or("—")
}

fn scopes(t: &Totals) -> String {
    format!(
        "Scope 1 {}   Scope 2 location {}   Scope 2 market {}   Scope 3 {}",
        amount(&t.scope1),
        amount(&t.location),
        amount(&t.market),
        amount(&t.scope3)
    )
}

fn label(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
        .unwrap_or_default()
}

fn assurance(a: &Assurance) -> String {
    let stated = |yes| if yes { "present" } else { "absent" };
    let mut result = format!(
        "Declared assurance {}   Provider {}",
        label(&a.level),
        stated(a.provider_named)
    );
    if let Some(opinion) = a.opinion_referenced {
        let _ = write!(result, "   Opinion reference {}", stated(opinion));
    }
    result
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.0.passed,
            "Review disclosure coverage and any requested impact comparison."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let r = &self.0;
        let mut out = format!(
            "Disclosure review   {}   {}\n{}\nAll emissions in tonnes CO2e. A dash means no comparable value.\n",
            r.as_of,
            if r.passed { "CHECKS PASS" } else { "REVIEW" },
            r.basis
        );
        for d in &r.disclosures {
            let _ = writeln!(
                out,
                "\n{}   {}   {} to {}\n{}",
                d.id,
                d.entity,
                d.start,
                d.end,
                assurance(&d.assurance)
            );
            let _ = write!(out, "Created {}", d.created);
            if let Some(status) = d.declared_status {
                let _ = write!(out, "   Checkout status {}", label(&status));
            }
            if let Some(day) = d.filed {
                let _ = write!(out, "   Filed {day}");
            }
            let _ = writeln!(
                out,
                "\n{}\nTotal with location method {}   Total with market method {}",
                scopes(&d.totals),
                amount(&d.location_total),
                amount(&d.market_total)
            );
            for i in &d.inventories {
                let _ = writeln!(
                    out,
                    "  {}   {} to {}   Created {}   {}   {} lines\n  {}\n  {}",
                    i.id,
                    i.start,
                    i.end,
                    i.created,
                    label(&i.boundary),
                    i.lines,
                    scopes(&i.totals),
                    assurance(&i.assurance)
                );
            }
            for f in &d.findings {
                let _ = writeln!(out, "  {f}");
            }
        }
        if let Some(i) = &r.impact {
            let _ = writeln!(
                out,
                "\n{}   {} to {}   Recorded {}\nComponents {} {}   Recorded {} {}\n{}",
                i.observation,
                i.start,
                i.end,
                i.recorded_on,
                i.sum,
                i.unit,
                i.recorded,
                i.unit,
                i.basis
            );
            for p in &i.parts {
                let _ = writeln!(
                    out,
                    "  {}   {} to {}   {} {}",
                    p.id, p.start, p.end, p.value, i.unit
                );
            }
        }
        for f in &r.findings {
            let _ = writeln!(out, "  {f}");
        }
        out
    }
}
