use std::path::Path;

use anyhow::{Result, ensure};
use colored::Colorize;

use super::analytics::{self, Records};
use corpospec_ontology::{DilutionResult, RoundTerms};
use serde_json::json;

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    investment: f64,
    pre_money: f64,
    option_pool: f64,
    format: OutputFormat,
) -> Result<()> {
    let equity = Records::open(root, corpospec_dir_name)?.equity()?;
    let table = corpospec_bridge::cap_table(&equity)?;
    let scenario = table.scenario;
    ensure!(
        scenario.total_outstanding > 0,
        "Provide issued shares in stakeholder holdings and their active stock classes."
    );
    ensure!(
        (0.0..100.0).contains(&option_pool),
        "Provide an option pool percentage from 0 up to, but excluding, 100."
    );
    let terms = RoundTerms {
        investment_amount: investment,
        pre_money_valuation: pre_money,
        new_option_pool_pct: option_pool / 100.0,
    };

    let result = scenario.calculate(&terms)?;

    let gap = result
        .total_post_round_shares
        .saturating_sub(scenario.total_authorized);
    let overissued = table
        .classes
        .iter()
        .filter_map(|(id, c)| (c.issued > c.authorized).then_some(*id))
        .collect::<Vec<_>>();
    let basis = "Issued shares only. Excludes existing options, convertibles and unissued reserves. New pool sized after investment.";
    match format {
        OutputFormat::Text => {
            print_text(&result);
            println!(
                "  Currency assumption    {}",
                table
                    .currency
                    .unwrap_or("amounts in one unspecified currency")
            );
            println!("  {basis}");
            println!("  Additional authorization needed across all classes    {gap}");
            for id in overissued {
                println!("  WARNING  {id} already exceeds its authorized shares.");
            }
        }
        _ => output::render(
            &analytics::with_details(
                &result,
                json!({
                    "currency":table.currency,"currency_basis":"class_par_value_if_available","basis":basis,
                    "issued_shares":scenario.total_outstanding,"authorized_shares":scenario.total_authorized,
                    "additional_authorization_needed":gap,"overissued_classes":overissued
                }),
            )?,
            format,
        )?,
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
