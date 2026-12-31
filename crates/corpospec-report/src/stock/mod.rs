//! Exact end-of-day inventory and optional comparison to a separate count.
//! Quantities with different units, owners, lots or bins are never pooled.
mod counts;
mod view;

use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use corpospec_validate::{
    InsightFilter,
    layers::stock::{self, SCALE},
    runner::run_structured_with_dir,
};
use serde::Serialize;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Options {
    #[arg(default_value = ".")]
    root: PathBuf,
    #[arg(long, default_value = ".corpospec")]
    corpospec_dir: String,
    /// Reconstruct movements through the end of this day (YYYY-MM-DD)
    #[arg(long, value_parser = date)]
    as_of: NaiveDate,
    /// Select a single legal owner by ID or company-relative stem
    #[arg(long)]
    entity: Option<String>,
    /// Select this exact location, excluding child bins
    #[arg(long)]
    location: Option<String>,
    /// Compare a local count file in stock-count JSON format
    #[arg(long, conflicts_with = "observation")]
    counts: Option<PathBuf>,
    /// Compare one point-in-time stock observation as a sample
    #[arg(long)]
    observation: Option<String>,
    /// Require a full count with every positive balance present and no discrepancies
    #[arg(long)]
    pub check: bool,
    /// Write a new private HTML report with per-lot movement histories
    #[arg(long)]
    html: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub as_of: String,
    pub entity: Option<String>,
    pub location: Option<String>,
    pub basis: Basis,
    pub status: Status,
    pub positions: Vec<Position>,
    pub returns: Vec<Return>,
}

/// A location's custody of one return case. Opaque evidence pointers, reasons
/// and operators stay in the underlying records and private data-room appendix.
#[derive(Debug, Serialize)]
pub struct Return {
    pub id: String,
    pub entity: String,
    pub customer: String,
    pub order: String,
    pub shipment: String,
    pub item: String,
    pub lot: String,
    pub location: String,
    pub unit: String,
    pub opened_on: String,
    pub closed_on: Option<String>,
    pub authorized: String,
    pub received: String,
    pub held: String,
    pub released: String,
    pub written_off: String,
    pub claim: Option<Claim>,
}

#[derive(Debug, Serialize)]
pub struct Claim {
    pub requested_on: String,
    pub kind: corpospec_types::customer_return::Remedy,
    pub amount: Option<corpospec_types::foundation::Money>,
}

impl From<stock::ReturnCase> for Return {
    fn from(r: stock::ReturnCase) -> Self {
        Self {
            id: r.id,
            entity: r.entity,
            customer: r.customer,
            order: r.order,
            shipment: r.shipment,
            item: r.item,
            lot: r.lot,
            location: r.location,
            unit: r.unit,
            opened_on: r.opened_on,
            closed_on: r.closed_on,
            authorized: decimal(r.authorized),
            received: decimal(r.received),
            held: decimal(r.held),
            released: decimal(r.released),
            written_off: decimal(r.written_off),
            claim: r.claim.map(|c| Claim {
                requested_on: c.requested_on.0,
                kind: c.kind,
                amount: c.amount,
            }),
        }
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Ledger,
    FullCount,
    Sample,
    Observation,
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    NoActivity,
    BookOnly,
    Matched,
    SampleMatched,
    Differences,
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    Unchecked,
    Matched,
    Missing,
    Unexpected,
    Difference,
}

#[derive(Debug, Serialize)]
pub struct Position {
    pub entity: String,
    pub location: String,
    pub item: String,
    pub lot: String,
    pub unit: String,
    /// Physical balance, including goods held for inspection.
    pub book: Option<String>,
    pub held: Option<String>,
    pub usable: Option<String>,
    pub counted: Option<String>,
    /// Counted minus book when both are available.
    pub difference: Option<String>,
    pub finding: Finding,
    pub movements: Vec<Movement>,
}

#[derive(Debug, Serialize)]
pub struct Movement {
    pub id: String,
    pub date: String,
    pub sequence: i64,
    pub kind: String,
    pub delta: String,
    pub balance: String,
    pub held: String,
}

fn date(s: &str) -> std::result::Result<NaiveDate, &'static str> {
    s.parse::<NaiveDate>()
        .ok()
        .filter(|v| s.len() == 10 && s == v.to_string())
        .ok_or("Expected a calendar date in YYYY-MM-DD format")
}

