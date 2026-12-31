//! Use the same signed v1 inventory contract as report confirmations. An
//! approval covers the allocation. A separate event attests to each receipt.
use super::{Checks, Declaration};
use crate::confirmations::{export, read};
use anyhow::{Context, Result, ensure};
use corpospec_ontology::evidence::{Bundle, BundleVersion, Event, Policy};
use corpospec_validate::integrity::content_hash;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(clap::Args)]
pub(super) struct Trust {
    /// Independently provisioned v1 trust policy covering declarations and payments
    #[arg(long)]
    policy: Option<PathBuf>,
    /// Signed v1 observations of approvals and payments
    #[arg(long, requires = "policy")]
    evidence: Option<PathBuf>,
    /// Save expected events to a new private JSON file
    #[arg(long, requires = "policy", conflicts_with = "html")]
    inventory: Option<PathBuf>,
}

fn digest(v: &Value) -> Result<String> {
    content_hash(v).context("Cannot encode this distribution.")
}

fn event(entity: &str, record: &str, party: Option<&str>, date: &str, hash: &str) -> Result<Event> {
    let id = digest(
        &json!({"version":"corpospec.distribution-id/v1","distribution":record,"recipient":party}),
    )?;
    let (action, unit) = if party.is_some() {
        ("receive-distribution", "receipt")
    } else {
        ("approve-distribution", "decision")
    };
    Ok(Event::Activity {
        id: format!(
            "distribution-{}",
            id.strip_prefix("sha256:")
                .context("Unsupported event ID.")?
        ),
        entity: entity.to_owned(),
        date: date.to_owned(),
        action: action.to_owned(),
        subject: format!("distribution/v1/{hash}"),
        quantity: 1,
        unit: unit.to_owned(),
    })
}

impl Trust {
    pub(super) fn confirm(&self, rows: &[Declaration<'_>], as_of: &str) -> Result<Checks> {
        let Some(path) = &self.policy else {
            return Ok(Checks::default());
        };
        let policy = read::<Policy>(path)?;
        let bundle = self
            .evidence
            .as_ref()
            .map(|p| read::<Bundle>(p))
            .transpose()?
            .unwrap_or(Bundle {
                version: BundleVersion::V1,
                envelopes: vec![],
            });
        let mut events = vec![];
        let mut positions = BTreeMap::new();
        for (i, row) in rows.iter().enumerate() {
            let v = row.source;
            if !matches!(
                v["status"].as_str(),
                Some("approved" | "in_payment" | "paid")
            ) {
                continue;
            }
            let record = v["id"]
                .as_str()
                .context("Expected a distribution identifier.")?;
            let allocations = row
                .recipients
                .iter()
                .map(|r| {
                    json!({
                        "party":r.party,"amounts":r.amounts
                    })
                })
                .collect::<Vec<_>>();
            // Payment updates leave the original decision envelope reusable.
            // A change of party, rate, terms or agenda changes its subject.
            let vote = digest(&json!({
                "version":"corpospec.distribution-approval/v1",
                "distribution":record,"entity":row.entity,"class":row.class,
                "kind":v["kind"],"currency":v["currency"],"per_unit":row.per_unit,
                "declared_on":v["declared_on"],"record_date":v["record_date"],
                "payment_date":v["payment_date"],"source_fiscal_year":v["source_fiscal_year"],
                "resolution":row.resolution,"allocations":allocations,
            }))?;
            let expected = event(
                row.entity,
                record,
                None,
                row.resolution["date"]
                    .as_str()
                    .context("Expected a resolution date.")?,
                &vote,
            )?;
            positions.insert(expected.id().to_owned(), (i, None));
            events.push(expected);
            for (j, recipient) in row.recipients.iter().enumerate() {
                let Some(date) = recipient.paid_on else {
                    continue;
                };
                if !recipient.amounts.net.positive() || v["kind"] == "stock_dividend" {
                    continue;
                }
                let payment = digest(&json!({
                    "version":"corpospec.distribution-receipt/v1","approval":vote,
                    "party":recipient.party,"net":recipient.amounts.net,
                    "currency":v["currency"],"paid_on":date,
                }))?;
                let expected = event(row.entity, record, Some(recipient.party), date, &payment)?;
                positions.insert(expected.id().to_owned(), (i, Some(j)));
                events.push(expected);
            }
            ensure!(
                events.len() <= 10_000,
                "Review at most 10,000 decision and receipt events at once."
            );
        }
        ensure!(
            !events.is_empty(),
            "Supply a visible approval or paid declaration for independent verification."
        );
        let inventory = policy.inventory(events)?;
        let verified = policy.verify(&inventory, &bundle, as_of)?;
        let mut results = BTreeMap::new();
        for check in verified.checks {
            let key = positions
                .remove(&check.id)
                .context("Unexpected event identifier.")?;
            let state = if check.passed {
                "confirmed"
            } else if !check.contradicted_by.is_empty() {
                "contradicted"
            } else if check.confirmed_by.is_empty() {
                "unconfirmed"
            } else {
                "partial"
            };
            results.insert(key, state);
        }
        if let Some(path) = &self.inventory {
            export(path, &inventory)?;
        }
        Ok(Checks {
            results,
            quorum: Some(verified.quorum),
            unexpected: verified.unexpected.len(),
            passed: verified.passed,
        })
    }
}
