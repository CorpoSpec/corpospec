use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;
use serde::Serialize;

use corpospec_ontology::*;
use corpospec_report::loader;

use crate::output::{self, OutputFormat};

/// Combined divergence report across all matched periods.
#[derive(Debug, Serialize)]
struct DivergenceOutput {
    periods: Vec<PeriodDivergence>,
    total_divergences: usize,
    has_critical: bool,
}

#[derive(Debug, Serialize)]
struct PeriodDivergence {
    month: usize,
    report: DivergenceReport,
}

pub fn run(root: &Path, corpospec_dir_name: &str, format: OutputFormat) -> Result<()> {
    let corpospec_dir = root.join(corpospec_dir_name);
    let data = loader::load_company_data(&corpospec_dir).context("loading company data")?;
    let baseline = corpospec_bridge::extract_baseline(&data)?;

    // Run simulation to get projections
    let input = SimulationInput {
        current_revenue: baseline.monthly_revenue,
        current_expenses: baseline.monthly_expenses,
        cash_position: baseline.cash,
        headcount: baseline.headcount,
        revenue_growth_rate: 0.0,
        expense_growth_rate: 0.0,
        cost_per_employee: if baseline.headcount > 0 {
            baseline.monthly_expenses / baseline.headcount as f64
        } else {
            0.0
        },
        monthly_hires: 0.0,
        capital_injection: None,
    };
    let sim = SimulationEngine::simulate(&input, 24)?;

    // Find actual financial models
    let actuals: Vec<_> = data
        .financials
        .models
        .iter()
        .filter(|m| m.id.0.contains("actuals/"))
        .collect();

    let thresholds = DivergenceThresholds::default();
    let mut periods = Vec::new();
    let mut has_critical = false;

    for (month_idx, projected) in sim.months.iter().enumerate() {
        // Match actuals by index (simplified: actuals[0] = month 1, etc.)
        if let Some(actual) = actuals.get(month_idx) {
            let actual_revenue = actual
                .income_statement
                .as_ref()
                .map(|is| is.revenue)
                .unwrap_or(0.0);
            let actual_expenses = actual
                .income_statement
                .as_ref()
                .map(|is| is.operating_expenses.total() + is.cost_of_revenue)
                .unwrap_or(0.0);

            let report = DivergenceDetector::compare(
                projected,
                actual_revenue,
                actual_expenses,
                baseline.headcount,
                baseline.cash / (baseline.monthly_expenses - baseline.monthly_revenue).max(1.0),
                &thresholds,
            );

            if report.has_critical {
                has_critical = true;
            }

            periods.push(PeriodDivergence {
                month: month_idx + 1,
                report,
            });
        }
    }

    let total_divergences: usize = periods.iter().map(|p| p.report.divergences.len()).sum();

    let output_data = DivergenceOutput {
        periods,
        total_divergences,
        has_critical,
    };

    match format {
        OutputFormat::Text => print_text(&output_data),
        _ => output::render(&output_data, format)?,
    }
    Ok(())
}

fn print_text(output: &DivergenceOutput) {
    println!("{}", "Divergence Analysis".bold());
    println!();

    if output.periods.is_empty() {
        println!("  No actual data found for comparison.");
        return;
    }

    println!("  Periods analyzed: {}", output.periods.len());
    println!("  Total divergences: {}", output.total_divergences);
    println!();

    for period in &output.periods {
        if period.report.divergences.is_empty() {
            continue;
        }

        println!("  Month {}:", period.month);
        for d in &period.report.divergences {
            let severity = match d.severity {
                DivergenceSeverity::Critical => "CRITICAL".red().bold().to_string(),
                DivergenceSeverity::Important => "IMPORTANT".yellow().to_string(),
                DivergenceSeverity::Informational => "INFO".blue().to_string(),
            };
            println!(
                "    [{}] {} — projected: {:.2}, actual: {:.2} ({:+.1}%)",
                severity,
                d.metric,
                d.projected,
                d.actual,
                d.deviation_pct * 100.0
            );
        }
    }
}