pub(crate) fn decimal(n: i128) -> String {
    let value = n.unsigned_abs();
    let factor = SCALE as u128;
    let sign = if n < 0 { "-" } else { "" };
    let mut result = format!("{sign}{}", value / factor);
    if !value.is_multiple_of(factor) {
        result.push('.');
        result.push_str(format!("{:09}", value % factor).trim_end_matches('0'));
    }
    result
}

/// Perform the same file, schema, identity and posting checks before
/// reconstructing balances, service history or other operating measures.
pub(crate) fn checked_snapshot(root: &std::path::Path, corpospec_dir: &str) -> Result<Snapshot> {
    checked_snapshot_with(
        root,
        corpospec_dir,
        &[
            ("operations/stock-movements/", "stock-movement"),
            ("operations/returns/", "customer-return"),
            ("metrics/observations/", "metric-observation"),
            ("sustainability/observations/", "impact-observation"),
            ("operations/executions/", "execution"),
            ("operations/locations/", "location"),
            ("commercial/subscriptions/", "subscription"),
            ("product/revisions/", "item-revision"),
        ],
    )
}

pub(crate) fn checked_snapshot_with(
    root: &std::path::Path,
    corpospec_dir: &str,
    guarded: &[(&str, &str)],
) -> Result<Snapshot> {
    let snapshot = Snapshot::load_guarded(&root.join(corpospec_dir), |path| {
        let lower = path.to_ascii_lowercase();
        for &(prefix, slug) in guarded {
            if lower.starts_with(prefix) {
                ensure!(
                    path.ends_with(".yaml")
                        && path.starts_with(prefix)
                        && corpospec_types::root_for_path(path)
                            .is_some_and(|root| root.slug == slug),
                    "Use registered .yaml files in {prefix} before generating this report."
                );
            }
        }
        Ok(())
    })?;
    ensure!(
        snapshot.inventory().invalid == 0,
        "Invalid records. Run corpospec validate before generating this report."
    );
    let validation = run_structured_with_dir(root, None, corpospec_dir, InsightFilter::All)?;
    ensure!(
        validation.total_errors == 0,
        "Company validation failed. Run corpospec validate before generating this report."
    );
    // Check collisions with local files too. Neither an untyped ID nor a
    // filename alias may shadow an item, owner or bin used by this report.
    let links = crate::links::Report::all(&snapshot)?;
    ensure!(
        !links.has_blocking_references(),
        "Fix broken references with corpospec report links before generating this report."
    );
    drop(links);
    Ok(snapshot)
}

impl Options {
    pub fn run(&self) -> Result<Report> {
        let snapshot = checked_snapshot(&self.root, &self.corpospec_dir)?;
        let day = self.as_of.to_string();
        let catalog = counts::Catalog::build(&snapshot)?;
        let mut scope = catalog.scope(self.entity.as_deref(), self.location.as_deref())?;
        if let Some(path) = &self.counts {
            catalog.sheet(&mut scope, path, &day)?;
        }
        if let Some(key) = &self.observation {
            catalog.observation(&mut scope, key, &day)?;
        }
        let ledger = stock::inventory(snapshot.records(), &day)
            .context("Unable to reconstruct stock movements.")?;
        let report = Report::compare(day, ledger, scope)?;
        if let Some(path) = &self.html {
            report.write_html(path)?;
        }
        Ok(report)
    }
}

