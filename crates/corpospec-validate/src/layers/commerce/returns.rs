//! One authorization reserves part of one shipment. Each physical receipt
//! stays on hold, at its own receiving bin, until this case disposes of it.
use super::{
    Check, Index, Record, calendar_day, check_quantity, divisor, integer, rows, same_money, stock,
    text, units,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Day<'a> = (&'a str, i128);
pub(super) fn day(event: &Value) -> Day<'_> {
    (text(&event["date"]), integer(&event["sequence"]))
}

#[derive(Default, Clone, Copy)]
pub(super) struct Amounts {
    pub received: i128,
    pub released: i128,
    pub written_off: i128,
}

impl Amounts {
    pub fn held(self) -> i128 {
        self.received - self.released - self.written_off
    }
}

// Combine postings only after validating their case-level bounds. Keep
// references into the source rather than copying the whole case per event.
pub(super) fn postings<'a>(
    records: &[Record<'a>],
    index: &Index<'a>,
    errors: &mut Vec<String>,
    mut trace: Option<&mut stock::Trace<'a>>,
) -> Vec<(Record<'a>, &'a Value)> {
    let mut postings: Vec<_> = records
        .iter()
        .filter(|r| r.slug == "stock-movement")
        .map(|r| (*r, r.value))
        .collect();
    if !records.iter().any(|r| r.slug == "customer-return") {
        return postings;
    }
    let prices: BTreeMap<_, _> = records
        .iter()
        .filter(|r| r.slug == "trade-order")
        .flat_map(|r| {
            rows(&r.value["lines"]).iter().map(move |line| {
                (
                    (text(&r.value["id"]), text(&line["line"])),
                    &index.get(&line["offer"])["unit_price"],
                )
            })
        })
        .collect();
    let mut proofs = BTreeSet::new();
    let mut capacity = BTreeMap::<_, (i128, i128)>::new();
    let mut event_budget = 200_000usize;
    for &record in records.iter().filter(|r| r.slug == "customer-return") {
        let v = record.value;
        let mut check = Check {
            path: record.path,
            errors,
        };
        let entity = index.entity(v);
        let shipment = index.get(&v["shipment"]);
        let shipment_id = index.id(&v["shipment"]);
        let execution = index.get(&shipment["execution"]);
        let order = index.get(&v["order"]);
        let item = index.get(&v["item"]);
        let order_id = index.id(&v["order"]);
        let price = prices.get(&(order_id, text(&execution["line"]))).copied();
        check.require(
            !entity.is_empty()
                && [shipment, execution, order, item, index.get(&v["location"])]
                    .into_iter()
                    .all(|d| index.entity(d) == entity)
                && shipment["kind"] == "ship"
                && execution["kind"] == "deliver"
                && index.same(&execution["order"], &v["order"])
                && index.same(&shipment["item"], &v["item"])
                && index.same(&execution["item"], &v["item"])
                && shipment["lot"] == v["lot"]
                && order["side"] == "sell"
                && order["status"] != "cancelled"
                && index.same(&order["party"], &v["customer"])
                && price.is_some(),
            "return must match the shipped lot, revision, sale and customer of this entity",
        );
        let opened = text(&v["opened_on"]);
        let closed = v["closed_on"].as_str();
        check.require(
            calendar_day(opened)
                && day(shipment).0 <= opened
                && closed.is_none_or(|d| calendar_day(d) && opened <= d),
            "open the return on or after shipment and close it no earlier than opening",
        );
        check.require(
            text(&v["reason"])
                .lines()
                .any(|line| stock::visible_label(line.trim())),
            "provide a visible reason for the return",
        );
        let responsible = |key: &Value, date: &str| {
            let person = index.get(key);
            index.slug(key) == "person"
                && active_person(person, date)
                && (person["employer"].is_null() || index.id(&person["employer"]) == entity)
        };
        check.require(
            responsible(&v["owner"], opened),
            "return owner must serve this entity at opening",
        );
        let mut unique = |key: &'a Value| {
            let reference = text(key);
            reference.strip_prefix("evidence/").is_some_and(|suffix| {
                suffix
                    .split('/')
                    .all(|segment| segment.trim() == segment && stock::visible_label(segment))
            }) && crate::refs::validate_path_ref_shape(reference).is_ok()
                && !reference.contains(':')
                && proofs.insert((entity, reference))
        };
        check.require(
            unique(&v["authorization"]),
            "use a unique evidence/ pointer for the return authorization",
        );
        let qty = &v["quantity"];
        let limit = units(qty);
        check_quantity(&mut check, qty, item);
        check.require(
            limit <= units(&shipment["quantity"]),
            "return authorization exceeds shipped quantity",
        );
        capacity.entry((shipment_id, opened)).or_default().0 += limit;
        if !v["claim"].is_null() {
            let claim = &v["claim"];
            let date = text(&claim["requested_on"]);
            check.require(
                calendar_day(date)
                    && date >= opened
                    && closed.is_none_or(|end| date <= end)
                    && unique(&claim["evidence"]),
                "a remedy request needs its own evidence/ pointer and date within this case",
            );
            check.require(
                valid_request(claim,price,qty),
                "only credit or refund requests carry a positive amount, bounded by the authorized goods at the sale price, currency and scale",
            );
        }
        let mut amounts = Amounts::default();
        let mut cutoff = amounts;
        let mut prior = day(shipment);
        let events = rows(&v["events"]);
        if events.len() > 4096 || events.len() > event_budget {
            check.require(
                false,
                "limit return postings to 4,096 per case and 200,000 per company",
            );
            return postings;
        }
        event_budget -= events.len();
        for event in events {
            let now = day(event);
            check.require(
                calendar_day(now.0)
                    && prior < now
                    && now.0 >= opened
                    && closed.is_none_or(|end| now.0 <= end),
                "order events after the shipment and within the return dates",
            );
            prior = now;
            check.require(
                responsible(&event["operator"], now.0),
                "return operator must serve this entity on the event date",
            );
            check.require(
                unique(&event["evidence"]),
                "use a unique evidence/ pointer for each return event",
            );
            check_quantity(&mut check, &event["quantity"], item);
            let qty = units(&event["quantity"]);
            match text(&event["kind"]) {
                "receive" => amounts.received += qty,
                "release" => amounts.released += qty,
                "write_off" => amounts.written_off += qty,
                _ => check.require(false, "unknown return action"),
            }
            check.require(
                amounts.received <= limit && amounts.held() >= 0,
                "receipt exceeds authorization or disposition exceeds this return's held units",
            );
            if trace.as_ref().is_some_and(|t| t.includes(now.0)) {
                cutoff = amounts;
            }
            postings.push((record, event));
        }
        if let Some(end) = closed {
            check.require(
                amounts.held() == 0,
                "resolve held goods before closing this return",
            );
            capacity.entry((shipment_id, end)).or_default().1 += limit - amounts.received;
        }
        if let Some(t) = trace.as_deref_mut() {
            t.case(index, v, cutoff);
        }
    }

    // Sort by shipment, then calendar date. Closed authorizations release
    // only their unreceived remainder, starting on the following day.
    let mut previous = None;
    let mut reserved = 0;
    for ((id, date), (opened, released)) in capacity {
        if previous != Some(id) {
            previous = Some(id);
            reserved = 0;
        }
        reserved += opened;
        if index
            .by_ref
            .get(id)
            .is_none_or(|r| reserved > units(&r.1["quantity"]))
        {
            errors.push(format!(
                "Layer 4: {id} return authorizations exceed shipped quantity on {date}"
            ));
        }
        reserved -= released;
    }
    postings
}

fn active_person(person: &Value, date: &str) -> bool {
    matches!(text(&person["status"]), "active" | "on_leave" | "departed")
        && (person["status"] != "departed" || !person["end_date"].is_null())
        && person["start_date"]
            .as_str()
            .is_some_and(|day| calendar_day(day) && day <= date)
        && person["end_date"]
            .as_str()
            .is_none_or(|day| calendar_day(day) && date <= day)
}

// Compare price coefficients directly. At the maximum exact coefficient,
// each cross product remains below 2^106, including fractional quantities.
fn valid_request(claim: &Value, price: Option<&Value>, qty: &Value) -> bool {
    let amount = &claim["amount"];
    match text(&claim["kind"]) {
        "credit" | "refund" => price.is_some_and(|price| {
            same_money(amount, price)
                && integer(&amount["minor"]) > 0
                && integer(&amount["minor"]) * divisor(qty)
                    <= integer(&price["minor"]) * integer(&qty["units"])
        }),
        "repair" | "replacement" => amount.is_null(),
        _ => false,
    }
}
