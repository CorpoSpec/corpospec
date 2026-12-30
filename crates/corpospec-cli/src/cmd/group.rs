use std::fs::{File, symlink_metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::reconcile;
use crate::output::{self, OutputFormat};
use anyhow::{Context, Result, anyhow, ensure};
use corpospec_ontology::group::{self, Group};

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Settle intercompany transfers and report balances by owner and unit
    Run {
        /// Group program (JSON). Use - to read from standard input
        program: PathBuf,
    },
    /// Match a single owner's gross receipts and payments to a ledger
    Reconcile {
        /// Group program (JSON). Use - to read either input from standard input
        program: PathBuf,
        /// Expected and recorded transactions for one qualified stock (JSON)
        ledger: PathBuf,
    },
    /// Emit the equivalent joint value flow as JSON
    Compile {
        /// Group program (JSON). Use - to read from standard input
        program: PathBuf,
    },
    /// Print the group program schema
    Schema,
}

pub(super) fn load(path: &Path) -> Result<Group> {
    const MAX: u64 = 1_048_576;
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        ensure!(
            symlink_metadata(path).is_ok_and(|m| m.is_file()),
            "Supply a regular group program file or - for stdin."
        );
        Box::new(File::open(path).context("Cannot open the group program.")?)
    };
    let mut bytes = Vec::new();
    let size = input
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read the group program.")?;
    ensure!(u64::try_from(size)? <= MAX, "The program exceeds 1 MiB.");
    let model = serde_json::from_slice(&bytes).map_err(|error| {
        anyhow!(
            "Invalid group at line {}, column {}. Check 'corpospec group schema'.",
            error.line(),
            error.column()
        )
    })?;
    // Check keyed objects after direct parsing so duplicate fields remain detectable.
    let value = serde_json::from_slice(&bytes)?;
    corpospec_validate::schemas::validate_profile::<Group>(&value).map_err(|msg| anyhow!(msg))?;
    Ok(model)
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    let machine = match format {
        OutputFormat::Yaml => OutputFormat::Yaml,
        _ => OutputFormat::Json,
    };
    let report = match args.command {
        Command::Schema => return output::render(&group::schema(), machine),
        Command::Reconcile { program, ledger } => {
            ensure!(
                program != Path::new("-") || ledger != Path::new("-"),
                "Only one input may use stdin."
            );
            let model = load(&program)?;
            let ledger = reconcile::read_ledger(&ledger)?;
            let report = model.reconcile(&ledger)?;
            match format {
                OutputFormat::Text => reconcile::print_text(&report),
                _ => output::render(&report, format)?,
            }
            ensure!(
                report.passed(),
                "The ledger differs from this owner's movements or transaction plan."
            );
            return Ok(());
        }
        Command::Compile { program } => {
            let flow = load(&program)?.compile()?;
            // Ensure the executable has no unresolved references or invalid arithmetic.
            flow.run()?;
            return output::render(&flow, machine);
        }
        Command::Run { program } => load(&program)?.run()?,
    };
    if matches!(format, OutputFormat::Text) {
        println!("{}  ({})", report.id, report.period_unit);
        for run in &report.runs {
            println!("\n{}", run.scenario);
            for day in &run.periods {
                println!("  Period {}", day.period);
                for tx in &day.transfers {
                    println!(
                        "    {}  {} -> {}  {} of {} batches",
                        tx.id, tx.from, tx.to, tx.batches, tx.limit
                    );
                }
                for (id, value) in &day.balances {
                    println!("    {id}  {value} {}", report.units[id]);
                }
                for (stock, totals) in &day.consolidated {
                    for (unit, value) in totals {
                        println!("    Group {stock}  {value} {unit}");
                    }
                }
            }
            for d in &run.pending {
                println!(
                    "  Due in period {}  {} {} from {}",
                    d.period, d.amount, d.stock, d.rule
                );
            }
            for c in run.checks.iter().filter(|c| !c.passed) {
                println!("  Failed period {}  {} = {}", c.period, c.stock, c.actual);
            }
        }
    } else {
        output::render(&report, format)?;
    }
    ensure!(
        report.passed(),
        "One or more group checks failed. Review owner balances."
    );
    Ok(())
}
