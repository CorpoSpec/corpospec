//! Dated review of issuer decisions, record-date claims and payments.
//! Names, references, addresses and decision text never enter these views.
#[cfg(feature = "confirmations")]
mod evidence;

use anyhow::{Context, Result, ensure};
use corpospec_types::dividend_distribution::{Allocation, Amount};
use corpospec_validate::layers::distributions::{
    self, Comparison, Declaration, Filing, Ownership, Vote,
};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Write as _, path::PathBuf};

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Inclusive review date (YYYY-MM-DD)
    #[arg(long)]
    as_of: String,
    /// Select a local issuing entity by ID or extensionless record path
    #[arg(long)]
    entity: Option<String>,
    #[cfg(feature = "confirmations")]
    #[command(flatten)]
    trust: evidence::Trust,
    /// Write a new private offline review
    #[arg(long)]
    html: Option<PathBuf>,
    /// Require dated basic positions, an approved declaration and independent receipts
    #[arg(long)]
    pub check: bool,
}

#[derive(Default)]
struct Checks {
    results: BTreeMap<(usize, Option<usize>), &'static str>,
    quorum: Option<u8>,
    unexpected: usize,
    passed: bool,
}

#[derive(Serialize)]
pub struct Report {
    pub as_of: String,
    pub basis: &'static str,
    pub quorum: Option<u8>,
    pub unexpected: usize,
    pub distributions: Vec<Distribution>,
    pub passed: bool,
}

#[derive(Serialize)]
pub struct Distribution {
    pub number: usize,
    pub issuer: usize,
    pub kind: String,
    pub status_now: String,
    pub scope: &'static str,
    pub currency: String,
    pub source_fiscal_year: i64,
    pub declared_on: String,
    pub record_date: String,
    pub payment_date: String,
    pub vote: Vote,
    pub vote_date: Option<String>,
    pub approval_confirmation: &'static str,
    pub ownership: Ownership,
    pub unlisted_holders: Option<usize>,
    pub above_current_limit: Option<bool>,
    pub filing: Filing,
    pub reserve_claim: Option<bool>,
    pub per_unit: Amount,
    pub total: Allocation,
    pub dated_net: Amount,
    pub confirmed_net: Amount,
    pub recipients: Vec<Recipient>,
    pub passed: bool,
}

#[derive(Serialize)]
pub struct Recipient {
    pub number: usize,
    pub amounts: Allocation,
    pub basic_units: Option<Amount>,
    pub current_units: Comparison,
    pub timing: &'static str,
    pub paid_on: Option<String>,
    pub confirmation: &'static str,
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let snapshot = crate::stock::checked_snapshot_with(
            &self.root,
            &self.corpospec_dir,
            &[
                ("entity/equity/dividends/", "dividend-distribution"),
                ("entity/equity/cap-tables/", "cap-table"),
                ("entity/equity/share-registers/", "share-register"),
                ("entity/equity/transactions/", "equity-transaction"),
                ("entity/equity/stock-classes/", "stock-class"),
                ("entity/equity/stakeholders/", "stakeholder"),
                ("entity/shareholders/", "shareholder"),
                ("governance/resolutions/", "resolution"),
                ("financials/tax/returns/", "tax-return"),
                ("legal/regulatory-filings/", "regulatory-filing"),
            ],
        )
        .map_err(|_| {
            anyhow::anyhow!(
                "Check the registered company records and references with corpospec validate."
            )
        })?;
        let rows = distributions::review(snapshot.records(), &self.as_of, self.entity.as_deref())
            .map_err(anyhow::Error::msg)?;
        #[cfg(feature = "confirmations")]
        let checks = self.trust.confirm(&rows, &self.as_of)?;
        #[cfg(not(feature = "confirmations"))]
        let checks = Checks::default();
        let mut issuers = BTreeMap::new();
        let mut distributions = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let next = issuers.len() + 1;
            let issuer = *issuers.entry(row.entity).or_insert(next);
            distributions.push(project(i, issuer, row, &checks, &self.as_of)?);
        }
        let passed =
            checks.passed && !distributions.is_empty() && distributions.iter().all(|d| d.passed);
        let report = Report {
            as_of: self.as_of.clone(),
            basis: "Current checkout. Dated claims include payments reported by the cutoff. Confirmation requires independent statements under a separately supplied policy. Check voting authority, source independence, distributable profits and tax treatment separately.",
            quorum: checks.quorum,
            unexpected: checks.unexpected,
            distributions,
            passed,
        };
        if let Some(path) = &self.html {
            crate::private_html::write(include_str!("review.html"), &report, path)?;
        }
        Ok(report)
    }
}

