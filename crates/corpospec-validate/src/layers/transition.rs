//! Resolve a lifecycle history from registered paths. Verify the raw record
//! before normalising IDs, including the legacy file-name aliases.
use super::{demand, foundation::Record};
use crate::{integrity, schemas::schema_for_path};
use corpospec_types::entity_lifecycle::{
    self, EntityLifecycleEvent as Event, LifecycleEvent, Timeline,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Register<'a> {
    names: BTreeMap<&'a str, Option<Record<'a>>>,
    events: BTreeMap<&'a str, Vec<Event>>,
}

fn id(v: &Value) -> Result<&str, &'static str> {
    v["id"]
        .as_str()
        .filter(|s| {
            !s.is_empty() && s.len() <= 1024 && !s.contains(':') && super::stock::visible_label(s)
        })
        .ok_or("missing or unsupported record ID")
}

impl<'a> Register<'a> {
    /// Full registered paths (including extension) and schema-validated
    /// payloads. Validate all company references separately.
    pub fn from_documents(
        documents: impl IntoIterator<Item = (&'a str, &'a Value)>,
    ) -> Result<Self, String> {
        let rows: Vec<_> = documents
            .into_iter()
            .filter_map(|(path, value)| {
                Some(Record {
                    path,
                    value,
                    slug: schema_for_path(path)?,
                })
            })
            .collect();
        Self::build(&rows)
    }

    fn build(rows: &[Record<'a>]) -> Result<Self, String> {
        let mut register = Self {
            names: demand::index(rows),
            events: BTreeMap::new(),
        };
        for r in rows.iter().filter(|r| r.slug == "entity-lifecycle") {
            let (entity, event) = register
                .normalise(r.value)
                .map_err(|why| format!("{} {why}", r.path))?;
            register.events.entry(entity).or_default().push(event);
        }
        for (entity, events) in &register.events {
            entity_lifecycle::latest(events)
                .map_err(|why| format!("Lifecycle for {entity} {why}"))?;
        }
        Ok(register)
    }

    /// Resolve a unique local identity by file stem or declared ID.
    pub fn lookup(&self, key: &str, slug: &str) -> Option<&'a Value> {
        self.names
            .get(key)
            .copied()
            .flatten()
            .filter(|r| r.slug == slug && !key.contains(':'))
            .map(|r| r.value)
    }

