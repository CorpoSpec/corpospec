//! Resolve a lifecycle history from registered paths. Verify the raw record
//! before normalising IDs, including the legacy file-name aliases.
use super::{demand, foundation::Record};
use crate::{integrity, schemas::schema_for_path};
use corpospec_types::entity_lifecycle::{
    self, EntityLifecycleEvent as Event, LifecycleEvent, Timeline,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct Register<'a> {
    documents: Vec<Record<'a>>,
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
        Self::build(rows)
    }

    fn build(rows: Vec<Record<'a>>) -> Result<Self, String> {
        let mut register = Self {
            names: demand::index(&rows),
            documents: rows,
            events: BTreeMap::new(),
        };
        for r in register
            .documents
            .iter()
            .filter(|r| r.slug == "entity-lifecycle")
        {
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

    /// Reconcile all visible invoice applications once, before selecting an
    /// entity. The input must be the full validated company snapshot. Only
    /// individually matched, party-attributed cash covering positive gross
    /// qualifies. This returns private canonical invoice IDs, never bank IDs.
    pub fn dated_payments(&self, through: &str) -> Result<BTreeSet<&'a str>, &'static str> {
        let mut matched = super::collections::individual_payments(&self.documents, through)?;
        matched.retain(|key| {
            let Some(record) = self.names.get(key).copied().flatten() else {
                return false;
            };
            let v = record.value;
            v["status"] == "paid"
                && super::commerce::decimal(&v["total_net"], 1_000_000_000).is_some_and(|n| n >= 0)
                && self.identity(key, record.slug) == Some(*key)
        });
        Ok(matched)
    }

    /// Check one invoice in the supplied snapshot. For a batch, call
    /// `dated_payments` once. Missing or invalid collections evidence
    /// cannot establish a full payment at the cutoff.
    pub fn dated_payment(&self, invoice: &Value, through: &str) -> bool {
        let Ok(key) = id(invoice) else {
            return false;
        };
        self.names.get(key).copied().flatten().is_some_and(|r| {
            std::ptr::eq(r.value, invoice)
                && self
                    .dated_payments(through)
                    .is_ok_and(|set| set.contains(key))
        })
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    if records.iter().any(|r| r.slug == "entity-lifecycle")
        && let Err(why) = Register::build(records.to_vec())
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
                "entity":"entity/company", "customer":"commercial/customers/one",
                "invoice_number":"A", "issued_at":"2026-03-01", "due_at":"2026-03-31",
                "lines":[{"quantity":1,"unit_price":net,"total_net":net,
                          "vat_rate":4,"vat_amount":gross-net}],
                "status":"paid", "total_net":net, "total_vat":gross-net,
                "total_gross":gross, "payments":[
                    {"bank_transaction":"financials/subledger/bank-transactions/first","amount":first},
                    {"bank_transaction":"financials/subledger/bank-transactions/second","amount":second}
                ]
            });
            let bank = |name, amount| {
                json!({
                    "id":format!("financials/subledger/bank-transactions/{name}"),
                    "booking_date":"2026-03-30","value_date":"2026-03-31",
                    "currency":"USD", "amount":amount, "reconciliation_status":"reconciled",
                    "account_key":"one","bank_account":"financials/bank-accounts",
                    "counterparty":"commercial/customers/one",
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
                ("manifest.yaml", json!({})),
                ("entity/company.yaml", json!({"id":"entity/west"})),
                (
                    "commercial/customers/one.yaml",
                    json!({"id":"commercial/customers/one"}),
                ),
                (
                    "financials/bank-accounts.yaml",
                    json!({"id":"financials/bank-accounts","entity":"entity/west"}),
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