fn project(
    i: usize,
    issuer: usize,
    row: &Declaration<'_>,
    checks: &Checks,
    cutoff: &str,
) -> Result<Distribution> {
    let d = row.source;
    let field = |k: &str| d[k].as_str().context("Missing distribution field.");
    let status = field("status")?;
    let due = field("payment_date")?;
    let mut recipients = Vec::new();
    let mut dated_net = Amount::default();
    let mut confirmed_net = Amount::default();
    let active = matches!(status, "approved" | "in_payment" | "paid");
    let approval_confirmation = checks
        .results
        .get(&(i, None))
        .copied()
        .unwrap_or(if active {
            "unconfirmed"
        } else {
            "outside_scope"
        });
    for (j, person) in row.recipients.iter().enumerate() {
        let signed = checks.results.get(&(i, Some(j))).copied();
        let timing = if !active {
            "outside_scope"
        } else if let Some(paid) = person.paid_on {
            dated_net = dated_net
                .checked_add(person.amounts.net)
                .context("Reported payments exceed precision.")?;
            if paid > due {
                "paid_late"
            } else {
                "paid_by_due_date"
            }
        } else if person.undated {
            "undated_claim"
        } else if cutoff < due {
            "scheduled"
        } else if cutoff == due {
            "due_today"
        } else {
            "overdue"
        };
        let confirmation = signed.unwrap_or(
            if !active || field("kind")? == "stock_dividend" || !person.amounts.net.positive() {
                "outside_scope"
            } else if person.paid_on.is_none() {
                "no_dated_claim"
            } else {
                "unconfirmed"
            },
        );
        if confirmation == "confirmed" {
            confirmed_net = confirmed_net
                .checked_add(person.amounts.net)
                .context("Confirmed payments exceed precision.")?;
        }
        recipients.push(Recipient {
            number: j + 1,
            amounts: person.amounts,
            basic_units: person.basic_units,
            current_units: person.current_units,
            timing,
            paid_on: person.paid_on.map(str::to_owned),
            confirmation,
        });
    }
    let passed = status == "paid"
        && row.vote == Vote::Recorded
        && approval_confirmation == "confirmed"
        && row.ownership == Ownership::MatchedBasic
        && recipients
            .iter()
            .all(|claim| claim.confirmation == "confirmed");
    Ok(Distribution {
        number: i + 1,
        issuer,
        kind: field("kind")?.into(),
        status_now: status.into(),
        scope: if row.class.is_some() {
            "one_class"
        } else {
            "all_classes"
        },
        currency: field("currency")?.into(),
        source_fiscal_year: d["source_fiscal_year"]
            .as_i64()
            .context("Missing fiscal year.")?,
        declared_on: field("declared_on")?.into(),
        record_date: field("record_date")?.into(),
        payment_date: due.into(),
        vote: row.vote,
        vote_date: row.resolution["date"]
            .as_str()
            .filter(|_| row.vote != Vote::NoApprovalClaim)
            .map(str::to_owned),
        approval_confirmation,
        ownership: row.ownership,
        unlisted_holders: row.unlisted_holders,
        above_current_limit: row.above_current_limit,
        filing: row.filing,
        reserve_claim: d["ug_reserve_compliant"].as_bool(),
        per_unit: row.per_unit,
        total: row.total,
        dated_net,
        confirmed_net,
        recipients,
        passed,
    })
}

fn label(v: impl Serialize) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|s| s.as_str().map(|v| v.replace('_', " ")))
        .unwrap_or_default()
}

impl Report {
    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.passed,
            "Review recorded votes, basic positions on the record date, dated payments and independent confirmations."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut result = format!(
            "Distributions through {}   {}\n{}\n",
            self.as_of,
            if self.passed {
                "Passed"
            } else {
                "Review required"
            },
            self.basis
        );
        if self.distributions.is_empty() {
            result.push_str("No declarations in scope.\n");
        }
        if let Some(n) = self.quorum {
            writeln!(
                result,
                "Confirmations required per event {n}   Unexpected events {}",
                self.unexpected
            )
            .unwrap();
        }
        for d in &self.distributions {
            writeln!(
                result,
                "\nIssuer {}   Distribution {}   {}   {}   {}   FY {}",
                d.issuer,
                d.number,
                label(&d.kind),
                d.currency,
                label(d.scope),
                d.source_fiscal_year
            )
            .unwrap();
            writeln!(
                result,
                "  Declared {}   Record {}   Scheduled {}",
                d.declared_on, d.record_date, d.payment_date
            )
            .unwrap();
            writeln!(
                result,
                "  Current status {}   Vote {}   {}   Approval {}",
                label(&d.status_now),
                label(d.vote),
                d.vote_date.as_deref().unwrap_or("—"),
                label(d.approval_confirmation)
            )
            .unwrap();
            writeln!(
                result,
                "  Record-date units {}   Filing {}",
                label(d.ownership),
                label(d.filing)
            )
            .unwrap();
            if let Some(n) = d.unlisted_holders {
                writeln!(result, "  Basic holders absent from allocation {n}").unwrap();
            }
            if d.above_current_limit == Some(true) {
                result.push_str(
                    "  Above current authorization less reserves. Check historical capacity.\n",
                );
            }
            if let Some(claim) = d.reserve_claim {
                writeln!(result, "  Reserve compliance claim {claim}").unwrap();
            }
            writeln!(
                result,
                "  {} units × {}   Gross {}   Withheld {}   Net {}",
                d.total.units, d.per_unit, d.total.gross, d.total.withholding, d.total.net
            )
            .unwrap();
            writeln!(
                result,
                "  Dated net {}   Confirmed net {}",
                d.dated_net, d.confirmed_net
            )
            .unwrap();
            for line in &d.recipients {
                writeln!(
                    result,
                    "    Recipient {}   {} units   Gross {}   Withheld {}   Net {}",
                    line.number,
                    line.amounts.units,
                    line.amounts.gross,
                    line.amounts.withholding,
                    line.amounts.net
                )
                .unwrap();
                writeln!(
                    result,
                    "      Record-date basic {}   Current units {}   {}   {}   {}",
                    line.basic_units
                        .map(|n| n.to_string())
                        .as_deref()
                        .unwrap_or("unknown"),
                    label(line.current_units),
                    label(line.timing),
                    line.paid_on.as_deref().unwrap_or("—"),
                    label(line.confirmation)
                )
                .unwrap();
            }
        }
        result
    }
}
