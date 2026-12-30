use std::fs::{File, symlink_metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_ontology::portfolio::{self, Portfolio};
use corpospec_ontology::reconcile::{self, Difference, Ledger, Line, Period, Report, Totals};

use super::flow::{facts::Repository, load};
use crate::output::{self, OutputFormat};

#[derive(clap::Args)]
pub struct Args {
    /// Flow program (JSON). Use - to read either input from standard input
    #[arg(required_unless_present_any = ["schema", "portfolio_schema"])]
    program: Option<PathBuf>,
    /// Single ledger or multi-account portfolio (JSON)
    #[arg(required_unless_present_any = ["schema", "portfolio_schema"])]
    ledger: Option<PathBuf>,
    /// Company directory for the flow's local data bindings
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: PathBuf,
    /// Print the ledger schema (JSON by default)
    #[arg(long, conflicts_with_all = ["program", "ledger"])]
    schema: bool,
    /// Print the multi-account and currency portfolio schema
    #[arg(long, conflicts_with_all = ["program", "ledger", "schema"])]
    portfolio_schema: bool,
}

pub(super) enum Statement {
    Single(Ledger),
    Portfolio(Portfolio),
}

pub(super) fn read_ledger(path: &Path) -> Result<Statement> {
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
    let invalid = |e: serde_json::Error| {
        anyhow!(
            "Invalid ledger at line {}, column {}. Check 'corpospec reconcile --schema' or '--portfolio-schema'.",
            e.line(),
            e.column()
        )
    };
    // Select the contract before decoding the original bytes. Decoding the
    // Value alone would discard duplicated fields, including the version.
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(invalid)?;
    use corpospec_validate::schemas::validate_profile;
    if value["version"] == "corpospec.portfolio/v1" {
        let portfolio = serde_json::from_slice(&bytes).map_err(invalid)?;
        validate_profile::<Portfolio>(&value).map_err(|msg| anyhow!(msg))?;
        Ok(Statement::Portfolio(portfolio))
    } else {
        let ledger = serde_json::from_slice(&bytes).map_err(invalid)?;
        validate_profile::<Ledger>(&value).map_err(|msg| anyhow!(msg))?;
        Ok(Statement::Single(ledger))
    }
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    let machine = match format {
        OutputFormat::Yaml => OutputFormat::Yaml,
        _ => OutputFormat::Json,
    };
    if args.portfolio_schema {
        return output::render(&portfolio::schema(), machine);
    }
    if args.schema {
        return output::render(&reconcile::schema(), machine);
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
    let resolve = |fact: &corpospec_ontology::flow::Fact| {
        repository
            .resolve(&fact.document, &fact.pointer)
            .map_err(|e| e.to_string())
    };
    match ledger {
        Statement::Single(l) => render(&l.reconcile_with(&model, resolve)?, format),
        Statement::Portfolio(p) => render_portfolio(&p.reconcile_with(&model, resolve)?, format),
    }
}

pub(super) fn render(report: &Report<'_>, format: OutputFormat) -> Result<()> {
    if matches!(format, OutputFormat::Text) {
        println!(
            "{} / {}  {}  {}  {} ({})",
            report.flow, report.scenario, report.entity, report.account, report.stock, report.unit
        );
        print_periods(&report.period_unit, &report.periods);
        print_lines(&report.lines);
    } else {
        output::render(report, format)?;
    }
    ensure!(
        report.passed(),
        "The ledger differs from the selected run or transaction plan."
    );
    Ok(())
}

pub(super) fn render_portfolio(report: &portfolio::Report<'_>, format: OutputFormat) -> Result<()> {
    if matches!(format, OutputFormat::Text) {
        println!(
            "{} / {}  {}  {} ({})",
            report.flow, report.scenario, report.entity, report.stock, report.unit
        );
        print_periods(&report.period_unit, &report.periods);
        for account in &report.accounts {
            println!(
                "{} ({})  {}",
                account.account,
                account.unit,
                if account.passed() {
                    "matched"
                } else {
                    "mismatch"
                }
            );
            for period in &account.periods {
                if !period.rounding.is_empty() {
                    println!(
                        "  Period {} has rounded conversions. Inspect the JSON report.",
                        period.period
                    );
                }
            }
            print_lines(&account.lines);
        }
    } else {
        output::render(report, format)?;
    }
    ensure!(
        report.passed(),
        "Check native postings, conversion and projected movements."
    );
    Ok(())
}

fn print_periods(unit: &str, periods: &[Period]) {
    let gross = |t: &Totals| format!("+{} -{}", t.inflow, t.outflow);
    println!(
        "{:<8} {:>18} {:>18} {:>18}",
        unit, "Projected", "Expected", "Recorded"
    );
    for p in periods {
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
}

fn print_lines(lines: &[Line<'_>]) {
    let mut matched = 0;
    for line in lines {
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
        lines.len()
    );
}
