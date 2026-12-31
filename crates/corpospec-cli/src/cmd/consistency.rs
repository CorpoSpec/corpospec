use std::path::Path;

use anyhow::{Result, ensure};
use colored::Colorize;

use super::analytics::{self, Records};
use corpospec_bridge::{
    consistency::{ConsistencyInputs, ConsistencyReview},
    today,
};
use corpospec_ontology::{
    ConsistencyReport, ConsistencyStatus, ConsistencyViolation, ViolationSeverity,
};
use corpospec_report::freshness;
use serde_json::json;

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    as_of: Option<String>,
    metric_freshness: bool,
    deny_errors: bool,
    format: OutputFormat,
) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let current = as_of.unwrap_or_else(today);
    let mut observations = Vec::new();
    let mut freshness = None;
    let mut readings = Vec::new();
    let mut missing = Vec::new();
    if !metric_freshness {
        for snapshot in records.values("metrics/snapshots")? {
            readings.extend(corpospec_report::loader::snapshot_rows(
                &snapshot,
                &mut missing,
            )?);
        }
    }
    let mut okrs = records.list("governance/strategy/okrs")?;
    if metric_freshness
        || !okrs.is_empty()
        || !readings.is_empty()
        || !missing.is_empty()
        || records.directory("metrics/definitions")?.is_some()
        || records.directory("metrics/observations")?.is_some()
    {
        let snapshot = corpospec_report::inventory::Snapshot::load(&root.join(corpospec_dir_name))?;
        if metric_freshness {
            let review = freshness::review(&snapshot, &current)?;
            observations = review.availability;
            freshness = Some(review.summary);
        } else {
            observations = snapshot.consistency_coverage(&readings, &missing)?;
        }
        snapshot.resolve_okr_metrics(&mut okrs)?;
    }
    let ConsistencyReview {
        mut report,
        mut skipped,
    } = ConsistencyInputs {
        contracts: &records.list("legal/contracts")?,
        metrics: &records.list("metrics/definitions")?,
        observations: &observations,
        okrs: &okrs,
        equity: Some(&records.equity()?),
        statements: &records.statements(true)?.models,
    }
    .check(&current)?;
    if let Some(review) = &freshness {
        if review.current_scopes + review.stale_scopes == 0 {
            skipped.push("metric freshness (no readings yet)");
        } else {
            report.include("Metric freshness", cadence_report(review));
        }
    }
    match format {
        OutputFormat::Text => {
            print_text(&report);
            println!(
                "  As of {current} UTC for contract expiry and reading checks. Other checks use the current files."
            );
            if let Some(review) = &freshness {
                println!(
                    "  Reading age across {} metrics. {} current scopes, {} stale scopes across {} stale metrics, {} unavailable metrics.",
                    review.definitions,
                    review.current_scopes,
                    review.stale_scopes,
                    review.stale_metrics,
                    review.unavailable_metrics
                );
                println!("  {} {}", review.basis, review.limits);
            }
            println!("  Skipped  {}", skipped.join(", "));
        }
        _ => {
            let mut details = json!({"as_of":current,"skipped":skipped});
            if let Some(review) = freshness {
                details["metric_freshness"] = serde_json::to_value(review)?;
            }
            output::render(&analytics::with_details(&report, details)?, format)?;
        }
    }
    ensure!(
        !deny_errors || report.errors == 0,
        "Resolve the consistency errors listed in the report."
    );
    Ok(())
}

fn cadence_report(summary: &freshness::Summary) -> ConsistencyReport {
    let violations: Vec<_> = summary
        .stale()
        .map(|id| {
            let label = id.map_or_else(
                || "A restricted metric".to_owned(),
                |name| format!("Metric '{name}'"),
            );
            ConsistencyViolation {
                check: "metric_freshness".to_string(),
                severity: ViolationSeverity::Warning,
                pillars: vec!["metrics".to_string()],
                description: format!(
                    "{label} has at least one known scope past its reporting cadence."
                ),
            }
        })
        .collect();
    ConsistencyReport {
        checks_run: 1,
        warnings: violations.len(),
        errors: 0,
        status: if violations.is_empty() {
            ConsistencyStatus::Healthy
        } else {
            ConsistencyStatus::Attention
        },
        violations,
    }
}

fn print_text(report: &ConsistencyReport) {
    println!("{}", "Consistency Report".bold());
    println!();

    let status_str = match report.status {
        ConsistencyStatus::Healthy => "Healthy".green().to_string(),
        ConsistencyStatus::Attention => "Attention".yellow().to_string(),
        ConsistencyStatus::Critical => "Critical".red().to_string(),
    };

    println!("  Status:   {}", status_str);
    println!("  Checks:   {}", report.checks_run);
    println!("  Errors:   {}", report.errors);
    println!("  Warnings: {}", report.warnings);
    println!();

    if report.checks_run == 0 {
        println!("  Insufficient data to run checks.");
    } else if report.violations.is_empty() {
        println!("  No violations in the checks performed.");
    } else {
        for v in &report.violations {
            let severity = match v.severity {
                ViolationSeverity::Error => "ERROR".red().bold().to_string(),
                ViolationSeverity::Warning => "WARN".yellow().to_string(),
            };
            println!(
                "  [{}] {} ({})",
                severity,
                v.description,
                v.pillars.join(", ")
            );
        }
    }
}
