use std::fs::{File, symlink_metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_ontology::reconcile::{self, Difference, Ledger, Report, Totals};

use super::flow::{facts::Repository, load};
use crate::output::{self, OutputFormat};

#[derive(clap::Args)]
pub struct Args {
    /// Flow program (JSON). Use - to read either input from standard input
    #[arg(required_unless_present = "schema")]
    program: Option<PathBuf>,
    /// Expected and recorded transactions (JSON)
    #[arg(required_unless_present = "schema")]
    ledger: Option<PathBuf>,
    /// Company directory for the flow's local data bindings
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: PathBuf,
    /// Print the ledger schema (JSON by default)
    #[arg(long, conflicts_with_all = ["program", "ledger"])]
    schema: bool,
}

pub(super) fn read_ledger(path: &Path) -> Result<Ledger> {
    const MAX: u64 = 1024 * 1024;
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        ensure!(
            symlink_metadata(path).is_ok_and(|m| m.is_file()),
            "Supply a regular ledger file or - for stdin."
        );
        Box::new(File::open(path).context("Cannot open the ledger.")?)
    };
    let mut bytes = Vec::new();
    let size = input
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read the ledger.")?;
    ensure!(u64::try_from(size)? <= MAX, "The ledger exceeds 1 MiB.");
    let ledger = serde_json::from_slice(&bytes).map_err(|e| anyhow!(
        "Invalid ledger at line {}, column {}. Check the fields against 'corpospec reconcile --schema'.",
        e.line(), e.column()
    ))?;
    let value = serde_json::from_slice(&bytes)?;
    corpospec_validate::schemas::validate_profile::<Ledger>(&value).map_err(|msg| anyhow!(msg))?;
    Ok(ledger)
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    if args.schema {
        return output::render(
            &reconcile::schema(),
            match format {
                OutputFormat::Yaml => OutputFormat::Yaml,
                _ => OutputFormat::Json,
            },
        );
    }
    let program = args.program.context("Supply a flow program.")?;
    let ledger = args.ledger.context("Supply a ledger.")?;
    ensure!(
        program != Path::new("-") || ledger != Path::new("-"),
        "Only one input may use stdin."
    );
    let ledger = read_ledger(&ledger)?;
    let model = load(&program)?;
    let mut repository = Repository::new(&args.corpospec_dir);
    let report = ledger.reconcile_with(&model, |fact| {
        repository
            .resolve(&fact.document, &fact.pointer)
            .map_err(|e| e.to_string())
    })?;
    match format {
        OutputFormat::Text => print_text(&report),
        _ => output::render(&report, format)?,
    }
    ensure!(
        report.passed(),
        "The ledger differs from the selected run or transaction plan."
    );
    Ok(())
}

pub(super) fn print_text(report: &Report<'_>) {
    println!(
        "{} / {}  {}  {}  {} ({})",
        report.flow, report.scenario, report.entity, report.account, report.stock, report.unit
    );
    let gross = |t: &Totals| format!("+{} -{}", t.inflow, t.outflow);
    println!(
        "{:<8} {:>18} {:>18} {:>18}",
        report.period_unit, "Projected", "Expected", "Recorded"
    );
    for p in &report.periods {
        println!(
            "{:<8} {:>18} {:>18} {:>18}{}",
            p.period,
            gross(&p.projected),
            gross(&p.expected),
            gross(&p.recorded),
            if p.projected == p.expected && p.expected == p.recorded {
                ""
            } else {
                "  mismatch"
            }
        );
    }
    let mut matched = 0;
    for line in &report.lines {
        if line.differences.is_empty() {
            matched += 1;
            continue;
        }
        let issues: Vec<_> = line
            .differences
            .iter()
            .map(|d| match d {
                Difference::Missing => "no recorded payment",
                Difference::Extra => "unexpected payment",
                Difference::Timing => "wrong period",
                Difference::Direction => "wrong direction",
                Difference::Amount => "wrong amount",
            })
            .collect();
        println!("{}  {}", line.id, issues.join(", "));
        if let Some(expected) = line.expected {
            println!(
                "  Expected {:+} in period {}",
                expected.amount, expected.period
            );
        }
        for r in &line.recorded {
            println!(
                "  {}  {:+} in period {}  {}",
                r.id, r.amount, r.period, r.evidence
            );
        }
    }
    println!(
        "Matched {} of {} transaction references.",
        matched,
        report.lines.len()
    );
}
