use crate::output::{self, OutputFormat};
use anyhow::{Context, Result, ensure};
use corpospec_ontology::{close, consolidation, evidence, expansion, financing};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct Program {
    /// Versioned JSON program. Text amounts are in the named currency's minor units
    #[arg(required_unless_present = "schema")]
    program: Option<PathBuf>,
    /// Print the program's JSON Schema
    #[arg(long, conflicts_with = "program")]
    schema: bool,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum Input {
    Expected,
    Policy,
    Statement,
    Evidence,
}

#[derive(clap::Args)]
pub struct Verify {
    /// JSON inventory of expected events
    #[arg(required_unless_present = "schema")]
    expected: Option<PathBuf>,
    /// Independently provisioned trust policy
    #[arg(long, required_unless_present = "schema")]
    policy: Option<PathBuf>,
    /// JSON bundle of signed observations
    #[arg(long, required_unless_present = "schema")]
    evidence: Option<PathBuf>,
    /// Verifier's reference date (YYYY-MM-DD)
    #[arg(long, required_unless_present = "schema")]
    as_of: Option<String>,
    /// Print one of the verification input schemas
    #[arg(long, conflicts_with_all = ["expected", "policy", "evidence", "as_of"])]
    schema: Option<Input>,
}

#[derive(clap::Args)]
pub struct Close {
    /// Parent financing program
    #[arg(long)]
    financing: PathBuf,
    /// Local operations and transfer scenarios
    #[arg(long)]
    expansion: PathBuf,
    /// Group book with dated native-currency journals
    #[arg(long)]
    consolidation: PathBuf,
    /// Independently provisioned trust policy
    #[arg(long)]
    policy: PathBuf,
    /// JSON bundle of signed observations
    #[arg(long)]
    evidence: PathBuf,
    /// Verifier's reference date (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Create a new offline close report, including on a failed reconciliation
    #[arg(long)]
    html: Option<PathBuf>,
}

pub(super) fn exclusive(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

pub(super) fn read<T: DeserializeOwned + JsonSchema>(path: &Path) -> Result<T> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Use a regular JSON input file."
    );
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= LIMIT,
        "Limit each JSON input file to 16 MiB."
    );
    // Parse the original bytes directly so duplicate fields cannot disappear
    // through an intermediate Value. Don't echo signed or private input.
    let parsed = serde_json::from_slice(&bytes).map_err(|e|anyhow::anyhow!(
        "Invalid {} JSON at line {}, column {}. Check the version, fields and types against --schema.",
        std::any::type_name::<T>().rsplit("::").next().unwrap_or("input"),e.line(),e.column()))?;
    corpospec_validate::schemas::validate_profile::<T>(&serde_json::from_slice(&bytes)?)
        .map_err(anyhow::Error::msg)?;
    Ok(parsed)
}

pub(super) fn schema<T: JsonSchema>(format: OutputFormat) -> Result<()> {
    output::render(
        &schemars::schema_for!(T),
        match format {
            OutputFormat::Text => OutputFormat::Json,
            other => other,
        },
    )
}

pub(super) fn status(passed: bool) -> &'static str {
    if passed { "PASS" } else { "HOLD" }
}

