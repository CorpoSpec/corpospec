use std::path::Path;

use anyhow::{Context, Result};
use colored::Colorize;

use corpospec_ontology::{SimulationEngine, SimulationEvent, SimulationInput, SimulationOutput};
use corpospec_report::loader;

use crate::output::{self, OutputFormat};

pub fn run(
    root: &Path,
    corpospec_dir_name: &str,
    events_file: Option<&Path>,
    horizon: usize,
    format: OutputFormat,
) -> Result<()> {
    let corpospec_dir = root.join(corpospec_dir_name);
    let data = loader::load_company_data(&corpospec_dir).context("loading company data")?;
    let baseline = corpospec_bridge::extract_baseline(&data)?;

    let result = if let Some(events_path) = events_file {
        let contents = std::fs::read_to_string(events_path).context("reading events file")?;
        let events: Vec<SimulationEvent> =
            serde_yaml::from_str(&contents).context("parsing events file")?;
        let (cash, rev, exp, hc) = corpospec_bridge::baseline_to_simulation_params(&baseline);
        SimulationEngine::simulate_with_events(cash, rev, exp, hc, &events, horizon)?
    } else {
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
        SimulationEngine::simulate(&input, horizon)?
    };

    match format {
        OutputFormat::Text => print_text(&result),
        _ => output::render(&result, format)?,
    }
    Ok(())
}

fn print_text(result: &SimulationOutput) {
    println!("{}", "Financial Simulation".bold());
    println!();
    println!("  Horizon:        {} months", result.months.len());
    println!("  Total Revenue:  {:.2}", result.total_revenue);
    println!("  Total Expenses: {:.2}", result.total_expenses);

    if let Some(zero) = result.zero_cash_month {
        println!(
            "  {} Cash reaches zero in month {}",
            "WARNING".yellow().bold(),
            zero
        );
    } else {
        println!("  Cash remains positive throughout horizon.");
    }

    println!();
    println!(
        "  {:>5}  {:>12}  {:>12}  {:>12}  {:>5}",
        "Month", "Revenue", "Expenses", "Cash", "HC"
    );
    println!("  {}", "-".repeat(52));
    for m in &result.months {
        println!(
            "  {:>5}  {:>12.2}  {:>12.2}  {:>12.2}  {:>5}",
            m.month, m.revenue, m.expenses, m.cash_position, m.headcount
        );
    }
}