    pub fn identity(&self, key: &str, slug: &str) -> Option<&'a str> {
        let target = self.lookup(key, slug)?;
        let canonical = id(target).ok()?;
        self.lookup(canonical, slug)
            .filter(|v| std::ptr::eq(*v, target))
            .map(|_| canonical)
    }

    fn normalise(&self, v: &Value) -> Result<(&'a str, Event), &'static str> {
        if !integrity::matches(v) {
            return Err(
                "content_hash disagrees with the lifecycle payload. Review the change and compare with corpospec content-hash",
            );
        }
        let mut event = Event::deserialize(v).map_err(|_| "invalid lifecycle event")?;
        if self.identity(id(v)?, "entity-lifecycle").is_none() {
            return Err("ambiguous lifecycle event identifier");
        }
        let owner = self
            .identity(&event.entity.0, "entity")
            .ok_or("expected an unambiguous local entity")?;
        event.entity.0 = owner.to_owned();
        if let Some(target) = &mut event.corrects {
            target.0 = self
                .identity(&target.0, "entity-lifecycle")
                .ok_or("corrects must identify a local lifecycle event")?
                .to_owned();
        }
        if let Some(party) = &mut event.counterparty {
            let other = if matches!(
                event.event,
                LifecycleEvent::MergerInto | LifecycleEvent::MergerOf
            ) {
                self.identity(&party.0, "entity")
            } else {
                self.identity(&party.0, "entity")
                    .or_else(|| self.identity(&party.0, "person"))
            };
            party.0 = other.ok_or("invalid lifecycle counterparty")?.to_owned();
        }
        Ok((owner, event))
    }

    pub fn replay(
        &self,
        entity: &str,
        as_of: &str,
        known_on: &str,
    ) -> Result<Timeline, &'static str> {
        let owner = self
            .identity(entity, "entity")
            .ok_or("unknown or ambiguous entity")?;
        entity_lifecycle::replay(
            self.events.get(owner).map_or(&[], Vec::as_slice),
            as_of,
            known_on,
        )
    }

    /// Only establish the timing of a declared full payment. The caller
    /// validates the company's payment allocations separately. Do not infer
    /// timing for unlinked payments, FX, signed credits or unexplained differences.
    pub fn dated_payment(&self, invoice: &Value, through: &str) -> bool {
        if invoice["status"] != "paid" {
            return false;
        }
        const SCALE: i128 = 1_000_000_000;
        let amount = |n: &Value| super::commerce::decimal(n, SCALE);
        let Some(gross) = amount(&invoice["total_gross"]).filter(|n| *n > 0) else {
            return false;
        };
        if amount(&invoice["total_net"]).is_none_or(|n| n < 0) {
            return false;
        }
        let Some(rows) = invoice["payments"].as_array() else {
            return false;
        };
        let mut seen = std::collections::BTreeSet::new();
        let paid = rows.iter().try_fold(0i128, |sum, row| {
            let key = row["bank_transaction"].as_str()?;
            let bank = self.lookup(key, "bank-transaction")?;
            // A whole deposit is not evidence for every invoice in its memo.
            // A shared entry needs a separate allocation review.
            let [reference] = bank["reconciled_to"].as_array()?.as_slice() else {
                return None;
            };
            let target = reference.as_str()?;
            let issued = self
                .lookup(target, "invoice-issued")
                .is_some_and(|v| std::ptr::eq(v, invoice));
            if !issued
                && !self
                    .lookup(target, "invoice-received")
                    .is_some_and(|v| std::ptr::eq(v, invoice))
            {
                return None;
            }
            if !bank["counterparty"].is_null() {
                let party = if issued { "customer" } else { "vendor" };
                let expected = self.identity(invoice[party].as_str()?, party)?;
                if self.identity(bank["counterparty"].as_str()?, party)? != expected {
                    return None;
                }
            }
            let applied = amount(&row["amount"]).filter(|n| *n > 0)?;
            let movement = if issued {
                applied
            } else {
                applied.checked_neg()?
            };
            if amount(&bank["amount"])? != movement
                || !seen.insert(id(bank).ok()?)
                || bank["currency"] != invoice["currency"]
                || (!row["fx_rate"].is_null() && amount(&row["fx_rate"]) != Some(SCALE))
                || bank["reconciliation_status"] != "reconciled"
                || bank["value_date"].as_str()? > through
                || bank["booking_date"].as_str()? > through
            {
                return None;
            }
            // Both payable and receivable applications express positive
            // amounts. A negative bank movement is normal for a payable.
            sum.checked_add(applied)
        });
        !rows.is_empty() && paid == Some(gross)
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if records.iter().any(|r| r.slug == "entity-lifecycle")
        && let Err(why) = Register::build(records)
    {
        errors.push(format!("Layer 4: {why}."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(mut v: Value) -> Value {
        v["content_hash"] = json!(integrity::content_hash(&v).unwrap());
        v
    }

    #[test]
    fn signed_refunds_cannot_establish_ordinary_payment_timing() {
        let dated = |net: i64, gross: i64, first: i64, second: i64| {
            let invoice = json!({
                "id":"financials/subledger/invoices-issued/customer", "currency":"USD",
                "status":"paid", "total_net":net, "total_gross":gross, "payments":[
                    {"bank_transaction":"financials/subledger/bank-transactions/first","amount":first},
                    {"bank_transaction":"financials/subledger/bank-transactions/second","amount":second}
                ]
            });
            let bank = |name, amount| {
                json!({
                    "id":format!("financials/subledger/bank-transactions/{name}"),
                    "booking_date":"2026-03-30","value_date":"2026-03-31",
                    "currency":"USD", "amount":amount, "reconciliation_status":"reconciled",
                    "reconciled_to":["financials/subledger/invoices-issued/customer"]
                })
            };
            let rows = [
                (
                    "financials/subledger/invoices-issued/customer.yaml",
                    invoice,
                ),
                (
                    "financials/subledger/bank-transactions/first.yaml",
                    bank("first", first),
                ),
                (
                    "financials/subledger/bank-transactions/second.yaml",
                    bank("second", second),
                ),
            ];
            let register = Register::from_documents(rows.iter().map(|(p, v)| (*p, v))).unwrap();
            register.dated_payment(&rows[0].1, "2026-03-31")
        };
        assert!(dated(96, 100, 25, 75));
        assert!(!dated(-96, -100, -25, -75));
        assert!(!dated(-96, 100, 25, 75));
        assert!(!dated(96, 100, 125, -25));
        assert!(!dated(0, 0, 25, -25));
    }

    #[test]
    fn aliases_are_resolved_after_hash_verification_and_before_correction_replay() {
        let rows = [
            ("entity/company.yaml", json!({"id":"entity/west"})),
            ("entity/company-east.yaml", json!({"id":"entity/east"})),
            (
                "entity/lifecycle/entry.yaml",
                event(
                    json!({"id":"entity/lifecycle/west","entity":"entity/company",
                "event":"registry_entry","effective_date":"2025-01-03","recorded_date":"2025-01-04"}),
                ),
            ),
            (
                "entity/lifecycle/edit.yaml",
                event(
                    json!({"id":"entity/lifecycle/revision","entity":"entity/west",
                "event":"registry_entry","effective_date":"2025-01-01","recorded_date":"2025-03-04",
                "corrects":"entity/lifecycle/entry"}),
                ),
            ),
        ];
        let records = |rows: &[(&str, Value)]| {
            Register::from_documents(rows.iter().map(|(p, v)| (*p, v))).is_ok()
        };
        let register = Register::from_documents(rows.iter().map(|(p, v)| (*p, v))).unwrap();
        let corrected = register
            .replay("entity/company", "2025-01-01", "2025-03-04")
            .unwrap();
        assert!(corrected.anchored);
        assert_eq!(
            corrected.events[0].corrects.as_deref(),
            Some("entity/lifecycle/west")
        );
        assert!(
            register
                .replay("entity/east", "2026-01-01", "2026-01-01")
                .unwrap()
                .events
                .is_empty()
        );
        for (field, bad) in [
            ("entity", "entity/company-east"),
            ("counterparty", "entity/company"),
            ("recorded_date", "2025-01-03"),
            ("corrects", "entity/lifecycle/edit"),
        ] {
            let mut changed = rows.clone();
            changed[3].1[field] = json!(bad);
            changed[3].1 = event(changed[3].1.take());
            assert!(!records(&changed), "{field}");
        }
        let mut tampered = rows.clone();
        tampered[3].1["entity"] = json!("entity/company");
        assert!(!records(&tampered));
        let mut ambiguous = rows.to_vec();
        ambiguous.push(("entity/company-other.yaml", json!({"id":"entity/company"})));
        assert!(!records(&ambiguous));
        ambiguous.reverse();
        assert!(!records(&ambiguous));
    }
}