pub(super) fn report<T: Serialize>(
    value: &T,
    passed: bool,
    format: OutputFormat,
    summary: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> Result<()> {
    match format {
        OutputFormat::Text => output::text(summary)?,
        other => output::render(value, other)?,
    }
    ensure!(
        passed,
        "Review the failed checks in the report before proceeding."
    );
    Ok(())
}

pub fn finance(args: Program, format: OutputFormat) -> Result<()> {
    if args.schema {
        return schema::<financing::Financing>(format);
    }
    let r = read::<financing::Financing>(&args.program.context("Supply a financing program.")?)?
        .run()?;
    report(&r, r.passed, format, |out| {
        writeln!(
            out,
            "{}  {} / {}   {} minor units",
            status(r.passed),
            r.entity,
            r.account,
            r.currency
        )?;
        writeln!(
            out,
            "Cash {} → {}    Principal {}    Shares {} → {}",
            r.opening_cash, r.closing_cash, r.principal, r.opening_shares, r.closing_shares
        )?;
        for m in &r.months {
            writeln!(
                out,
                "{}  {}   cash {}   principal {}   interest arrears {}   principal arrears {}   runway {} months",
                status(m.passed),
                m.date,
                m.closing_cash,
                m.principal,
                m.interest_arrears,
                m.principal_arrears,
                m.runway_months
            )?;
        }
        Ok(())
    })
}

pub fn expand(args: Program, format: OutputFormat) -> Result<()> {
    if args.schema {
        return schema::<expansion::Expansion>(format);
    }
    let r = read::<expansion::Expansion>(&args.program.context("Supply an expansion program.")?)?
        .run()?;
    report(&r, r.passed, format, |out| {
        writeln!(
            out,
            "{}  {} → {}    Selected {}    Minor units",
            status(r.passed),
            r.local.entity,
            r.parent.entity,
            r.selected
        )?;
        for s in &r.scenarios {
            writeln!(
                out,
                "{}  {}    contribution {} {}    closing {} {}    receipts {} {}",
                status(s.passed),
                s.id,
                s.contribution,
                r.local.currency,
                s.closing_cash,
                r.local.currency,
                s.receipts,
                r.parent.currency
            )?;
            for reason in &s.holds {
                writeln!(out, "      {reason}")?;
            }
        }
        Ok(())
    })
}

pub(super) fn statement(out: &mut dyn Write, r: &consolidation::Report) -> io::Result<()> {
    let s = &r.statements;
    writeln!(
        out,
        "{}  {}   {} to {}   {} minor units",
        status(r.passed),
        r.id,
        r.start,
        r.end,
        r.reporting_currency
    )?;
    writeln!(
        out,
        "Assets {}   Cash {}   Liabilities {}   Equity {}",
        s.assets, s.cash, s.liabilities, s.equity
    )?;
    writeln!(
        out,
        "Revenue {}   Expenses {}   Net income {}   Translation {}   Rounding {}",
        s.revenue, s.expenses, s.net_income, s.translation_reserve, s.rounding_reserve
    )?;
    writeln!(
        out,
        "{} entities   {} eliminations   {} cash movements",
        r.entities.len(),
        r.eliminations.len(),
        r.postings.len()
    )?;
    for difference in &r.differences {
        writeln!(out, "  {difference}")?;
    }
    Ok(())
}

pub fn consolidate(args: Program, format: OutputFormat) -> Result<()> {
    if args.schema {
        return schema::<consolidation::Consolidation>(format);
    }
    let r = read::<consolidation::Consolidation>(
        &args.program.context("Supply a consolidation program.")?,
    )?
    .run()?;
    report(&r, r.passed, format, |out| statement(out, &r))
}

pub(super) fn confirmations(out: &mut dyn Write, r: &evidence::Report) -> io::Result<()> {
    writeln!(
        out,
        "{}  {} of {} events confirmed as of {}   {} independent sources required",
        status(r.passed),
        r.checks.iter().filter(|c| c.passed).count(),
        r.checks.len(),
        r.as_of,
        r.quorum
    )?;
    for c in r.checks.iter().filter(|c| !c.passed) {
        writeln!(
            out,
            "  {}   confirmed [{}]   disputed [{}]",
            c.id,
            c.confirmed_by.join(", "),
            c.contradicted_by.join(", ")
        )?;
    }
    for id in &r.unexpected {
        writeln!(out, "  Unexpected event {id}")?;
    }
    Ok(())
}

pub fn verify(args: Verify, format: OutputFormat) -> Result<()> {
    if let Some(kind) = args.schema {
        return match kind {
            Input::Expected => schema::<evidence::Expected>(format),
            Input::Policy => schema::<evidence::Policy>(format),
            Input::Statement => schema::<evidence::Statement>(format),
            Input::Evidence => schema::<evidence::Bundle>(format),
        };
    }
    let r = read::<evidence::Policy>(&args.policy.context("Supply the trust policy.")?)?.verify(
        &read(&args.expected.context("Supply the expected events.")?)?,
        &read(&args.evidence.context("Supply signed observations.")?)?,
        &args.as_of.context("Supply the verification date.")?,
    )?;
    report(&r, r.passed, format, |out| confirmations(out, &r))
}

pub fn run(args: Close, format: OutputFormat) -> Result<()> {
    let r = close::evaluate(
        &read(&args.financing)?,
        &read(&args.expansion)?,
        &read(&args.consolidation)?,
        &read(&args.policy)?,
        &read(&args.evidence)?,
        &args.as_of,
    )?;
    if let Some(path) = args.html {
        let html = corpospec_report::close::html(&r);
        let mut file = exclusive(&path).context("Choose a new file for the close report.")?;
        file.write_all(html.as_bytes())?;
    }
    report(&r, r.passed, format, |out| {
        writeln!(
            out,
            "{}  Group close   Financing {}   Expansion {}",
            status(r.passed),
            status(r.financing.passed),
            status(r.expansion.passed)
        )?;
        statement(out, &r.consolidation)?;
        confirmations(out, &r.evidence)?;
        for d in &r.differences {
            writeln!(out, "  {d}")?;
        }
        Ok(())
    })
}
