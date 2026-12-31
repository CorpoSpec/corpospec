use std::path::Path;

use anyhow::{Result, ensure};
use colored::Colorize;

use super::analytics::{self, Records};
use corpospec_bridge::{
    consistency::{ConsistencyInputs, ConsistencyReview},
    today,
};
use corpospec_ontology::{ConsistencyReport, ConsistencyStatus, ViolationSeverity};
use serde_json::json;

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    as_of: Option<String>,
    deny_errors: bool,
    format: OutputFormat,
) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let current = as_of.unwrap_or_else(today);
    let mut observations = Vec::new();
    let mut readings = Vec::new();
    let mut missing = Vec::new();
    for snapshot in records.values("metrics/snapshots")? {
        readings.extend(corpospec_report::loader::snapshot_rows(
            &snapshot,
            &mut missing,
        )?);
    }
    let mut okrs = records.list("governance/strategy/okrs")?;
    if !okrs.is_empty()
        || !readings.is_empty()
        || !missing.is_empty()
        || records.directory("metrics/definitions")?.is_some()
        || records.directory("metrics/observations")?.is_some()
    {
        let snapshot = corpospec_report::inventory::Snapshot::load(&root.join(corpospec_dir_name))?;
        observations = snapshot.consistency_coverage(&readings, &missing)?;
        snapshot.resolve_okr_metrics(&mut okrs)?;
    }
    let ConsistencyReview { report, skipped } = ConsistencyInputs {
        contracts: &records.list("legal/contracts")?,
        metrics: &records.list("metrics/definitions")?,
        observations: &observations,
        okrs: &okrs,
        equity: Some(&records.equity()?),
        statements: &records.statements(true)?.models,
    }
    .check(&current)?;
    match format {
        OutputFormat::Text => {
            print_text(&report);
            println!(
                "  As of {current} UTC for contract expiry and reading coverage. Other checks use the current files."
            );
            println!("  Skipped  {}", skipped.join(", "));
        }
        _ => output::render(
            &analytics::with_details(&report, json!({"as_of":current,"skipped":skipped}))?,
            format,
        )?,
    }
    ensure!(
        !deny_errors || report.errors == 0,
        "Resolve the consistency errors listed in the report."
    );
    Ok(())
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
