//! Private delivery review. Only anonymous counts and schedule references are
//! emitted. An observed absence never creates a new service entitlement.
use crate::inventory::Snapshot;
use anyhow::{Result, ensure};
use corpospec_types::root_for_path;
use corpospec_validate::{
    InsightFilter,
    layers::sessions::{self, Review, Totals},
    runner::run_structured_with_dir,
};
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
    /// End of the review day in UTC (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Limit output to a local entity ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    /// Require at least one series and delivery of every booked visit
    #[arg(long)]
    pub check: bool,
    /// Save a new private offline review, including when a coverage check fails
    #[arg(long)]
    html: Option<PathBuf>,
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
            crate::private_html::write(include_str!("delivery.html"), &report, path)?;
        }
        Ok(report)
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub basis: &'static str,
    #[serde(flatten)]
    pub review: Review,
}

impl Report {
    /// Use a stable, complete local snapshot. All records must validate even
    /// when output is restricted to an earlier date or a single company.
    pub fn review(
        root: &Path,
        corpospec_dir: &str,
        as_of: &str,
        entity: Option<&str>,
    ) -> Result<Self> {
        let snapshot = Snapshot::load_guarded(&root.join(corpospec_dir), |path| {
            if path
                .to_ascii_lowercase()
                .starts_with("operations/service-series/")
            {
                ensure!(
                    path.ends_with(".yaml")
                        && root_for_path(path).is_some_and(|r| r.slug == "service-series"),
                    "Use registered .yaml files in operations/service-series/."
                );
            }
            Ok(())
        })?;
        ensure!(
            snapshot.inventory().invalid == 0,
            "Invalid records. Run corpospec validate before reviewing service sessions."
        );
        let validation = run_structured_with_dir(root, None, corpospec_dir, InsightFilter::All)?;
        ensure!(
            validation.total_errors == 0,
            "Company validation failed. Run corpospec validate before reviewing service sessions."
        );
        ensure!(
            !crate::links::Report::all(&snapshot)?.has_blocking_references(),
            "Fix broken references before reviewing service sessions."
        );
        let review = sessions::reconstruct(snapshot.records(), as_of, entity)?;
        Ok(Self {
            basis: "recorded_service_delivery",
            review,
        })
    }

    pub fn text(&self) -> String {
        let mut out = format!("Service sessions through {} UTC\n", self.review.as_of);
        if self.review.series.is_empty() {
            out.push_str("No series booked in this scope.\n");
            return out;
        }
        for series in &self.review.series {
            writeln!(out, "\n{}  ·  {}", series.id, series.entity).unwrap();
            summarize(&mut out, &series.totals);
            for s in &series.sessions {
                let link = s
                    .replaces
                    .map(|n| format!(" replaces #{n}"))
                    .unwrap_or_default();
                let visits = s
                    .attended
                    .map(|n| format!("  ·  {n} attended"))
                    .unwrap_or_default();
                writeln!(
                    out,
                    "  #{}{}  {}  ·  {:?}{}",
                    s.key, link, s.starts_at, s.state, visits
                )
                .unwrap();
            }
        }
        out.push_str("\nAll selected series\n");
        summarize(&mut out, &self.review.totals);
        out
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.review.passed,
            "A complete review requires at least one series and recorded delivery of every booked visit."
        );
        Ok(())
    }
}

fn summarize(out: &mut String, t: &Totals) {
    writeln!(
        out,
        "  {} sessions delivered, including {} replacements · {} cancelled",
        t.delivered_sessions, t.replacements_delivered, t.cancelled_sessions
    )
    .unwrap();
    writeln!(
        out,
        "  {} places · {} booked visits · {} outstanding",
        t.booked_places, t.booked_visits, t.outstanding_visits
    )
    .unwrap();
    writeln!(
        out,
        "  Attendance {}/{} delivered visits · {} absent · capacity {}",
        t.attended, t.delivered_visits, t.absent, t.capacity_at_delivery
    )
    .unwrap();
}
