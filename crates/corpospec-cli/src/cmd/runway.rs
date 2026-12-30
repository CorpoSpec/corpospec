pub use super::analytics::CashOptions;
use super::analytics::{self, Records};
use crate::output::{self, OutputFormat};
use anyhow::Result;
use colored::Colorize;
use serde_json::json;
use std::path::Path;

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    options: CashOptions,
    format: OutputFormat,
) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let statements = records.statements(false)?;
    let people = records.list("people/team")?;
    let (context, cash) = statements.baseline(&people, options)?;
    let mut result = context.runway()?;
    result.note = Some(cash.note(&context));
    let burn = context.monthly_burn();
    if matches!(format, OutputFormat::Text) {
        println!("{}", "Runway Projection".bold());
        analytics::print_basis(&context, &cash);
        println!("  Cash                   {:.2}", context.baseline.cash);
        println!("  Monthly net burn       {:.2}", burn);
        if burn > 0. {
            println!(
                "  Runway                 {:.2} months",
                result.months_at_current_burn
            );
        } else {
            println!("  No net burn at the current rate.");
        }
        println!("  Cash in 3 months       {:.2}", result.cash_in_3_months);
        println!("  Cash in 6 months       {:.2}", result.cash_in_6_months);
        println!("  Cash in 12 months      {:.2}", result.cash_in_12_months);
        println!(
            "  Monthly operating profit    {:.2}",
            context.baseline.monthly_revenue - context.baseline.monthly_expenses
        );
        return Ok(());
    }
    let mut report =
        analytics::with_details(&result, statements.describe(&context, &people, &cash))?;
    report["runway_status"] = json!(if burn > 0. {
        "depleting"
    } else {
        "no_net_burn"
    });
    output::render(&report, format)
}
