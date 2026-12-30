pub(super) mod facts;

use std::collections::BTreeMap;
use std::fs::{File, symlink_metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_ontology::flow::{self, Flow, Run};
use serde::Serialize;

use crate::output::{self, OutputFormat};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Run all scenarios and fail on unmet checks
    Run(Input),
    /// Compare closing balances against the first scenario
    Compare(Input),
    /// Print the executable input schema (JSON by default)
    Schema,
}

#[derive(clap::Args)]
pub struct Input {
    /// Flow program (JSON). Use - to read from standard input
    program: PathBuf,
    /// Company directory for local data bindings
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: PathBuf,
}

#[derive(Serialize)]
struct Observation {
    document: String,
    pointer: String,
    value: u64,
}

#[derive(Serialize)]
struct Delta<'a> {
    scenario: &'a str,
    delta: BTreeMap<&'a str, i64>,
}

#[derive(Serialize)]
struct Report<'a> {
    version: flow::Version,
    id: &'a str,
    period_unit: &'a str,
    units: BTreeMap<&'a str, &'a str>,
    facts: Vec<Observation>,
    runs: &'a [Run],
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    alternatives: Vec<Delta<'a>>,
}

pub(super) fn load(path: &Path) -> Result<Flow> {
    const MAX: u64 = 1024 * 1024;
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        ensure!(
            symlink_metadata(path).is_ok_and(|m| m.is_file()),
            "Supply a regular program file or - for stdin."
        );
        Box::new(File::open(path).context("Cannot open the flow program.")?)
    };
    let mut bytes = Vec::new();
    let size = input
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read the flow program.")?;
    ensure!(u64::try_from(size)? <= MAX, "The program exceeds 1 MiB.");
    // Parse the bytes directly to reject duplicate keys before shape validation.
    let model = serde_json::from_slice(&bytes).map_err(|e| {
        anyhow!(
            "Invalid flow at line {}, column {}. Check fields and version with 'corpospec flow schema'.",
            e.line(),
            e.column()
        )
    })?;
    let value = serde_json::from_slice(&bytes)?;
    corpospec_validate::schemas::validate_profile::<Flow>(&value).map_err(|msg| anyhow!(msg))?;
    Ok(model)
}

pub fn run(command: Command, format: OutputFormat) -> Result<()> {
    let compare = matches!(command, Command::Compare(_));
    let input = match command {
        Command::Run(input) | Command::Compare(input) => input,
        Command::Schema => {
            return output::render(
                &flow::schema(),
                match format {
                    OutputFormat::Yaml => OutputFormat::Yaml,
                    _ => OutputFormat::Json,
                },
            );
        }
    };
    let model = load(&input.program)?;
    if compare {
        ensure!(
            model.scenarios.len() >= 2
                && model
                    .scenarios
                    .windows(2)
                    .all(|s| s[0].periods == s[1].periods),
            "Compare at least two scenarios with equal horizons."
        );
    }
    let mut repo = facts::Repository::new(&input.corpospec_dir);
    let mut facts = Vec::new();
    let runs = model.run_with(|fact| {
        let value = repo
            .resolve(&fact.document, &fact.pointer)
            .map_err(|e| e.to_string())?;
        facts.push(Observation {
            document: fact.document.clone(),
            pointer: fact.pointer.clone(),
            value,
        });
        Ok(value)
    })?;
    let mut report = Report {
        version: model.version,
        id: &model.id,
        period_unit: &model.period_unit,
        units: model
            .stocks
            .iter()
            .map(|s| (s.id.as_str(), s.unit.as_str()))
            .collect(),
        facts,
        runs: &runs,
        baseline: None,
        alternatives: Vec::new(),
    };
    if compare {
        let baseline = &runs[0];
        let base = baseline
            .periods
            .last()
            .context("Missing baseline period.")?;
        report.baseline = Some(&baseline.scenario);
        for run in &runs[1..] {
            let last = run.periods.last().context("Missing comparison period.")?;
            let mut delta = BTreeMap::new();
            for (id, value) in &last.balances {
                delta.insert(
                    id.as_str(),
                    i64::try_from(*value)? - i64::try_from(base.balances[id])?,
                );
            }
            report.alternatives.push(Delta {
                scenario: &run.scenario,
                delta,
            });
        }
    }
    match format {
        OutputFormat::Text => print_text(&report),
        _ => output::render(&report, format)?,
    }
    ensure!(
        runs.iter().all(Run::passed),
        "One or more flow checks failed. Review the closing balances."
    );
    Ok(())
}

fn print_text(report: &Report<'_>) {
    println!("{}  /  {}", report.id, report.period_unit);
    for run in report.runs {
        println!("\n{}", run.scenario);
        for period in &run.periods {
            let values = period
                .balances
                .iter()
                .map(|(id, n)| format!("{id} {n} {}", report.units[id.as_str()]))
                .collect::<Vec<_>>();
            println!("  {}  {}", period.period, values.join("  ·  "));
            for step in &period.steps {
                if !step.unmet.is_empty() {
                    println!("     {} held by {}", step.rule, step.unmet.join(", "));
                } else if !step.shortages.is_empty() {
                    println!(
                        "     {} ran {} batches, limited by {}",
                        step.rule,
                        step.batches,
                        step.shortages.join(", ")
                    );
                }
            }
        }
        for item in &run.pending {
            println!(
                "  Due in period {}  {} {} from {}",
                item.period, item.amount, item.stock, item.rule
            );
        }
        let failed = run.checks.iter().filter(|c| !c.passed).count();
        println!(
            "  Checks passed  {} of {}",
            run.checks.len() - failed,
            run.checks.len()
        );
        for check in run.checks.iter().filter(|c| !c.passed) {
            println!(
                "  Failed period {}  {} = {}, expected {}..={}",
                check.period,
                check.stock,
                check.actual,
                check.min.unwrap_or(0),
                check.max.unwrap_or(flow::MAX_AMOUNT)
            );
        }
    }
    if let Some(base) = report.baseline {
        for alt in &report.alternatives {
            println!("\n{} minus {base}", alt.scenario);
            for (stock, n) in &alt.delta {
                println!("  {stock}  {n:+} {}", report.units[stock]);
            }
        }
    }
}
