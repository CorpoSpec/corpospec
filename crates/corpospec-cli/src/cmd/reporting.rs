use super::close::exclusive;
use super::close::{read, report, schema, statement, status};
use crate::output::OutputFormat;
use anyhow::{Context, Result, ensure};
use corpospec_ontology::{
    adjustments::Adjustments,
    close::Posting,
    evidence::{Event, EventVersion, Expected},
    ownership::Ownership,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub struct Group {
    /// Versioned JSON program
    #[arg(required_unless_present = "schema")]
    program: Option<PathBuf>,
    /// On a pass, create an expected cash inventory for monitor or verify-events
    #[arg(long, requires = "program")]
    events: Option<PathBuf>,
    /// Create a new offline review, including on a hold
    #[arg(long, requires = "program")]
    html: Option<PathBuf>,
    /// Print the program's JSON Schema
    #[arg(long, conflicts_with_all = ["program","events","html"])]
    schema: bool,
}

fn export(path: &Path, book: &str, start: &str, end: &str, postings: &[Posting]) -> Result<()> {
    ensure!(
        (1..=10_000).contains(&postings.len()),
        "An event inventory requires 1 to 10,000 cash movements."
    );
    let expected = Expected {
        version: EventVersion::V1,
        book: book.to_owned(),
        start: start.to_owned(),
        end: end.to_owned(),
        events: postings
            .iter()
            .cloned()
            .map(|posting| Event::Cash { posting })
            .collect(),
    };
    let bytes = serde_json::to_vec_pretty(&expected)?;
    let mut out = exclusive(path).context("Choose a new path for expected events.")?;
    out.write_all(&bytes)?;
    out.write_all(b"\n")?;
    Ok(())
}

fn html(path: &Path, content: String) -> Result<()> {
    exclusive(path)
        .context("Choose a new path for the report.")?
        .write_all(content.as_bytes())?;
    Ok(())
}

pub fn ownership(args: Group, format: OutputFormat) -> Result<()> {
    if args.schema {
        return schema::<Ownership>(format);
    }
    let r = read::<Ownership>(&args.program.context("Supply an ownership program.")?)?.run()?;
    if let Some(path) = args.html {
        html(&path, corpospec_report::close::group::ownership(&r))?;
    }
    if let Some(path) = args.events.filter(|_| r.passed) {
        export(&path, &r.id, &r.start, &r.end, &r.postings)?;
    }
    report(&r, r.passed, format, |out| {
        let s = &r.statements;
        writeln!(
            out,
            "{}  {}   {} to {}   {} minor units",
            status(r.passed),
            r.id,
            r.start,
            r.end,
            r.currency
        )?;
        writeln!(
            out,
            "Assets {}   Cash {}   Liabilities {}   Equity {}   Goodwill {}",
            s.assets, s.cash, s.liabilities, s.equity, s.goodwill
        )?;
        writeln!(
            out,
            "Income {}   Parent {}   Non-controlling {}   Equity method {}",
            s.net_income, s.parent_income, s.nci_income, s.equity_method_income
        )?;
        writeln!(
            out,
            "Equity attributable to parent {}   Non-controlling {}",
            s.parent_equity, s.nci_equity
        )?;
        for e in &r.entities {
            writeln!(
                out,
                "  {}   {:?}   votes {} bps   parent share {}   income to parent {}   to non-controlling interests {}",
                e.entity,
                e.method,
                e.voting_bps,
                e.parent_economic_fraction,
                e.parent_income,
                e.nci_income
            )?;
        }
        for d in &r.differences {
            writeln!(out, "  {d}")?;
        }
        Ok(())
    })
}

pub fn adjust(args: Group, format: OutputFormat) -> Result<()> {
    if args.schema {
        return schema::<Adjustments>(format);
    }
    let r = read::<Adjustments>(&args.program.context("Supply an adjustments program.")?)?.run()?;
    let a = &r.after;
    if let Some(path) = args.html {
        html(&path, corpospec_report::close::group::adjustments(&r))?;
    }
    if let Some(path) = args.events.filter(|_| r.passed) {
        export(&path, &a.id, &a.start, &a.end, &a.postings)?;
    }
    report(&r, r.passed, format, |out| {
        writeln!(
            out,
            "{}  {} schedules   Income {} → {}   Cash {} → {}",
            status(r.passed),
            r.schedules.len(),
            r.before.statements.net_income,
            a.statements.net_income,
            r.before.statements.cash,
            a.statements.cash
        )?;
        for s in &r.schedules {
            writeln!(
                out,
                "  {}   {} / {}   {} {} → {}{}",
                s.rule.id,
                s.rule.entity,
                s.rule.balance,
                s.currency,
                s.before,
                s.after,
                s.reversal
                    .as_ref()
                    .map(|p| format!("   proposed reversal {}", p.date))
                    .unwrap_or_default()
            )?;
        }
        writeln!(out, "Before adjustments")?;
        statement(out, &r.before)?;
        writeln!(out, "After adjustments")?;
        statement(out, a)
    })
}
