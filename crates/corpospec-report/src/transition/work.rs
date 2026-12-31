//! A review queue from current records. No legal assignment, novation,
//! historical payment status or cash receipt follows from this list.
use super::{Entity, Register, Snapshot};
use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
pub struct Review {
    pub id: String,
    pub schema: &'static str,
    pub date: String,
    pub entity: Option<String>,
    pub reason: &'static str,
}

fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().context("Missing transition source field.")
}

pub(super) fn outstanding(
    snapshot: &Snapshot,
    register: &Register<'_>,
    entities: &[Entity],
    through: &str,
) -> Result<Vec<Review>> {
    let ended = entities
        .iter()
        .filter(|e| e.terminal_on.is_some())
        .map(|e| e.entity.as_str())
        .collect::<BTreeSet<_>>();
    if ended.is_empty() {
        return Ok(Vec::new());
    }
    let mut work = Vec::new();
    let rows = |s| snapshot.documents.get(s).into_iter().flatten();
    let owner = |v: &Value| {
        register
            .identity(field(v, "entity")?, "entity")
            .context("Unknown entity in transition evidence.")
    };
    let mut add =
        |v: &Value, schema: &'static str, day: &str, entity: Option<&str>, reason| -> Result<()> {
            let id = register
                .identity(field(v, "id")?, schema)
                .context("Ambiguous handoff record.")?;
            work.push(Review {
                id: id.into(),
                schema,
                date: day.into(),
                entity: entity.map(str::to_owned),
                reason,
            });
            Ok(())
        };
    for (schema, stamp) in [
        ("invoice-issued", "issued_at"),
        ("invoice-received", "received_at"),
    ] {
        for invoice in rows(schema) {
            let start = field(invoice, stamp)?;
            if start > through || invoice["status"] == "draft" {
                continue;
            }
            let entity = owner(invoice)?;
            if !ended.contains(entity) {
                continue;
            }
            let reason = match field(invoice, "status")? {
                "issued" | "partially_paid" | "overdue" => "Open invoice in the checkout",
                "paid" if register.dated_payment(invoice, through) => continue,
                "paid" => "Full payment timing unconfirmed at cutoff",
                _ => "Credit or write-off date unconfirmed at cutoff",
            };
            add(invoice, schema, start, Some(entity), reason)?;
        }
    }
    let mut parties = BTreeMap::<_, BTreeSet<_>>::new();
    for item in rows("agreement-obligation") {
        let day = field(item, "effective_from")?;
        if day > through {
            continue;
        }
        let entity = owner(item)?;
        let agreement = register
            .identity(field(item, "agreement")?, "contract")
            .context("Unknown agreement in transition evidence.")?;
        parties.entry(agreement).or_default().insert(entity);
        if ended.contains(entity) && item["closed_on"].as_str().is_none_or(|d| d > through) {
            add(
                item,
                "agreement-obligation",
                day,
                Some(entity),
                "No obligation closure by cutoff",
            )?;
        }
    }
    for contract in rows("contract") {
        let day = field(contract, "effective_date")?;
        let active = matches!(field(contract, "status")?, "active" | "disputed");
        if day > through || !active {
            continue;
        }
        let id = field(contract, "id")?;
        let linked = parties.remove(id).unwrap_or_default();
        let counterparty = register
            .identity(field(contract, "counterparty")?, "entity")
            .filter(|entity| ended.contains(entity));
        let reason = if contract["status"] == "disputed" {
            "Disputed contract in the checkout"
        } else if contract["expiration_date"]
            .as_str()
            .is_some_and(|d| d < through)
        {
            "Active contract past stated expiry. Review renewal"
        } else {
            "Active contract in the checkout"
        };
        // The contract schema itself has no owner. Surface unassigned
        // candidates once, even if several companies ended on the same day.
        if let Some(other) = counterparty
            && !linked.contains(other)
        {
            add(
                contract,
                "contract",
                day,
                Some(other),
                "Ended entity is the counterparty on a current contract",
            )?;
        }
        if linked.is_empty() && counterparty.is_none() {
            add(contract, "contract", day, None, reason)?;
        } else {
            for entity in linked.intersection(&ended) {
                add(contract, "contract", day, Some(entity), reason)?;
            }
        }
    }
    work.sort_unstable_by(|a, b| (&a.date, &a.id, &a.entity).cmp(&(&b.date, &b.id, &b.entity)));
    Ok(work)
}
