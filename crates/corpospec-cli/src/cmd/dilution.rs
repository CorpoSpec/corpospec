use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use corpospec_ontology::{DilutionResult, RoundTerms};
use corpospec_report::loader;

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    investment: f64,
    pre_money: f64,
    option_pool: f64,
    format: OutputFormat,
) -> Result<()> {
    let corpospec_dir = root.join(corpospec_dir_name);
    let data = loader::load_company_data(&corpospec_dir).context("loading company data")?;
    let scenario = corpospec_bridge::extract_dilution_scenario(&data)?;

    let terms = RoundTerms {
        investment_amount: investment,
        pre_money_valuation: pre_money,
        new_option_pool_pct: option_pool / 100.0,
    };

    let result = scenario.calculate(&terms)?;

    match format {
        OutputFormat::Text => print_text(&result),
        _ => output::render(&result, format)?,
    }
    Ok(())
}

fn print_text(result: &DilutionResult) {
    println!("{}", "Dilution Analysis".bold());
    println!();
    println!("  Price per Share:       {:.4}", result.price_per_share);
    println!(
        "  Post-Money Valuation:  {:.2}",
        result.post_money_valuation
    );
    println!(
        "  Total Post-Round:      {} shares",
        result.total_post_round_shares
    );
    println!();
    println!("  Ownership:");
    println!("    Founders:    {:.2}%", result.founder_ownership_pct);
    println!("    Investor:    {:.2}%", result.investor_ownership_pct);
    println!("    Option Pool: {:.2}%", result.option_pool_pct);
    println!("    Other:       {:.2}%", result.other_pct);
}
