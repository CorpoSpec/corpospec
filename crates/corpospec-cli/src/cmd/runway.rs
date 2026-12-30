use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use corpospec_ontology::{DataConfidence, RunwayResult};
use corpospec_report::loader;

use crate::output::{self, OutputFormat};

pub fn run(root: &Path, corpospec_dir_name: &str, format: OutputFormat) -> Result<()> {
    let corpospec_dir = root.join(corpospec_dir_name);
    let data = loader::load_company_data(&corpospec_dir).context("loading company data")?;
    let baseline = corpospec_bridge::extract_baseline(&data)?;
    let projection = corpospec_bridge::baseline_to_runway(&baseline);
    let result = projection.calculate()?;

    match format {
        OutputFormat::Text => print_text(&result, &baseline),
        _ => output::render(&result, format)?,
    }
    Ok(())
}

fn print_text(result: &RunwayResult, baseline: &corpospec_ontology::FinancialBaseline) {
    println!("{}", "Runway Projection".bold());
    println!();
    println!("  Cash:           {:.2}", baseline.cash);
    println!(
        "  Monthly Burn:   {:.2}",
        baseline.monthly_expenses - baseline.monthly_revenue
    );
    println!("  Revenue:        {:.2}", baseline.monthly_revenue);
    println!("  Headcount:      {}", baseline.headcount);
    println!();
    println!(
        "  Runway (current burn): {:.1} months",
        result.months_at_current_burn
    );
    println!(
        "  Runway (with trends):  {:.1} months",
        result.months_with_trends
    );
    println!();
    println!("  Cash in 3 months:  {:.2}", result.cash_in_3_months);
    println!("  Cash in 6 months:  {:.2}", result.cash_in_6_months);
    println!("  Cash in 12 months: {:.2}", result.cash_in_12_months);
    println!();

    if result.reaches_profitability {
        if let Some(month) = result.profitability_month {
            println!(
                "  {} Reaches profitability in month {}",
                "ok".green().bold(),
                month
            );
        }
    } else {
        println!("  Does not reach profitability within projection.");
    }

    let confidence_str = match result.confidence {
        DataConfidence::High => "High".green(),
        DataConfidence::Medium => "Medium".yellow(),
        DataConfidence::Low => "Low".red(),
    };
    println!("  Confidence: {}", confidence_str);

    if let Some(ref note) = result.note {
        println!("  Note: {}", note);
    }
}
