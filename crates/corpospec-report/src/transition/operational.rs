//! Project operational commitments from the same complete, validated checkout.
//! Only IDs, dates, quantities and fixed reasons enter the private queues.
use super::{Quantity, Register, Review, Snapshot};
use anyhow::{Context, Result};
use corpospec_types::customer_return::Remedy;
use corpospec_validate::layers::{sessions, stock, subscriptions, workforce_entry};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl Review {
    fn owned(
        id: &str,
        schema: &'static str,
        entity: &str,
        date: &str,
        reason: &'static str,
    ) -> Self {
        Self {
            id: id.into(),
            schema,
            entity: Some(entity.into()),
            date: date.into(),
            reason,
            quantity: None,
        }
    }

    fn quantity(mut self, value: String, unit: &str) -> Self {
        self.quantity = Some(Quantity {
            value,
            unit: unit.into(),
        });
        self
    }
}

fn text<'a>(v: &'a Value, field: &str) -> Result<&'a str> {
    v[field].as_str().context("Incomplete handoff record.")
}

pub(super) fn append<'a>(
    snapshot: &Snapshot,
    register: &Register<'a>,
    ended: &BTreeSet<&str>,
    through: &str,
    work: &mut Vec<Review>,
    parties: &mut BTreeMap<&'a str, BTreeSet<&'a str>>,
) -> Result<Vec<Review>> {
    let has = |slug| snapshot.documents.contains_key(slug);
    let mut manual = Vec::new();
    if has("subscription") {
        use subscriptions::State;
        // This is a point-in-time entitlement, not an invoice or usage test.
        // As with other work, neither effective nor source dates can exceed
        // the earlier cutoff, even for an advance notice of a future exit.
        for account in subscriptions::review(snapshot.records(), through, through, through)? {
            // A visible subscription identifies the billing entity even
            // when service has ended or belongs to an unselected company.
            let agreement = register
                .identity(&account.contract, "contract")
                .context("Missing subscription agreement.")?;
            let entity = register
                .identity(&account.entity, "entity")
                .context("Missing billing entity.")?;
            parties.entry(agreement).or_default().insert(entity);
            if !ended.contains(account.entity.as_str()) {
                continue;
            }
            let last = account
                .decisions
                .last()
                .context("Missing subscription decision.")?;
            let row = |reason| {
                Review::owned(
                    &account.id,
                    "subscription",
                    &account.entity,
                    &last.effective_on.0,
                    reason,
                )
            };
            match account.state {
                State::Active => {
                    let rate = account.rate.context("Missing active subscription terms.")?;
                    work.push(
                        row("Subscription access in force")
                            .quantity(rate.units.to_string(), "plan unit"),
                    );
                }
                State::Trial => work.push(row("Free trial access in force")),
                State::Paused => manual.push(row(
                    "Paused subscription. Verify remaining rights before expiry",
                )),
                State::Expired | State::Cancelled | State::Terminated => {}
            }
        }
    }
    if has("service-series") {
        for group in sessions::reconstruct(snapshot.records(), through, None)?.series {
            let count = group.totals.outstanding_visits;
            if count > 0 && ended.contains(group.entity.as_str()) {
                let doc = register
                    .lookup(&group.id, "service-series")
                    .context("Missing service series.")?;
                work.push(
                    Review::owned(
                        &group.id,
                        "service-series",
                        &group.entity,
                        text(doc, "booked_on")?,
                        "Booked visits without recorded delivery",
                    )
                    .quantity(count.to_string(), "visit"),
                );
            }
        }
    }
    if has("customer-return") {
        for case in stock::inventory(snapshot.records(), through)?.returns {
            if !ended.contains(case.entity.as_str()) {
                continue;
            }
            let row = |date: &str, reason| {
                Review::owned(&case.id, "customer-return", &case.entity, date, reason)
            };
            if case.closed_on.is_none() {
                let pending = case.authorized - case.received;
                let physical = |reason, amount| {
                    row(&case.opened_on, reason).quantity(crate::stock::decimal(amount), &case.unit)
                };
                if pending > 0 {
                    work.push(physical(
                        "Open return authorization awaiting receipt",
                        pending,
                    ));
                }
                if case.held > 0 {
                    work.push(physical("Returned stock awaiting disposition", case.held));
                }
                if pending == 0 && case.held == 0 {
                    work.push(row(
                        &case.opened_on,
                        "Return handling recorded without case closure",
                    ));
                }
            }
            if let Some(claim) = case.claim {
                let reason = match claim.kind {
                    Remedy::Credit => "Credit requested. Confirm outcome externally",
                    Remedy::Refund => "Refund requested. Confirm outcome externally",
                    Remedy::Replacement => "Replacement requested. Confirm outcome externally",
                    Remedy::Repair => "Repair requested. Confirm outcome externally",
                };
                manual.push(row(&claim.requested_on.0, reason));
            }
        }
    }
    assignments(snapshot, register, ended, through, work, &mut manual)?;
    Ok(manual)
}

