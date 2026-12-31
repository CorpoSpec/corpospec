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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Quantity>,
}

/// Exact decimal strings preserve inventory precision in browser clients.
#[derive(Debug, Serialize)]
pub struct Quantity {
    pub value: String,
    pub unit: String,
}

fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().context("Missing transition source field.")
}

// The evidence link selects a resolution, not an agenda item. A vote on a
// different contract cannot settle this one. Ambiguous outcomes need review.
fn approved_for(register: &Register<'_>, doc: &Value, agreement: &str) -> bool {
    let matches = |key: &Value| {
        key.as_str()
            .and_then(|id| register.identity(id, "contract"))
            == Some(agreement)
    };
    let single_agreement = doc["related_contracts"]
        .as_array()
        .is_some_and(|links| !links.is_empty() && links.iter().all(matches));
    let mut matched = false;
    for item in doc["items"].as_array().into_iter().flatten() {
        let link = &item["related_contract"];
        if matches(link) || (link.is_null() && single_agreement) {
            if item["outcome"] != "approved" {
                return false;
            }
            matched = true;
        }
    }
    matched
        && doc["decision_makers"]
            .as_array()
            .is_some_and(|people| !people.is_empty())
}

// Handoff requires a usable local record by the cutoff. Dating an item
// establishes availability only, never acceptance of the deliverable.
fn dated_support(register: &Register<'_>, key: &str, agreement: &str, through: &str) -> bool {
    for (slug, stamp) in [
        ("invoice-issued", "issued_at"),
        ("invoice-received", "received_at"),
        ("audit-evidence", "collected_on"),
        ("regulatory-filing", "filed_on"),
        ("bdr", "date"),
        ("resolution", "date"),
    ] {
        let Some(doc) = register.lookup(key, slug) else {
            continue;
        };
        let usable = match slug {
            "bdr" => doc["status"] == "accepted",
            "resolution" => approved_for(register, doc, agreement),
            "regulatory-filing" => matches!(
                doc["status"].as_str(),
                Some("submitted" | "acknowledged" | "approved" | "late")
            ),
            "audit-evidence" => doc["review_status"] != "rejected",
            "invoice-issued" | "invoice-received" => doc["status"] != "draft",
            _ => false,
        };
        return usable
            && doc[stamp].as_str().is_some_and(|d| {
                d <= through
                    && d.len() == 10
                    && d.parse::<chrono::NaiveDate>()
                        .is_ok_and(|v| v.to_string() == d)
            });
    }
    false
}

pub(super) fn outstanding(
    snapshot: &Snapshot,
    register: &Register<'_>,
    entities: &[Entity],
    through: &str,
) -> Result<(Vec<Review>, Vec<Review>)> {
    let ended = entities
        .iter()
        .filter(|e| e.terminal_on.is_some())
        .map(|e| e.entity.as_str())
        .collect::<BTreeSet<_>>();
    if ended.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut work = Vec::new();
    let mut parties = BTreeMap::<_, BTreeSet<_>>::new();
    let mut manual =
        super::operational::append(snapshot, register, &ended, through, &mut work, &mut parties)?;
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
                quantity: None,
            });
            Ok(())
        };
    // Only consult collections if a selected bill claims payment. Match
    // once across all owners so a conflict cannot disappear with the filter.
    let mut settled = None;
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
                _ if invoice["total_gross"].as_f64().is_some_and(|n| n < 0.0)
                    && invoice["total_net"].as_f64().is_some_and(|n| n < 0.0) =>
                {
                    "Credit with a negative invoice total needs separate review"
                }
                "issued" | "partially_paid" | "overdue" => "Open invoice in the checkout",
                "paid" => {
                    let matched = settled.get_or_insert_with(|| register.dated_payments(through));
                    if matched
                        .as_ref()
                        .map_err(|why| anyhow::Error::msg(*why))?
                        .contains(field(invoice, "id")?)
                    {
                        continue;
                    }
                    "Full payment timing unconfirmed at cutoff. Review collections"
                }
                _ => "Credit or write-off date unconfirmed at cutoff",
            };
            add(invoice, schema, start, Some(entity), reason)?;
        }
    }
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
        if ended.contains(entity) {
            let reason = if item["closed_on"].as_str().is_none_or(|d| d > through) {
                "No obligation closure by cutoff"
            } else if item["evidence"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|key| {
                    key.as_str()
                        .is_some_and(|id| dated_support(register, id, agreement, through))
                })
            {
                continue;
            } else {
                "Closure evidence unavailable at cutoff"
            };
            add(item, "agreement-obligation", day, Some(entity), reason)?;
        }
    }
    for contract in rows("contract") {
        let day = field(contract, "effective_date")?;
        let status = field(contract, "status")?;
        let closed = matches!(status, "expired" | "terminated");
        let past_expiry = contract["expiration_date"]
            .as_str()
            .is_some_and(|d| d < through);
        // Current closed labels have no effective date. Do not treat them
        // as a historical discharge before a documented inclusive end.
        if day > through || status == "draft" || (closed && past_expiry) {
            continue;
        }
        let id = field(contract, "id")?;
        let linked = parties.remove(id).unwrap_or_default();
        let counterparty = register
            .identity(field(contract, "counterparty")?, "entity")
            .filter(|entity| ended.contains(entity));
        let reason = if closed {
            "Contract end timing unconfirmed at cutoff"
        } else if status == "disputed" {
            "Disputed contract in the checkout"
        } else if past_expiry {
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
                "Ended entity is the counterparty. Confirm contract status",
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
    for queue in [&mut work, &mut manual] {
        queue.sort_unstable_by(|a, b| {
            (&a.date, &a.id, &a.entity, a.reason).cmp(&(&b.date, &b.id, &b.entity, b.reason))
        });
    }
    Ok((work, manual))
}
