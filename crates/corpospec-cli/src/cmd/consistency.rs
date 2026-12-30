use std::path::Path;

use anyhow::Result;
use colored::Colorize;

use super::analytics::{self, Records};
use corpospec_bridge::{
    consistency::{ConsistencyInputs, ConsistencyReview},
    today,
};
use corpospec_ontology::{ConsistencyReport, ConsistencyStatus, ViolationSeverity};
use serde_json::json;

use crate::output::{self, OutputFormat};

pub fn run(root: &Path, corpospec_dir_name: &str, format: OutputFormat) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let current = today();
    let mut observations = Vec::new();
    for snapshot in records.values("metrics/snapshots")? {
        for row in corpospec_report::loader::observations(&snapshot)? {
            observations.push((row.metric, row.as_of));
        }
    }
    let ConsistencyReview { report, skipped } = ConsistencyInputs {
        contracts: &records.list("legal/contracts")?,
        metrics: &records.list("metrics/definitions")?,
        observations: &observations,
        okrs: &records.list("governance/strategy/okrs")?,
        equity: Some(&records.equity()?),
        statements: &records.statements(true)?.models,
    }
    .check(&current)?;
    match format {
        OutputFormat::Text => {
            print_text(&report);
            println!("  As of {} UTC", current);
            println!("  Skipped  {}", skipped.join(", "));
        }
        _ => output::render(
            &analytics::with_details(&report, json!({"as_of":current,"skipped":skipped}))?,
            format,
        )?,
    }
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
