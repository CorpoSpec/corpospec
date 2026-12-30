use std::path::Path;

use anyhow::{Context, Result, ensure};
use colored::Colorize;

use super::analytics::{self, Records};
use corpospec_ontology::{SimulationEvent, SimulationOutput};

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    events_file: Option<&Path>,
    horizon: usize,
    options: analytics::CashOptions,
    format: OutputFormat,
) -> Result<()> {
    let mut records = Records::open(root, corpospec_dir_name)?;
    let statements = records.statements(false)?;
    let people = records.list("people/team")?;
    let (context, cash) = statements.baseline(&people, options)?;
    let events: Vec<SimulationEvent> = if let Some(path) = events_file {
        let values = analytics::read(path, &mut super::yaml::Budget::default())
            .context("Check the simulation events file.")?;
        serde_json::from_value(values)
            .ok()
            .context("Check event types, required fields and amounts.")?
    } else {
        Vec::new()
    };
    let mut changes = std::collections::BTreeSet::new();
    for event in &events {
        ensure!(
            event.month() < horizon,
            "Event months start at zero and must be within the horizon."
        );
        if let SimulationEvent::RevenueStart { month, .. } = event {
            ensure!(
                changes.insert(month),
                "Only one revenue change can apply in a month."
            );
        }
    }
    let result = context.simulate(&events, horizon)?;
    let details = statements.describe(&context, &people, &cash);
    let known = details["headcount_source"] != "unavailable";
    if matches!(format, OutputFormat::Text) {
        println!("{}", "Financial Simulation".bold());
        analytics::print_basis(&context, &cash);
        print_text(&result, known);
        return Ok(());
    }
    let mut report = analytics::with_details(&result, details)?;
    if !known {
        for row in report["months"]
            .as_array_mut()
            .context("Expected monthly projections.")?
        {
            row["additional_hires"] = row["headcount"].take();
        }
    }
    output::render(&report, format)
}

fn print_text(result: &SimulationOutput, known: bool) {
    println!("  Month 0 is the first projected month.");
    println!();
    println!("  Horizon:        {} months", result.months.len());
    println!("  Total Revenue:  {:.2}", result.total_revenue);
    println!("  Total Expenses: {:.2}", result.total_expenses);

    if let Some(zero) = result.zero_cash_month {
        println!(
            "  {} A funding gap begins or cash reaches zero in month {}",
            "WARNING".yellow().bold(),
            zero
        );
    } else {
        println!("  All projected month-end cash balances are positive.");
    }

    println!();
    println!(
        "  {:>5}  {:>12}  {:>12}  {:>12}  {:>5}",
        "Month",
        "Revenue",
        "Expenses",
        "Cash",
        if known { "HC" } else { "Hires" }
    );
    println!("  {}", "-".repeat(52));
    for m in &result.months {
        println!(
            "  {:>5}  {:>12.2}  {:>12.2}  {:>12.2}  {:>5}",
            m.month, m.revenue, m.expenses, m.cash_position, m.headcount
        );
    }
}