fn assignments(
    snapshot: &Snapshot,
    register: &Register<'_>,
    ended: &BTreeSet<&str>,
    through: &str,
    work: &mut Vec<Review>,
    manual: &mut Vec<Review>,
) -> Result<()> {
    use workforce_entry::Readiness;
    let owner = |doc: &Value| {
        register
            .identity(text(doc, "entity")?, "entity")
            .context("Unknown employer or appointing entity.")
    };
    let mut linked_assignments = BTreeSet::new();
    if snapshot.documents.contains_key("employment-contract") {
        let (report, contracts) =
            workforce_entry::review_with_contracts(snapshot.records(), through, None)?;
        let mut linked_contracts = BTreeSet::new();
        for entry in report.entries {
            if !ended.contains(entry.entity.as_str()) {
                continue;
            }
            // Keep the entry's effective end even when an underlying
            // assignment has no end date. A contract can outlast that entry.
            linked_assignments.insert(entry.assignment);
            let reason = match entry.state {
                Readiness::Ended => continue,
                Readiness::Scheduled => "Signed appointment awaiting start",
                _ => "Current workforce appointment",
            };
            linked_contracts.insert(entry.contract);
            work.push(Review::owned(
                &entry.id,
                "workforce-entry",
                &entry.entity,
                &entry.signed_on.to_string(),
                reason,
            ));
        }
        for key in contracts.signed {
            if linked_contracts.contains(key) {
                continue;
            }
            let contract = register
                .lookup(key, "employment-contract")
                .context("Missing employment contract.")?;
            let entity = owner(contract)?;
            if ended.contains(entity) {
                work.push(Review::owned(
                    key,
                    "employment-contract",
                    entity,
                    text(contract, "signed_date")?,
                    "Signed employment contract without a current appointment",
                ));
            }
        }
        for key in contracts.unconfirmed_ends {
            let contract = register
                .lookup(key, "employment-contract")
                .context("Missing employment contract.")?;
            let entity = owner(contract)?;
            if ended.contains(entity) {
                manual.push(Review::owned(
                    key,
                    "employment-contract",
                    entity,
                    text(contract, "signed_date")?,
                    "Confirm the end of this contract. No signed successor by cutoff",
                ));
            }
        }
    }
    for slug in ["work-assignment", "delegation", "board"] {
        for doc in snapshot.documents.get(slug).into_iter().flatten() {
            let entity = owner(doc)?;
            if !ended.contains(entity) {
                continue;
            }
            let id = register
                .identity(text(doc, "id")?, slug)
                .context("Ambiguous appointment record.")?;
            if slug == "board" {
                if let Some((date, reason)) = board(doc, through)? {
                    manual.push(Review::owned(id, slug, entity, date, reason));
                }
                continue;
            }
            let start = text(doc, "effective_from")?;
            if start > through
                || doc["effective_through"]
                    .as_str()
                    .is_some_and(|d| d < through)
            {
                continue;
            }
            let reason = if slug == "delegation" {
                if doc["revoked_on"].as_str().is_some_and(|d| d <= through) {
                    continue;
                }
                "Delegation within its recorded term"
            } else {
                if linked_assignments.contains(id) {
                    continue;
                }
                "Work assignment within its recorded term"
            };
            work.push(Review::owned(id, slug, entity, start, reason));
        }
    }
    Ok(())
}

fn board<'a>(doc: &'a Value, through: &str) -> Result<Option<(&'a str, &'static str)>> {
    let snapshot = doc["as_of"].as_str();
    if snapshot.is_some_and(|date| date > through) {
        return Ok(None);
    }
    let mut latest = None;
    for member in doc["members"].as_array().into_iter().flatten() {
        let day = text(member, "appointed")?;
        if day > through {
            continue;
        }
        let end = member["term_end_date"].as_str();
        if end.is_some_and(|d| d < day) {
            return Ok(Some((
                snapshot.unwrap_or(day).max(day),
                "Board term ends before appointment. Correct the dates",
            )));
        }
        if end.is_none_or(|d| through <= d) {
            latest = latest.max(Some(day));
        }
    }
    Ok(latest.map(|day| match snapshot {
        Some(stamp) => (
            stamp.max(day),
            "Board term may still apply. Confirm current appointments externally",
        ),
        None => (
            day,
            "Confirm appointments externally from this undated board list",
        ),
    }))
}
