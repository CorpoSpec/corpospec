use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use corpospec_ontology::{
    ConsistencyCheck, ConsistencyReport, ConsistencyStatus, ViolationSeverity,
};
use corpospec_report::loader;

use crate::output::{self, OutputFormat};

pub fn run(root: &Path, corpospec_dir_name: &str, format: OutputFormat) -> Result<()> {
    let corpospec_dir = root.join(corpospec_dir_name);
    let data = loader::load_company_data(&corpospec_dir).context("loading company data")?;
    let consistency_data = corpospec_bridge::aggregate_consistency(&data);
    let report = ConsistencyCheck::check(&consistency_data);

    match format {
        OutputFormat::Text => print_text(&report),
        _ => output::render(&report, format)?,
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

    if report.violations.is_empty() {
        println!("  No violations found.");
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
