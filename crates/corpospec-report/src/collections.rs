//! Invoice cash and outstanding exposure by legal owner and native currency.
use crate::inventory::Snapshot;
use anyhow::{Result, anyhow, ensure};
use corpospec_validate::{
    InsightFilter,
    layers::collections::{self, Cash, Review, Totals},
    runner::run_structured_with_dir,
};
use serde::Serialize;
use std::{fmt::Write as _, path::PathBuf};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Include invoices opened and cash both booked and valued through YYYY-MM-DD
    #[arg(long)]
    as_of: String,
    /// Select a local legal entity by ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    /// Require supported invoice cash, no open invoices and no unresolved allocations
    #[arg(long)]
    pub check: bool,
    /// Save a new private offline review
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Report(pub Review);

pub(crate) fn guard(path: &str) -> Result<()> {
    let lower = path.to_ascii_lowercase();
    for (prefix, slug) in [
        ("financials/subledger/invoices-issued/", "invoice-issued"),
        (
            "financials/subledger/invoices-received/",
            "invoice-received",
        ),
        (
            "financials/subledger/bank-transactions/",
            "bank-transaction",
        ),
        ("financials/bank-accounts/", "bank-account"),
        ("financials/bank-accounts.", "bank-account"),
    ] {
        if lower.starts_with(prefix) {
            ensure!(
                path.ends_with(".yaml")
                    && path.starts_with(prefix)
                    && corpospec_types::root_for_path(path).is_some_and(|r| r.slug == slug),
                "Use registered .yaml files for invoices and bank records."
            );
        }
    }
    Ok(())
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        // Detailed loader diagnostics can contain paths, IDs and source
        // text. Keep them out of a report intended for restricted sharing.
        let invalid = || {
            anyhow!(
                "Check the company directory, registered .yaml files and references with corpospec validate."
            )
        };
        let snapshot = Snapshot::load_guarded(&self.root.join(&self.corpospec_dir), guard)
            .map_err(|_| invalid())?;
        let validation =
            run_structured_with_dir(&self.root, None, &self.corpospec_dir, InsightFilter::All)
                .map_err(|_| invalid())?;
        if snapshot.inventory().invalid != 0
            || validation.total_errors != 0
            || crate::links::Report::all(&snapshot)
                .map_err(|_| invalid())?
                .has_blocking_references()
        {
            return Err(invalid());
        }
        let report = Report(collections::review(
            snapshot.records(),
            &self.as_of,
            self.entity.as_deref(),
        )?);
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("collections.html"), &report, path)?;
        }
        Ok(report)
    }
}

fn label(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
        .unwrap_or_default()
}

fn amounts(out: &mut String, label: &str, t: &Totals) {
    let _ = writeln!(
        out,
        "  {label} ({})   Gross {}   Withheld {}   Payable {}\n    Applied {}   Supported {}   Open {}\n    Upcoming {}   Due today {}   Overdue {}\n    Booked after due {}   Valued after due {}",
        t.count,
        t.gross,
        t.withheld,
        t.payable,
        t.applied,
        t.supported,
        t.outstanding,
        t.upcoming,
        t.due_today,
        t.overdue,
        t.booked_after_due,
        t.valued_after_due
    );
}

fn statement(out: &mut String, label: &str, c: &Cash) {
    let _ = writeln!(
        out,
        "  {label} {}   Supported {}   Outside invoices {}   Unresolved {}",
        c.total, c.supported, c.outside, c.unresolved
    );
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.0.passed,
            "Review open balances, statement evidence, excluded credits and payer attribution. Require at least one supported cash application."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let r = &self.0;
        let mut out = format!(
            "Invoice cash   {}   {}\n{}\n",
            r.as_of,
            if r.passed { "CHECKS PASS" } else { "REVIEW" },
            r.basis
        );
        if r.books.is_empty() {
            out.push_str("No invoice or statement records in scope.\n");
        }
        for b in &r.books {
            let _ = writeln!(out, "\nEntity {}   {}", b.issuer, b.currency);
            amounts(&mut out, "Receivables", &b.receivables);
            amounts(&mut out, "Payables", &b.payables);
            statement(&mut out, "Inflows", &b.inflows);
            statement(&mut out, "Outflows", &b.outflows);
            let _ = writeln!(
                out,
                "  Excluded   Drafts {}   Credits {}   Written off {}",
                b.drafts, b.credits, b.written_off
            );
            for i in &b.invoices {
                let _ = writeln!(
                    out,
                    "  Invoice {}   {} {}   Due {}   Days past due {}\n    Payable {}   Applied {}   Supported {}   Open {}   Plan {}   External links {}",
                    i.number,
                    if i.issued { "Issued" } else { "Received" },
                    i.opened,
                    i.due,
                    i.days_past_due,
                    i.payable,
                    i.applied,
                    i.supported,
                    i.outstanding,
                    label(&i.plan),
                    i.external_links
                );
                for a in &i.applications {
                    let _ = writeln!(
                        out,
                        "    Statement {}   Applied {} {}",
                        a.statement, b.currency, a.amount
                    );
                }
            }
            for s in &b.statements {
                let _ = writeln!(
                    out,
                    "  Statement {}   Booked {}   Valued {}   {}   {}",
                    s.number,
                    s.booked,
                    s.valued,
                    s.amount,
                    label(&s.state)
                );
            }
        }
        out
    }
}
