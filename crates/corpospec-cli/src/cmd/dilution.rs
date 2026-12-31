use std::path::Path;

use anyhow::{Context, Result, ensure};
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
    entity: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let equity = records.equity()?;
    let mut entity = entity.map(str::to_owned);
    if let Some(id) = &mut entity {
        records.resolve_equity(id)?;
    }
    let table = corpospec_bridge::cap_table_for(&equity, entity.as_deref())?;
    let scenario = &table.scenario;
    ensure!(
        scenario.total_outstanding > 0,
        "Provide outstanding shares in an active class. Issuer-held treasury shares are excluded."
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

    let existing = table.authorization_deficit();
    let gap = existing
        .checked_add(result.new_investor_shares)
        .and_then(|n| n.checked_add(result.new_option_pool_shares))
        .context("The combined authorization requirement exceeds the supported total.")?;
    let treasury = table
        .classes
        .iter()
        .filter_map(|(id, c)| (c.treasury > 0).then_some((*id, c.treasury)))
        .collect::<std::collections::BTreeMap<_, _>>();
    let overissued = table
        .classes
        .iter()
        .filter_map(|(id, c)| (c.issued > c.authorized).then_some(*id))
        .collect::<Vec<_>>();
    let basis = "Outstanding shares only. Excludes treasury shares, existing options, convertibles and unissued reserves. New investor shares and any additional pool require separate class authorizations. New pool sized after investment.";
    match format {
        OutputFormat::Text => {
            print_text(&result);
            if let Some(issuer) = table.entity {
                println!("  Issuing entity    {issuer}");
            }
            if let Some(date) = table.register_as_of {
                let role = if table.register_only {
                    "issued share basis"
                } else {
                    "historical evidence"
                };
                println!("  Register    {date} ({role})");
            }
            println!(
                "  Currency assumption    {}",
                table
                    .currency
                    .unwrap_or("amounts in one unspecified currency")
            );
            println!("  {basis}");
            println!(
                "  Issued    {}    Treasury    {}    Outstanding    {}",
                table.issued_shares, table.treasury_shares, scenario.total_outstanding
            );
            for (id, units) in &treasury {
                println!("    {id}    {units} held in treasury");
            }
            println!("  Reserved and unissued    {}", table.reserved_shares);
            println!("  Existing authorization deficit    {existing}");
            println!("  Additional authorization needed    {gap}");
            for (id, class) in table.classes {
                if class.shortfall() > 0 {
                    println!(
                        "  WARNING  {id} lacks authorization for {} issued or reserved shares.",
                        class.shortfall()
                    );
                }
            }
        }
        _ => output::render(
            &analytics::with_details(
                &result,
                json!({
                    "currency":table.currency,"currency_basis":"class_par_value_if_available","basis":basis,
                    "entity":table.entity,"register_as_of":table.register_as_of,"register_only":table.register_only,
                    "reserved_shares":table.reserved_shares,"existing_authorization_deficit":existing,
                    "issued_shares":table.issued_shares,"authorized_shares":scenario.total_authorized,
                    "outstanding_shares":scenario.total_outstanding,"treasury_shares":table.treasury_shares,"treasury_by_class":treasury,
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