impl Report {
    fn compare(
        as_of: String,
        ledger: stock::Inventory,
        mut scope: counts::Scope<'_>,
    ) -> Result<Self> {
        let mut positions = Vec::new();
        let mut discrepancies = false;
        let returns = ledger
            .returns
            .into_iter()
            .filter(|case| {
                scope.entity.is_none_or(|id| id == case.entity)
                    && scope.location.is_none_or(|id| id == case.location)
            })
            .map(Return::from)
            .collect();
        for row in ledger.positions {
            if scope.entity.is_some_and(|id| id != row.entity)
                || scope.location.is_some_and(|id| id != row.location)
            {
                continue;
            }
            // A count always selects one exact bin in one entity.
            let count = scope
                .counted
                .get_mut(row.item.as_str())
                .and_then(|lots| lots.remove(&row.lot));
            let (finding, counted, difference) = if let Some((unit, quantity)) = count {
                ensure!(
                    unit == row.unit,
                    "Count and stock history use different units."
                );
                let delta = quantity
                    .checked_sub(row.quantity)
                    .context("Stock difference exceeds the supported range.")?;
                let finding = if delta == 0 {
                    Finding::Matched
                } else {
                    Finding::Difference
                };
                (finding, Some(decimal(quantity)), Some(decimal(delta)))
            } else if scope.basis == Basis::FullCount && row.quantity > 0 {
                (Finding::Missing, None, None)
            } else {
                (Finding::Unchecked, None, None)
            };
            discrepancies |= matches!(finding, Finding::Difference | Finding::Missing);
            positions.push(Position {
                held: Some(decimal(row.held)),
                usable: Some(decimal(row.usable())),
                entity: row.entity,
                location: row.location,
                item: row.item,
                lot: row.lot,
                unit: row.unit,
                book: Some(decimal(row.quantity)),
                counted,
                difference,
                finding,
                movements: row
                    .movements
                    .into_iter()
                    .map(|m| Movement {
                        id: m.id,
                        date: m.date,
                        sequence: m.sequence,
                        kind: m.kind,
                        delta: decimal(m.delta),
                        balance: decimal(m.balance),
                        held: decimal(m.held),
                    })
                    .collect(),
            });
        }
        // Keep unmatched counts visible. A missing book entry has no known
        // quantity. Substituting zero would manufacture a numerical variance.
        let mut budget = 32_usize * 1024 * 1024;
        for (item, lots) in scope.counted {
            for (lot, (unit, quantity)) in lots {
                discrepancies = true;
                let entity = scope.entity.context("Count requires an owner.")?;
                let location = scope.location.context("Count requires a location.")?;
                budget = budget
                    .checked_sub(
                        entity.len() + location.len() + item.len() + unit.len() + lot.len() + 256,
                    )
                    .context("Unexpected count output exceeds 32 MiB.")?;
                positions.push(Position {
                    entity: entity.to_owned(),
                    location: location.to_owned(),
                    item: item.to_owned(),
                    lot,
                    unit,
                    book: None,
                    held: None,
                    usable: None,
                    counted: Some(decimal(quantity)),
                    difference: None,
                    finding: Finding::Unexpected,
                    movements: Vec::new(),
                });
            }
        }
        positions.sort_by(|a, b| {
            (&a.entity, &a.location, &a.item, &a.lot).cmp(&(
                &b.entity,
                &b.location,
                &b.item,
                &b.lot,
            ))
        });
        let status = if discrepancies {
            Status::Differences
        } else if positions.is_empty() {
            Status::NoActivity
        } else {
            match scope.basis {
                Basis::Ledger => Status::BookOnly,
                Basis::FullCount => Status::Matched,
                Basis::Sample | Basis::Observation => Status::SampleMatched,
            }
        };
        Ok(Self {
            as_of,
            entity: scope.entity.map(str::to_owned),
            location: scope.location.map(str::to_owned),
            basis: scope.basis,
            status,
            positions,
            returns,
        })
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.status == Status::Matched
                && self.basis == Basis::FullCount
                && self.positions.iter().any(|p| p.finding == Finding::Matched),
            "Require a matching full count at a single location with recorded movements."
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn exact_decimal_output_retains_every_place_and_sign() {
        for (n, expected) in [
            (0, "0"),
            (-1, "-0.000000001"),
            (10_300_200_000, "10.3002"),
            (
                9_007_199_254_740_991_000_000_001,
                "9007199254740991.000000001",
            ),
        ] {
            assert_eq!(super::decimal(n), expected);
        }
    }
}
