//! Cross-record checks for the commitments, inventory and observations in COMMERCE.md.
pub mod collections;
mod credits;
mod payments;
mod returns;
pub mod stock;

use super::foundation::Record;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const NANO: i128 = 1_000_000_000;

/// A credit can carry ordinary issued status and include positive lines.
/// Zero faces are permitted (discounts or free places). Only compare signs.
pub(super) fn issued_non_credit(invoice: &Value) -> bool {
    matches!(
        invoice["status"].as_str(),
        Some("issued" | "partially_paid" | "paid" | "overdue" | "written_off")
    ) && ["total_net", "total_gross"]
        .into_iter()
        .all(|field| invoice[field].as_f64().is_some_and(|n| n >= 0.0))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn rows(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn integer(value: &Value) -> i128 {
    i128::from(value.as_i64().unwrap_or_default())
}

pub(super) fn divisor(value: &Value) -> i128 {
    // Invalid scales fail the shared checks. Never exponentiate an unchecked scale.
    10_i128.pow(integer(&value["scale"]).clamp(0, 9) as u32)
}

fn units(value: &Value) -> i128 {
    integer(&value["units"]) * (NANO / divisor(value))
}

// Whole + fractional parts keep all representable products exact. Even if both
// inputs fit in the interoperable range a scaled product might not fit i128.
fn material_needed(started: i128, component: &Value) -> Option<i128> {
    let numerator = integer(&component["units"]);
    let denominator = divisor(component);
    let fraction = (started % denominator) * numerator;
    if fraction % denominator != 0 {
        return None;
    }
    (started / denominator)
        .checked_mul(numerator)?
        .checked_add(fraction / denominator)
}

// Legacy invoice lines use decimal JSON numbers. Compare at the declared scale,
// rejecting amounts that would require rounding, including sub-minor differences.
pub(super) fn decimal(value: &Value, factor: i128) -> Option<i128> {
    let raw = value.as_number()?.to_string();
    let (mantissa, exponent) = if let Some((mantissa, exp)) = raw.split_once(['e', 'E']) {
        (mantissa, exp.parse::<i32>().ok()?)
    } else {
        (raw.as_str(), 0)
    };
    let digits = mantissa
        .split_once('.')
        .map_or(0, |(_, tail)| tail.len() as i32);
    let shift = exponent.checked_sub(digits)?;
    let amount = mantissa
        .replace('.', "")
        .parse::<i128>()
        .ok()?
        .checked_mul(factor)?;
    let multiplier = 10_i128.checked_pow(shift.unsigned_abs())?;
    if shift >= 0 {
        amount.checked_mul(multiplier)
    } else if amount % multiplier == 0 {
        Some(amount / multiplier)
    } else {
        None
    }
}

struct Index<'a> {
    by_ref: BTreeMap<&'a str, (&'a str, &'a Value)>,
    ambiguous: BTreeSet<&'a str>,
}

impl<'a> Index<'a> {
    fn new(records: &[Record<'a>]) -> Self {
        let mut by_ref = BTreeMap::new();
        let mut ambiguous = BTreeSet::new();
        for r in records {
            if let Some(path) = r.path.strip_suffix(".yaml") {
                by_ref.insert(path, (r.slug, r.value));
            }
        }
        for r in records {
            if let Some(id) = r.value["id"].as_str() {
                let previous = by_ref.insert(id, (r.slug, r.value));
                if previous.is_some() && r.path.strip_suffix(".yaml") != Some(id) {
                    ambiguous.insert(id);
                }
            }
        }
        Self { by_ref, ambiguous }
    }
    fn get(&self, key: &Value) -> &'a Value {
        self.by_ref.get(text(key)).map_or(&Value::Null, |v| v.1)
    }
    fn slug(&self, key: &Value) -> &'a str {
        self.by_ref.get(text(key)).map_or("", |v| v.0)
    }
    fn id(&self, key: &'a Value) -> &'a str {
        self.get(key)["id"].as_str().unwrap_or_else(|| text(key))
    }
    fn same(&self, a: &'a Value, b: &'a Value) -> bool {
        self.id(a) == self.id(b)
    }
    fn entity(&self, v: &'a Value) -> &'a str {
        self.id(v.get("entity").unwrap_or(&v["entity_id"]))
    }
}

fn active(v: &Value, from: &str, to: &str, day: &str) -> bool {
    text(&v[from]) <= day && v[to].as_str().is_none_or(|until| day <= until)
}

struct Check<'a, 'e> {
    path: &'a str,
    errors: &'e mut Vec<String>,
}

impl Check<'_, '_> {
    fn require(&mut self, ok: bool, message: &str) {
        if !ok {
            self.errors
                .push(format!("Layer 4: {}: {message}", self.path));
        }
    }
}

// Iterative removal avoids stack growth even with extremely deep nesting.
#[derive(Default)]
struct Graph<'a>(BTreeMap<&'a str, Vec<&'a str>>);
impl<'a> Graph<'a> {
    fn edge(&mut self, a: &'a str, b: &'a str) {
        self.0.entry(a).or_default().push(b);
    }
    fn check(self, errors: &mut Vec<String>) {
        let mut incoming = BTreeMap::new();
        for (&a, children) in &self.0 {
            incoming.entry(a).or_insert(0usize);
            for &b in children {
                *incoming.entry(b).or_default() += 1;
            }
        }
        let mut free: Vec<_> = incoming
            .iter()
            .filter_map(|(&a, &n)| (n == 0).then_some(a))
            .collect();
        while let Some(a) = free.pop() {
            if let Some(children) = self.0.get(a) {
                for &b in children {
                    if let Some(n) = incoming.get_mut(b) {
                        *n -= 1;
                        if *n == 0 {
                            free.push(b);
                        }
                    }
                }
            }
        }
        if let Some((node, _)) = incoming.iter().find(|(_, n)| **n != 0) {
            errors.push(format!(
                "Layer 4: location or material dependency cycle affecting {node}"
            ));
        }
    }
}

fn stocked(v: &Value) -> bool {
    matches!(text(&v["kind"]), "material" | "good")
}

fn check_quantity(check: &mut Check<'_, '_>, quantity: &Value, item: &Value) {
    check.require(
        units(quantity) > 0 && quantity["unit"] == item["unit"],
        "positive quantity in the item's unit required",
    );
}

// A shipment or receipt can cite a bill on its posting, its execution or
// both. Follow each explicit invoice link back to the same order.
fn check_invoice_evidence<'a>(
    proof: &'a Value,
    order: &'a Value,
    sale: bool,
    index: &Index<'a>,
    check: &mut Check<'_, '_>,
) {
    let kind = index.slug(proof);
    if matches!(kind, "invoice-issued" | "invoice-received") {
        let (expected, party) = if sale {
            ("invoice-issued", "customer")
        } else {
            ("invoice-received", "vendor")
        };
        check.require(
            kind == expected
                && index.same(&index.get(proof)[party], &order["party"])
                && !order["invoice"].is_null()
                && index.same(proof, &order["invoice"]),
            "execution invoice disagrees with order or party",
        );
    }
}

// A one-off offer quotes one price for every permitted quantity. A bracket
// can prove that price only when no other rate or base charge can apply.
// Recurring subscriptions have their own billing period and remain separate.
fn one_off_price_matches(plan: &Value, offer: &Value) -> bool {
    if rows(&plan["usage_limits"])
        .iter()
        .any(|limit| !limit["overage_price_per_unit"].is_null())
    {
        return false;
    }
    let price = &offer["unit_price"];
    let base = &plan["base_price_per_period"];
    let bracket = rows(&plan["brackets"]);
    let rate = match (text(&plan["pricing_dimension"]), bracket) {
        ("tiered" | "custom", _) => return false,
        ("usage" | "volume", [only]) => {
            let Some(start) = decimal(&only["from_units"], NANO) else {
                return false;
            };
            if decimal(base, 1) != Some(0)
                || !only["to_units"].is_null()
                || start < 0
                || start > units(&offer["minimum"])
                || (plan["pricing_dimension"] == "usage" && start != NANO)
            {
                return false;
            }
            &only["unit_price"]
        }
        ("volume", _) => return false,
        ("flat" | "usage" | "per_seat", []) => base,
        _ => return false,
    };
    decimal(rate, divisor(price)) == Some(integer(&price["minor"]))
}

type MovementKey<'a> = (&'a str, &'a str, &'a str);
type LineKey<'a> = (&'a str, &'a str);

#[derive(Default)]
struct Ledger<'a> {
    stock: BTreeMap<MovementKey<'a>, i128>,
    fulfilment: BTreeMap<LineKey<'a>, i128>,
}

impl<'a> Ledger<'a> {
    fn movements(
        &mut self,
        records: &[Record<'a>],
        index: &Index<'a>,
        errors: &mut Vec<String>,
        mut trace: Option<&mut stock::Trace<'a>>,
    ) {
        let mut events = returns::postings(records, index, errors, trace.as_deref_mut());
        let order = |root: &'a Value, event: &'a Value| {
            (
                index.entity(root),
                text(&event["date"]),
                integer(&event["sequence"]),
            )
        };
        events.sort_by_key(|(r, event)| order(r.value, event));
        let mut previous = None;
        let mut balances = BTreeMap::new();
        let mut active_lots = BTreeSet::new();
        let mut openings = BTreeSet::new();
        let mut produced = BTreeSet::new();
        for (r, event) in events {
            let v = r.value;
            let mut check = Check {
                errors,
                path: r.path,
            };
            let key = order(v, event);
            check.require(
                previous != Some(key),
                "duplicate movement sequence for entity and day",
            );
            previous = Some(key);
            if r.slug == "customer-return" {
                let position = (
                    key.0,
                    index.id(&v["item"]),
                    text(&v["lot"]),
                    index.id(&v["location"]),
                );
                let qty = units(&event["quantity"]);
                let (delta, hold) = match text(&event["kind"]) {
                    "receive" => (qty, qty),
                    "release" => (0, -qty),
                    "write_off" => (-qty, -qty),
                    _ => continue,
                };
                let (balance, held) = balances.entry(position).or_insert((0i128, 0i128));
                *balance += delta;
                *held += hold;
                check.require(
                    *held >= 0 && *held <= *balance,
                    "return hold exceeds physical stock",
                );
                if let Some(t) = trace.as_deref_mut() {
                    t.post(position, v, event, delta, *balance, *held);
                }
                continue;
            }
            let kind = text(&v["kind"]);
            let item = index.get(&v["item"]);
            let id = index.id(&v["item"]);
            check.require(stocked(item), "stock movement requires a stocked item");
            check.require(
                key.1 >= text(&item["effective_from"]),
                "movement precedes item revision",
            );
            check_quantity(&mut check, &v["quantity"], item);
            let qty = units(&v["quantity"]);
            let lot = text(&v["lot"]);
            check.require(
                stock::visible_label(lot) && stock::visible_label(text(&v["quantity"]["unit"])),
                "use a visible lot identifier and unit without control characters",
            );
            let from = index.id(&v["from"]);
            let to = index.id(&v["to"]);
            if kind == "opening" {
                check.require(openings.insert((id, lot,to)) && !active_lots.contains(&(id,lot)),
                      "opening stock must be unique per location and precede other movements for this lot");
            } else {
                active_lots.insert((id, lot));
            }
            let direction = match kind {
                "opening" | "receive" | "produce" => from.is_empty() && !to.is_empty(),
                "ship" | "consume" | "write_off" => !from.is_empty() && to.is_empty(),
                "transfer" => !from.is_empty() && !to.is_empty() && from != to,
                _ => false,
            };
            check.require(direction, "invalid stock movement endpoints");
            for (location, delta) in [(from, -qty), (to, qty)] {
                if location.is_empty() {
                    continue;
                }
                let position = (key.0, id, lot, location);
                let (balance, held) = balances.entry(position).or_insert((0i128, 0i128));
                *balance += delta;
                if delta < 0 {
                    check.require(*balance >= 0, "negative lot stock at source location");
                    check.require(
                        *held == 0 || *balance >= *held,
                        "cannot use stock held for return inspection",
                    );
                }
                if let Some(trace) = trace.as_deref_mut() {
                    trace.post(position, v, event, delta, *balance, *held);
                }
            }
            if matches!(kind, "opening" | "transfer" | "write_off") {
                check.require(
                    v["execution"].is_null(),
                    "unexpected execution for standalone movement",
                );
                check.require(
                    kind != "write_off" || !v["evidence"].is_null(),
                    "write-off requires evidence",
                );
                continue;
            }
            let execution = index.id(&v["execution"]);
            if kind == "produce" {
                produced.insert(execution);
            } else if kind == "consume" {
                check.require(
                    !produced.contains(execution),
                    "all materials must be consumed before output is released",
                );
            }
            let exec = index.get(&v["execution"]);
            if matches!(kind, "ship" | "receive") {
                check_invoice_evidence(
                    &v["evidence"],
                    index.get(&exec["order"]),
                    kind == "ship",
                    index,
                    &mut check,
                );
            }
            let location = index.id(&exec["location"]);
            let expected = match kind {
                "consume" | "produce" => "manufacture",
                "ship" => "deliver",
                "receive" => "receive",
                _ => "",
            };
            let date = text(&v["date"]);
            let valid_date = if kind == "consume" {
                text(&exec["started_on"]) <= date && date <= text(&exec["completed_on"])
            } else {
                date == text(&exec["completed_on"])
            };
            check.require(
                exec["kind"] == expected
                    && valid_date
                    && location == if from.is_empty() { to } else { from }
                    && (kind == "consume" || id == index.id(&exec["item"])),
                "stock movement disagrees with execution kind, item, location or date",
            );
            *self
                .stock
                .entry((index.id(&v["execution"]), kind, id))
                .or_default() += qty;
        }
    }

    fn execution(&mut self, v: &'a Value, index: &Index<'a>, check: &mut Check<'_, '_>) {
        let kind = text(&v["kind"]);
        let item = index.get(&v["item"]);
        let id = text(&v["id"]);
        let start = text(&v["started_on"]);
        let end = text(&v["completed_on"]);
        check.require(
            start <= end && !item.is_null() && start >= text(&item["effective_from"]),
            "invalid execution interval or item",
        );
        if !v["procedure"].is_null() {
            let sop = index.get(&v["procedure"]);
            check.require(
                sop["status"] != "draft" && text(&sop["effective_from"]) <= start,
                "procedure is a draft or not yet effective",
            );
        }
        let accepted = units(&v["accepted"]);
        let recovered = units(&v["recovered"]);
        let rejected = units(&v["rejected"]);
        if kind == "manufacture" && accepted == 0 && rejected > 0 {
            check.require(
                v["accepted"]["unit"] == item["unit"],
                "accepted quantity must use the item unit",
            );
        } else {
            check_quantity(check, &v["accepted"], item);
        }
        for q in [&v["recovered"], &v["rejected"]] {
            if !q.is_null() {
                check_quantity(check, q, item);
            }
        }
        check.require(
            recovered <= accepted,
            "rework cannot exceed accepted output",
        );
        let movement = match kind {
            "manufacture" => {
                check.require(
                    item["kind"] == "good"
                        && v["order"].is_null()
                        && v["line"].is_null()
                        && active(item, "effective_from", "effective_to", start),
                    "invalid manufacturing item or order reference",
                );
                for component in rows(&item["components"]) {
                    let needed = material_needed(accepted + rejected, &component["quantity"]);
                    let consumed =
                        self.stock
                            .remove(&(id, "consume", index.id(&component["item"])));
                    check.require(
                        needed.is_some() && needed == consumed,
                        "material consumption must equal the bill of materials times started units",
                    );
                }
                "produce"
            }
            _ => {
                let order = index.get(&v["order"]);
                let line = text(&v["line"]);
                let sale = kind == "deliver";
                for proof in rows(&v["evidence"]) {
                    check_invoice_evidence(proof, order, sale, index, check);
                }
                check.require(
                    v["recovered"].is_null() && v["rejected"].is_null(),
                    "only manufacture may declare rework and rejected units",
                );
                check.require(
                    order["side"] == if sale { "sell" } else { "buy" }
                        && start >= text(&order["ordered_on"])
                        && rows(&order["lines"]).iter().any(|l| {
                            l["line"] == line
                                && index.same(&index.get(&l["offer"])["item"], &v["item"])
                        }),
                    "execution must follow a matching order line and item",
                );
                *self
                    .fulfilment
                    .entry((index.id(&v["order"]), line))
                    .or_default() += accepted;
                if sale { "ship" } else { "receive" }
            }
        };
        if stocked(item) && accepted > 0 {
            check.require(
                self.stock.remove(&(id, movement, index.id(&v["item"]))) == Some(accepted),
                "stock movements must match accepted execution quantity",
            );
        }
    }
}

fn same_money(a: &Value, b: &Value) -> bool {
    a["currency"] == b["currency"] && a["scale"] == b["scale"]
}

// The invoice may record tax or payments at a finer scale than the order
// price. Compare stated amounts exactly, without prescribing tax rounding.
fn sum_amounts(lines: &Value, field: &str) -> Option<i128> {
    rows(lines).iter().try_fold(0_i128, |total, line| {
        total.checked_add(decimal(&line[field], NANO)?)
    })
}

fn check_invoice_lines(inv: &Value, check: &mut Check<'_, '_>) {
    let net = decimal(&inv["total_net"], NANO);
    check.require(
        net.is_some() && net == sum_amounts(&inv["lines"], "total_net"),
        "invoice subtotal must equal the sum of line net amounts",
    );
    for line in rows(&inv["lines"]) {
        check.require(
            line["vat_rate"].as_f64().is_some_and(|rate| {
                rate > 0.0 || (rate == 0.0 && decimal(&line["vat_amount"], NANO) == Some(0))
            }),
            "a zero VAT rate cannot produce tax and the rate cannot be negative",
        );
        let product = decimal(&line["quantity"], NANO)
            .zip(decimal(&line["unit_price"], NANO))
            .and_then(|(qty, price)| qty.checked_mul(price));
        let stated = decimal(&line["total_net"], NANO).and_then(|n| n.checked_mul(NANO));
        check.require(
            product.is_some() && product == stated,
            "invoice line net must equal its exact quantity times unit price",
        );
    }
    let vat = sum_amounts(&inv["lines"], "vat_amount");
    let gross = decimal(&inv["total_gross"], NANO);
    check.require(
        gross.is_some()
            && vat == decimal(&inv["total_vat"], NANO)
            && net.zip(vat).and_then(|(n, t)| n.checked_add(t)) == gross,
        "invoice VAT must equal line tax and gross must equal net plus VAT",
    );
}

fn check_invoice_totals(inv: &Value, check: &mut Check<'_, '_>) {
    check_invoice_lines(inv, check);
    let applied = sum_amounts(&inv["payments"], "amount");
    let payable = invoice_due(inv);
    check.require(
        applied
            .zip(payable)
            .is_some_and(|(paid, due)| match text(&inv["status"]) {
                "paid" => paid == due,
                "partially_paid" => paid > 0 && paid < due,
                "overdue" => paid < due,
                _ => paid <= due,
            }),
        "invoice payment applications must agree with its status and payable amount",
    );
}

fn invoice_due(inv: &Value) -> Option<i128> {
    net_of_withholding(inv, decimal(&inv["total_gross"], NANO)?)
}

fn net_of_withholding(inv: &Value, gross: i128) -> Option<i128> {
    if inv["withholding_tax"].is_null() {
        return Some(gross);
    }
    let tax = &inv["withholding_tax"];
    let rate = decimal(&tax["rate_pct"], NANO).filter(|n| (0..=100 * NANO).contains(n))?;
    let withheld = decimal(&tax["amount"], NANO)
        .filter(|n| *n >= 0 && *n <= gross && (rate > 0 || *n == 0))?;
    gross.checked_sub(withheld)
}

fn check_order<'a>(
    v: &'a Value,
    index: &Index<'a>,
    ledger: &Ledger<'a>,
    check: &mut Check<'_, '_>,
) {
    let sale = v["side"] == "sell";
    let day = text(&v["ordered_on"]);
    let net = &v["net"];
    check.require(day <= text(&v["due_on"]), "order due before it was placed");
    check.require(
        index.slug(&v["party"]) == if sale { "customer" } else { "vendor" },
        "wrong counterparty for order direction",
    );
    let inv = index.get(&v["invoice"]);
    let has_invoice = !v["invoice"].is_null();
    let lines = rows(&v["lines"]);
    if has_invoice {
        check_invoice_totals(inv, check);
        // A supplier invoice can reach the buyer after its due date.
        check.require(
            !sale || text(&inv["issued_at"]) <= text(&inv["due_at"]),
            "linked invoice due before issue",
        );
        let party = if sale { "customer" } else { "vendor" };
        let date = if sale { "issued_at" } else { "received_at" };
        check.require(
            v["status"] != "cancelled"
                && !matches!(text(&inv["status"]), "draft" | "credit_noted")
                && index.same(&v["party"], &inv[party])
                && day <= text(&inv[date])
                && inv["currency"] == net["currency"]
                && decimal(&inv["total_net"], divisor(net)) == Some(integer(&net["minor"]))
                && lines.len() == rows(&inv["lines"]).len(),
            "linked invoice must agree with party, direction, date, line count, currency and subtotal",
        );
    }
    let mut seen = BTreeSet::new();
    let mut total = 0_i128;
    let mut complete = true;
    for (position, line) in lines.iter().enumerate() {
        let key = text(&line["line"]);
        check.require(seen.insert(key), "duplicate line on order");
        let offer = index.get(&line["offer"]);
        let price = &offer["unit_price"];
        let item = index.get(&offer["item"]);
        let qty = &line["quantity"];
        let amount = &line["net"];
        check_quantity(check, qty, item);
        check.require(
            offer["side"] == v["side"] && active(offer, "valid_from", "valid_to", day),
            "order outside offer direction or validity",
        );
        check.require(
            units(qty) >= units(&offer["minimum"]),
            "order below offer minimum",
        );
        check.require(
            same_money(net, amount)
                && same_money(net, price)
                && integer(&amount["minor"]) * divisor(qty)
                    == integer(&price["minor"]) * integer(&qty["units"]),
            "line extension must equal quantity times unit price in a single currency and scale",
        );
        total += integer(&amount["minor"]);
        let delivered = ledger
            .fulfilment
            .get(&(text(&v["id"]), key))
            .copied()
            .unwrap_or_default();
        check.require(
            delivered <= units(qty) && (v["status"] != "cancelled" || delivered == 0),
            "fulfilment exceeds ordered quantity or belongs to cancelled order",
        );
        complete &= delivered == units(qty);
        if has_invoice {
            let posted = &inv["lines"][position];
            check.require(
                decimal(&posted["quantity"], NANO) == Some(units(qty))
                    && decimal(&posted["unit_price"], divisor(price))
                        == Some(integer(&price["minor"]))
                    && decimal(&posted["total_net"], divisor(net))
                        == Some(integer(&amount["minor"]))
                    && (posted["product"].is_null()
                        || index.same(&posted["product"], &item["product"])),
                "linked invoice lines must agree in order, quantity, product, price and net",
            );
        }
    }
    check.require(
        total == integer(&net["minor"]),
        "order subtotal must equal the sum of lines",
    );
    check.require(
        complete == (v["status"] == "fulfilled"),
        "order status disagrees with actual fulfilment",
    );
}

fn check_binding(v: &Value, index: &Index<'_>, check: &mut Check<'_, '_>) {
    let source = index.get(&v["integration"]);
    check.require(
        matches!(
            (text(&source["type"]), text(&v["direction"])),
            ("source", "import") | ("destination", "export") | ("bidirectional", _)
        ),
        "binding direction disagrees with integration",
    );
    let fields = rows(&source["data_contract"]["schema"]["fields"]);
    let mut keys = BTreeSet::new();
    for key in rows(&v["key_fields"]) {
        check.require(
            keys.insert(text(key))
                && (source["data_contract"].is_null()
                    || fields
                        .iter()
                        .any(|f| f["name"] == *key && f["required"] != false)),
            "binding key fields must be unique and present in the declared data contract",
        );
    }
    check.require(
        matches!(
            text(&v["target_schema"]),
            "metric-observation"
                | "trade-order"
                | "execution"
                | "stock-movement"
                | "invoice-issued"
                | "invoice-received"
                | "bank-transaction"
                | "channel"
                | "audience-snapshot"
        ),
        "unsupported integration binding target",
    );
}

// Receipts refer to facts that must have existed when the import
// finished. Current observation and sync revisions can be recorded later.
// The bounded import review additionally checks its knowledge cutoff.
fn import_event(slug: &str, target: &Value, parent: &Value, finish: &str) -> bool {
    let published = |channel: &Value, through: &str| {
        chrono::DateTime::parse_from_rfc3339(text(&channel["published_at"])).is_ok_and(|at| {
            let utc = at.naive_utc().date().to_string();
            calendar_day(&utc) && utc.as_str() <= through
        })
    };
    let before = |s: &str| calendar_day(s) && s <= finish;
    match slug {
        "metric-observation" => before(text(&target["end"])),
        "channel" => {
            let first = text(&target["first_synced_at"]);
            before(first) && published(target, first)
        }
        "audience-snapshot" => {
            let date = text(&target["date"]);
            before(date) && published(parent, date)
        }
        _ => evidence_day(slug, target).is_some_and(before),
    }
}

fn check_import<'a>(run: &'a Value, key: &'a Value, index: &Index<'a>, check: &mut Check<'_, '_>) {
    let target = index.get(key);
    let slug = index.slug(key);
    let parent = match slug {
        "bank-transaction" if index.slug(&target["bank_account"]) == "bank-account" => {
            index.get(&target["bank_account"])
        }
        "audience-snapshot" if index.slug(&target["channel"]) == "channel" => {
            index.get(&target["channel"])
        }
        "bank-transaction" | "audience-snapshot" => &Value::Null,
        _ => target,
    };
    let owner = if matches!(slug, "channel" | "audience-snapshot") {
        &parent["entity_id"]
    } else {
        &parent["entity"]
    };
    check.require(
        index.slug(owner) == "entity"
            && index.slug(&run["entity"]) == "entity"
            && index.same(owner, &run["entity"]),
        "import target belongs to another entity or its owner cannot be resolved",
    );
    check.require(
        import_event(slug, target, parent, text(&run["finished_on"])),
        "import precedes its source event or lacks a valid source date",
    );
}

fn check_run<'a>(v: &'a Value, index: &Index<'a>, check: &mut Check<'_, '_>) {
    let binding = index.get(&v["binding"]);
    check.require(
        calendar_day(text(&v["started_on"]))
            && calendar_day(text(&v["finished_on"]))
            && text(&v["started_on"]) <= text(&v["finished_on"]),
        "run finishes before start or has an invalid date",
    );
    let rejected = integer(&v["rejected"]);
    let records = rows(&v["records"]);
    check.require(
        records.len() as i128 + rejected == integer(&v["rows"]),
        "run row count must equal accepted plus rejected",
    );
    check.require(
        match text(&v["outcome"]) {
            "succeeded" => rejected == 0,
            "failed" => records.is_empty(),
            "partial" => !records.is_empty() && rejected > 0,
            _ => false,
        },
        "run outcome disagrees with accepted and rejected rows",
    );
    let mut seen = BTreeSet::new();
    for target in records {
        check.require(
            seen.insert(index.id(target)) && binding["target_schema"] == index.slug(target),
            "run target must be unique and match binding schema",
        );
        if binding["direction"] == "import" {
            check_import(v, target, index, check);
        }
        if index.slug(target) == "metric-observation" && binding["direction"] == "import" {
            let reading = index.get(target);
            check.require(
                rows(&reading["evidence"])
                    .iter()
                    .any(|e| index.same(e, &v["id"])),
                "imported metric must cite its run receipt",
            );
        }
    }
}

// Compute a percentage rounded to the requested decimal scale. Carry the
// fractional remainder only so large measured quantities do not need to be
// multiplied by the output scale.
fn percentage(numerator: i128, denominator: i128, scale: i128) -> Option<i128> {
    if denominator <= 0 || numerator < 0 || numerator > denominator {
        return None;
    }
    let percent = numerator.checked_mul(100)?;
    let fraction = (percent % denominator).checked_mul(scale)?;
    Some(
        (percent / denominator) * scale
            + fraction / denominator
            + i128::from((fraction % denominator).checked_mul(2)? >= denominator),
    )
}

fn check_yield<'a>(v: &'a Value, index: &Index<'a>, check: &mut Check<'_, '_>) {
    let mut numerator = 0_i128;
    let mut denominator = 0_i128;
    let mut unit = None;
    for source in rows(&v["evidence"]) {
        let execution = index.get(source);
        let accepted = &execution["accepted"];
        let current = text(&accepted["unit"]);
        check.require(
            index.slug(source) == "execution"
                && execution["kind"] == "manufacture"
                && unit.get_or_insert(current) == &current,
            "yield calculation requires manufacturing executions in a common unit",
        );
        let rejected = units(&execution["rejected"]);
        denominator += units(accepted) + rejected;
        numerator += match text(&v["calculation"]) {
            "first_pass_yield" => units(accepted) - units(&execution["recovered"]),
            "acceptance_rate" => units(accepted),
            "scrap_rate" => rejected,
            _ => return,
        };
    }
    let result = &v["value"];
    check.require(
        result["unit"] == "percentage"
            && percentage(numerator, denominator, divisor(result))
                == Some(integer(&result["units"])),
        "yield differs from weighted execution counts at this scale",
    );
}

const RESPONSE_RATE: &str = "survey_response_rate";

// Only the entire closed survey is eligible. A cohort label, missing
// denominator or an unverified second population would change the claim.
fn survey_response(v: &Value, index: &Index<'_>) -> bool {
    let [source] = rows(&v["evidence"]) else {
        return false;
    };
    let survey = index.get(source);
    let count = integer(&survey["response_count"]);
    let population = integer(&survey["population_size"]);
    let value = &v["value"];
    index.slug(source) == "engagement-survey"
        && index.slug(&survey["entity"]) == "entity"
        && index.slug(&v["entity"]) == "entity"
        && [source, &survey["entity"], &v["entity"]]
            .into_iter()
            .all(|key| !index.ambiguous.contains(text(key)))
        && std::ptr::eq(index.get(&survey["entity"]), index.get(&v["entity"]))
        && matches!(
            survey["status"].as_str(),
            Some("closed" | "analysed" | "archived")
        )
        && count >= integer(&survey["anonymity_floor"])
        && survey["open_at"] == v["start"]
        && survey["close_at"] == v["end"]
        && survey["retention_until"]
            .as_str()
            .is_some_and(|end| calendar_day(end) && text(&v["recorded_on"]) <= end)
        && rows(&v["dimensions"]).is_empty()
        && value["unit"] == "percentage"
        && percentage(count, population, divisor(value)) == Some(integer(&value["units"]))
}

// A physical metric names a dimension, while the observation normally
// gives a concrete unit. Keep custom inventory units under the general
// "units" family. Never silently convert between units or dimensions.
fn observation_unit(family: &str, unit: &str) -> bool {
    if family == unit {
        return true;
    }
    match family {
        "weight" => matches!(
            unit,
            "mg" | "g" | "kg" | "t" | "lb" | "lbm" | "oz" | "tonne"
        ),
        "volume" => matches!(
            unit,
            "mL" | "ml"
                | "cl"
                | "cL"
                | "l"
                | "L"
                | "m3"
                | "m³"
                | "cm3"
                | "cm³"
                | "ft3"
                | "ft³"
                | "gal"
                | "fl oz"
        ),
        "area" => matches!(
            unit,
            "mm2"
                | "mm²"
                | "cm2"
                | "cm²"
                | "m2"
                | "m²"
                | "km2"
                | "km²"
                | "ft2"
                | "ft²"
                | "ha"
                | "acre"
                | "acres"
        ),
        "units" => !matches!(
            unit,
            "currency" | "ratio" | "percentage" | "nps" | "bps" | "score"
        ),
        _ => false,
    }
}

/// Snapshots, publication and impact quantities can supply a currency code
/// in the unit itself. Observations carry their currency in a separate field.
pub(super) fn measurement_unit(family: &str, unit: &str) -> bool {
    stock::visible_label(unit)
        && (observation_unit(family, unit)
            || (family == "currency"
                && unit.len() == 3
                && unit.bytes().all(|c| c.is_ascii_uppercase())))
}

fn calendar_day(day: &str) -> bool {
    day.len() == 10
        && !day.starts_with("0000")
        && day
            .parse::<chrono::NaiveDate>()
            .is_ok_and(|d| d.to_string() == day)
}

// Use the day the cited evidence became available. A bank statement can
// show a booking before its value date; a meeting can precede approval of
// the minutes. Neither an approval nor a payment due date is required.
fn evidence_day<'a>(slug: &str, record: &'a Value) -> Option<&'a str> {
    let field = match slug {
        "execution" => "completed_on",
        "stock-movement" => "date",
        "trade-order" => "ordered_on",
        "incident" => "created_at",
        "meeting-record" => "held_on",
        "engagement-survey" => "close_at",
        "integration-run" => "finished_on",
        "audit-evidence" => "collected_on",
        "invoice-issued" => "issued_at",
        "invoice-received" => "received_at",
        "bank-transaction" => "booking_date",
        _ => return None,
    };
    record[field].as_str().filter(|day| calendar_day(day))
}

fn check_observation<'a>(v: &'a Value, index: &Index<'a>, check: &mut Check<'_, '_>) {
    check.require(
        ["start", "end", "recorded_on"]
            .into_iter()
            .all(|k| calendar_day(text(&v[k])))
            && text(&v["start"]) <= text(&v["end"])
            && text(&v["end"]) <= text(&v["recorded_on"]),
        "invalid observation interval",
    );
    let metric = index.get(&v["metric"]);
    let unit = text(&metric["unit"]);
    let amount = &v["value"];
    check.require(
        observation_unit(unit, text(&amount["unit"]))
            && (unit == "currency") == !v["currency"].is_null(),
        "observation unit and currency must match metric",
    );
    check.require(
        metric["calculation"] == v["calculation"],
        "observation calculation disagrees with metric definition",
    );
    if v["calculation"] == RESPONSE_RATE {
        check.require(
            survey_response(v, index),
            "use the rounded response percentage of one closed survey, within retention, above or at the anonymity floor, without dimensions",
        );
    } else if !v["calculation"].is_null() {
        check_yield(v, index, check);
    }
    let mut evidence = BTreeSet::new();
    for source in rows(&v["evidence"]) {
        let record = index.get(source);
        let slug = index.slug(source);
        check.require(
            slug != "engagement-survey" || v["calculation"] == RESPONSE_RATE,
            "a survey can only support a checked whole-survey response percentage",
        );
        let owner = index.entity(record);
        check.require(
            owner.is_empty() || owner == index.entity(v),
            "linked record belongs to another entity",
        );
        check.require(
            evidence.insert(index.id(source)),
            "duplicate evidence on observation",
        );
        let Some(day) = evidence_day(slug, record) else {
            check.require(false, "observation evidence date is missing or invalid");
            continue;
        };
        check.require(
            day <= text(&v["recorded_on"]),
            "observation evidence date cannot be later than recorded_on",
        );
        if slug == "integration-run" {
            let binding = index.get(&record["binding"]);
            let integration = &metric["source"]["integration"];
            check.require(
                binding["direction"] == "import"
                    && (integration.is_null() || index.same(integration, &binding["integration"]))
                    && text(&v["end"]) <= day
                    && rows(&record["records"])
                        .iter()
                        .any(|r| index.same(r, &v["id"])),
                "metric evidence must be an import receipt for this observation and integration",
            );
        }
        if slug == "execution" {
            check.require(
                text(&v["start"]) <= day && day <= text(&v["end"]),
                "execution falls outside observation interval",
            );
        }
    }
}

fn check_observations<'a>(records: &[Record<'a>], index: &Index<'a>, errors: &mut Vec<String>) {
    let mut observations = BTreeSet::new();
    let mut checked_surveys = BTreeSet::new();
    // A calculated observation for a single output lot cannot silently
    // aggregate executions that actually released different lots.
    let mut output_lots: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for movement in records
        .iter()
        .filter(|r| r.slug == "stock-movement" && r.value["kind"] == "produce")
    {
        output_lots
            .entry(index.id(&movement.value["execution"]))
            .or_default()
            .insert(text(&movement.value["lot"]));
    }
    for r in records.iter().filter(|r| r.slug == "metric-observation") {
        let v = r.value;
        let mut check = Check {
            path: r.path,
            errors,
        };
        check_observation(v, index, &mut check);
        // Validate each referenced aggregate once, including in the reporting
        // path which does not otherwise run the workforce checks.
        if v["calculation"] == RESPONSE_RATE
            && let [link] = rows(&v["evidence"])
            && index.slug(link) == "engagement-survey"
            && checked_surveys.insert(index.id(link))
        {
            check.require(
                super::workforce::survey(index.get(link)),
                "check the survey response counts and anonymity floor",
            );
        }
        let mut dimensions = BTreeMap::new();
        for d in rows(&v["dimensions"]) {
            check.require(
                dimensions
                    .insert(text(&d["name"]), text(&d["value"]))
                    .is_none(),
                "duplicate observation dimension name",
            );
        }
        if !v["calculation"].is_null()
            && let Some(lot) = dimensions.get("lot")
        {
            for source in rows(&v["evidence"]) {
                // An all-rejected run has no release to compare against.
                if let Some(lots) = output_lots.get(index.id(source)) {
                    check.require(
                        lots.len() == 1 && lots.contains(lot),
                        "calculated lot disagrees with released stock",
                    );
                }
            }
        }
        check.require(
            observations.insert((
                index.entity(v),
                index.id(&v["metric"]),
                text(&v["start"]),
                text(&v["end"]),
                dimensions,
            )),
            "duplicate observation for metric, period and dimensions",
        );
    }
}

/// Resolve the first date each metric had a recorded observation. Supply
/// schema-validated records from one company, with relative filenames.
/// A coverage check needs no arithmetic across entities, periods or segments.
/// This also checks snapshot units and linked publication and impact
/// measurements. They do not add coverage dates to the result. Run full validation
/// separately for the underlying business events.
pub fn metric_observation_coverage<'a>(
    sources: impl Iterator<Item = (&'a str, &'a Value)>,
) -> Result<BTreeMap<&'a str, &'a str>, &'static str> {
    let records: Vec<_> = sources
        .filter_map(|(path, value)| {
            let slug = crate::schemas::schema_for_path(path)?;
            Some(Record { slug, path, value })
        })
        .collect();
    let index = Index::new(&records);
    for r in records.iter().filter(|r| r.slug == "metric-snapshot") {
        snapshot_readings(r.value, &index)?;
    }
    super::stewardship::check_linked_measurements(&records)?;
    let schema = schemars::schema_for!(corpospec_types::commerce::MetricObservation).to_value();
    let mut coverage: BTreeMap<&str, &str> = BTreeMap::new();
    for r in records.iter().filter(|r| r.slug == "metric-observation") {
        let v = r.value;
        let mut valid =
            !super::foundation::blank(v) && r.path.strip_suffix(".yaml") == v["id"].as_str();
        crate::visit_references(&schema, v, |_, key, targets| {
            valid &= crate::refs::validate_path_ref_shape(key).is_ok()
                && !key.contains(':')
                && !index.ambiguous.contains(key)
                && (targets.contains(&crate::schemas::SCHEMA_REF_SELF)
                    || index
                        .by_ref
                        .get(key)
                        .is_some_and(|(slug, _)| targets.contains(slug)));
        });
        if !valid {
            return Err("Check metric observation identities and links. Run corpospec validate.");
        }
        let recorded = text(&v["recorded_on"]);
        coverage
            .entry(index.id(&v["metric"]))
            .and_modify(|first| *first = (*first).min(recorded))
            .or_insert(recorded);
    }
    let mut errors = Vec::new();
    check_observations(&records, &index, &mut errors);
    if !errors.is_empty() {
        return Err("Inconsistent metric observations. Run corpospec validate.");
    }
    Ok(coverage)
}

fn snapshot_readings(v: &Value, index: &Index<'_>) -> Result<(), &'static str> {
    let readings = v["values"]
        .as_array()
        .map_or_else(|| std::slice::from_ref(v), Vec::as_slice);
    for row in readings {
        let key = &row["metric"];
        let metric = index.get(key);
        if index.slug(key) != "metric"
            || text(key).contains(':')
            || crate::refs::validate_path_ref_shape(text(key)).is_err()
            || index.ambiguous.contains(text(key))
            || index.ambiguous.contains(text(&metric["id"]))
        {
            return Err("Snapshot requires one unambiguous local metric definition.");
        }
        if !row["value"].is_null() && !metric["calculation"].is_null() {
            return Err("A calculated metric requires a linked observation instead of a snapshot.");
        }
        if !row["unit"].is_null() && !measurement_unit(text(&metric["unit"]), text(&row["unit"])) {
            return Err("Snapshot unit must match the linked metric.");
        }
    }
    Ok(())
}

fn check_snapshot<'a>(
    v: &'a Value,
    index: &Index<'a>,
    seen: &mut BTreeSet<(&'a str, &'a str)>,
    check: &mut Check<'_, '_>,
) {
    if let Err(message) = snapshot_readings(v, index) {
        check.require(false, message);
    }
    if v["values"].is_array() {
        let date = text(&v["recorded_at"]);
        let period = text(&v["period"]);
        check.require(
            period.len() == 7 && date.get(..7) == Some(period),
            "snapshot recorded outside reporting month",
        );
        check.require(
            v["restated_on"].is_null() == v["restated_reason"].is_null()
                && v["restated_on"].as_str().is_none_or(|d| d >= date),
            "snapshot restatement requires a date and reason",
        );
        for row in rows(&v["values"]) {
            check.require(
                seen.insert((index.id(&row["metric"]), date)),
                "duplicate metric on snapshot date",
            );
        }
    } else {
        let start = text(&v["date"]);
        let end = v["as_of"].as_str().unwrap_or(start);
        check.require(start <= end, "invalid snapshot interval");
        check.require(
            seen.insert((index.id(&v["metric"]), end)),
            "duplicate metric on snapshot date",
        );
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    evaluate(records, errors, None);
}

fn evaluate<'a>(
    records: &[Record<'a>],
    errors: &mut Vec<String>,
    trace: Option<&mut stock::Trace<'a>>,
) {
    let index = Index::new(records);
    let mut ledger = Ledger::default();
    ledger.movements(records, &index, errors, trace);
    for r in records.iter().filter(|r| r.slug == "execution") {
        ledger.execution(
            r.value,
            &index,
            &mut Check {
                path: r.path,
                errors,
            },
        );
    }
    for (exec, _, _) in ledger.stock.keys() {
        errors.push(format!(
            "Layer 4: unexpected stock movement or material for execution {exec}"
        ));
    }

    let mut graph = Graph::default();
    let mut skus = BTreeSet::new();
    let mut invoices = BTreeSet::new();
    let mut runs = BTreeSet::new();
    let mut imported = BTreeSet::new();
    check_observations(records, &index, errors);
    let mut snapshots = BTreeSet::new();
    for r in records {
        let v = r.value;
        let id = text(&v["id"]);
        let mut check = Check {
            path: r.path,
            errors,
        };
        match r.slug {
            "metric" if !v["calculation"].is_null() => check.require(
                v["unit"] == "percentage",
                "checked calculations require a percentage metric",
            ),
            "location" => {
                if !v["parent"].is_null() {
                    graph.edge(id, index.id(&v["parent"]));
                }
            }
            "item-revision" => {
                check.require(
                    skus.insert((index.entity(v), text(&v["sku"]), text(&v["revision"]))),
                    "duplicate SKU revision",
                );
                check.require(
                    active(
                        v,
                        "effective_from",
                        "effective_to",
                        text(&v["effective_from"]),
                    ),
                    "invalid revision dates",
                );
                check.require(
                    v["kind"] == "material" || !v["product"].is_null(),
                    "product required for this item kind",
                );
                let mut seen = BTreeSet::new();
                for component in rows(&v["components"]) {
                    let child = index.get(&component["item"]);
                    let key = index.id(&component["item"]);
                    graph.edge(id, key);
                    check.require(
                        v["kind"] == "good" && stocked(child) && seen.insert(key),
                        "bill of materials requires distinct stocked components",
                    );
                    check.require(
                        index.entity(child) == index.entity(v),
                        "material belongs to another entity",
                    );
                    check_quantity(&mut check, &component["quantity"], child);
                }
            }
            "offer" => {
                let item = index.get(&v["item"]);
                let start = text(&v["valid_from"]);
                check.require(
                    active(v, "valid_from", "valid_to", start)
                        && active(item, "effective_from", "effective_to", start)
                        && (item["effective_to"].is_null()
                            || v["valid_to"]
                                .as_str()
                                .is_some_and(|d| d <= text(&item["effective_to"]))),
                    "offer validity must lie within the revision validity",
                );
                check.require(
                    integer(&v["unit_price"]["minor"]) >= 0,
                    "negative offer price",
                );
                if !v["minimum"].is_null() {
                    check_quantity(&mut check, &v["minimum"], item);
                }
                if !v["plan"].is_null() {
                    let plan = index.get(&v["plan"]);
                    check.require(
                        plan["currency"] == v["unit_price"]["currency"]
                            && active(plan, "effective_from", "effective_to", start)
                            && (plan["effective_to"].is_null()
                                || v["valid_to"]
                                    .as_str()
                                    .is_some_and(|d| d <= text(&plan["effective_to"])))
                            && (plan["billing_period"] != "one_off"
                                || one_off_price_matches(plan, v)),
                        "price plan amount, currency or validity mismatch",
                    );
                }
            }
            "trade-order" => {
                check_order(v, &index, &ledger, &mut check);
                for line in rows(&v["lines"]) {
                    check.require(
                        index.entity(v) == index.entity(index.get(&line["offer"])),
                        "offer belongs to another entity",
                    );
                }
                if !v["invoice"].is_null() {
                    check.require(
                        invoices.insert(index.id(&v["invoice"])),
                        "invoice already linked to an order",
                    );
                }
            }
            "execution" | "stock-movement" | "customer-return" => {}
            "integration-binding" => check_binding(v, &index, &mut check),
            "integration-run" => {
                check.require(
                    runs.insert((index.id(&v["binding"]), text(&v["run_key"]))),
                    "duplicate run key for binding",
                );
                check_run(v, &index, &mut check);
                let binding = index.get(&v["binding"]);
                if binding["direction"] == "import"
                    && binding["target_schema"] == "metric-observation"
                {
                    for observation in rows(&v["records"]) {
                        check.require(
                            imported.insert(index.id(observation)),
                            "observation already imported by another run",
                        );
                    }
                }
            }
            "metric-snapshot" => {
                check_snapshot(v, &index, &mut snapshots, &mut check);
                continue;
            }
            _ => continue,
        }
        for target in [
            "parent",
            "item",
            "plan",
            "party",
            "invoice",
            "location",
            "order",
            "procedure",
            "execution",
            "from",
            "to",
            "binding",
            "evidence",
            "records",
        ]
        .iter()
        .flat_map(|&key| match v.get(key) {
            Some(Value::Array(a)) => a.as_slice(),
            Some(other) => std::slice::from_ref(other),
            None => &[],
        }) {
            let owner = index.entity(index.get(target));
            check.require(
                owner.is_empty() || owner == index.entity(v),
                "linked record belongs to another entity",
            );
        }
    }
    payments::check_payments(records, &index, &invoices, errors);
    graph.check(errors);
}

#[cfg(test)]
mod tests {
    mod credit_limits;
    mod import_scope;
    mod payments;
    mod surveys;

    use super::*;
    use serde_json::json;
    use std::{fs, path::Path};

    #[test]
    fn measurement_families_require_corresponding_physical_units() {
        for (family, unit) in [
            ("area", "ha"),
            ("area", "m²"),
            ("volume", "mL"),
            ("weight", "kg"),
        ] {
            assert!(observation_unit(family, unit));
            for other in ["volume", "area", "weight", "count", "currency"] {
                assert_eq!(observation_unit(other, unit), other == family);
            }
            assert!(!observation_unit(family, "piece"));
        }
        assert!(observation_unit("units", "retail-bag"));
        assert!(!observation_unit("units", "currency"));
    }

    pub(super) fn examples(company: &str) -> BTreeMap<String, Value> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(company);
        let mut files = BTreeMap::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.extension().is_some_and(|e| e == "yaml") {
                    let key = path
                        .strip_prefix(&root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/");
                    let value = serde_yaml::from_str(&fs::read_to_string(path).unwrap()).unwrap();
                    files.insert(key, value);
                }
            }
        }
        assert!(issues(&files).is_empty(), "{:?}", issues(&files));
        files
    }

    fn issues(files: &BTreeMap<String, Value>) -> Vec<String> {
        let records: Vec<_> = files
            .iter()
            .filter_map(|(path, value)| {
                let slug = crate::schemas::schema_for_path(path)?;
                Some(Record { slug, path, value })
            })
            .collect();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    fn fails(
        files: &BTreeMap<String, Value>,
        key: &str,
        field: &str,
        replacement: Value,
        reason: &str,
    ) {
        let mut changed = files.clone();
        *changed
            .get_mut(&format!("{key}.yaml"))
            .unwrap()
            .pointer_mut(field)
            .unwrap() = replacement;
        let problems = issues(&changed);
        assert!(
            problems.iter().any(|message| message.contains(reason)),
            "{key}{field}: {problems:?}"
        );
    }

    #[test]
    fn one_off_usage_rates_require_a_single_exact_unambiguous_price() {
        let relay = examples("relay");
        let plan = "commercial/plans/day-hire";
        let offer = "market/offers/day-hire";
        for (field, value) in [
            ("/currency", json!("EUR")),
            ("/base_price_per_period", json!(1)),
            ("/base_price_per_period", json!(15)),
            ("/base_price_per_period", json!(0.000001)),
            ("/brackets/0/from_units", json!(2)),
            ("/brackets/0/unit_price", json!(15.001)),
            (
                "/brackets",
                json!([{"from_units":1,"to_units":100,"unit_price":15}]),
            ),
            (
                "/brackets",
                json!([
                    {"from_units":1,"to_units":10,"unit_price":15},
                    {"from_units":11,"unit_price":14}
                ]),
            ),
            (
                "/usage_limits",
                json!([{"dimension":"hire","overage_price_per_unit":16}]),
            ),
        ] {
            fails(&relay, plan, field, value, "price plan");
        }
        fails(
            &relay,
            offer,
            "/minimum",
            json!({"units":9,"scale":1,"unit":"hire"}),
            "price plan",
        );
        fails(&relay, offer, "/minimum", Value::Null, "price plan");
        fails(&relay, offer, "/unit_price/minor", json!(0), "price plan");
        let mut plain = relay.clone();
        let p = plain.get_mut("commercial/plans/day-hire.yaml").unwrap();
        p["brackets"] = json!([]);
        p["base_price_per_period"] = json!(15);
        assert!(issues(&plain).is_empty());
        // A base rate alone stops proving a uniform price when there is
        // a second charge even without a pricing bracket.
        fails(
            &plain,
            plan,
            "/usage_limits",
            json!([{"dimension":"hire","soft_limit":10,"overage_price_per_unit":17}]),
            "price plan",
        );
        fails(
            &plain,
            plan,
            "/base_price_per_period",
            json!(14.99),
            "price plan",
        );
        fails(
            &plain,
            plan,
            "/pricing_dimension",
            json!("custom"),
            "price plan",
        );
        // A coincidentally matching base cannot verify a graduated tariff.
        let mut graduated = relay;
        let p = graduated.get_mut("commercial/plans/day-hire.yaml").unwrap();
        p["pricing_dimension"] = json!("tiered");
        p["base_price_per_period"] = json!(15);
        assert!(issues(&graduated).iter().any(|e| e.contains("price plan")));
    }

    #[test]
    fn volume_prices_must_cover_the_entire_offered_quantity_range() {
        let mut records = examples("relay");
        let p = records.get_mut("commercial/plans/day-hire.yaml").unwrap();
        p["pricing_dimension"] = json!("volume");
        p["brackets"][0]["from_units"] = json!(10);
        records.get_mut("market/offers/day-hire.yaml").unwrap()["minimum"]["units"] = json!(10);
        assert!(issues(&records).is_empty(), "{:?}", issues(&records));
        fails(
            &records,
            "market/offers/day-hire",
            "/minimum/units",
            json!(9),
            "price plan",
        );
        fails(
            &records,
            "commercial/plans/day-hire",
            "/base_price_per_period",
            json!(15),
            "price plan",
        );
        fails(
            &records,
            "commercial/plans/day-hire",
            "/brackets",
            json!([
                {"from_units":10,"to_units":49,"unit_price":15},
                {"from_units":50,"unit_price":10}
            ]),
            "price plan",
        );
    }

    #[test]
    fn relay_bills_only_completed_hires_and_collects_only_its_commission() {
        let f = examples("relay");
        fails(
            &f,
            "operations/executions/may-copper-yard",
            "/accepted/units",
            json!(80),
            "fulfilment",
        );
        fails(
            &f,
            "market/orders/may-reed-quay",
            "/invoice",
            json!("financials/subledger/invoices-issued/may-copper-yard"),
            "invoice",
        );
        fails(
            &f,
            "financials/subledger/bank-transactions/may-reed-quay",
            "/amount",
            json!(3800),
            "allocations",
        );
        fails(
            &f,
            "financials/subledger/invoices-issued/may-copper-yard",
            "/lines/0/unit_price",
            json!(100),
            "invoice",
        );
    }

    #[test]
    fn commitments_are_exact_and_fulfilment_cannot_be_invented() {
        let f = examples("forge");
        let sale = "market/orders/cedar-bend";
        fails(
            &f,
            sale,
            "/party",
            json!("vendors/sable-billet"),
            "counterparty",
        );
        fails(&f, sale, "/lines/0/quantity/units", json!(359), "extension");
        fails(&f, sale, "/lines/0/net/currency", json!("EUR"), "extension");
        fails(&f, sale, "/net/minor", json!(2952001), "subtotal");
        fails(
            &f,
            sale,
            "/lines/1/line",
            json!("sleeves"),
            "duplicate line",
        );
        fails(&f, sale, "/ordered_on", json!("2025-12-01"), "validity");
        fails(
            &f,
            "market/offers/m42",
            "/minimum/units",
            json!(500),
            "minimum",
        );
        fails(
            &f,
            "operations/executions/sleeves",
            "/accepted/units",
            json!(359),
            "fulfilment",
        );
        fails(
            &f,
            "financials/subledger/invoices-issued/ff-0521",
            "/lines/0/unit_price",
            json!(68.01),
            "invoice",
        );
        let swim = examples("swim");
        fails(
            &swim,
            "market/orders/club",
            "/status",
            json!("cancelled"),
            "fulfilment",
        );
        fails(
            &swim,
            "operations/executions/club",
            "/item",
            json!("product/revisions/unknown"),
            "item",
        );
    }

    #[test]
    fn trade_invoices_check_stated_tax_payments_and_reciprocal_links() {
        let f = examples("forge");
        let sale = "financials/subledger/invoices-issued/ff-0521";
        let receipt = "financials/subledger/bank-transactions/ff-0521";
        let order = "market/orders/cedar-bend";
        fails(&f, order, "/invoice", Value::Null, "execution invoice");
        fails(&f, sale, "/due_at", json!("2026-04-30"), "due before");
        fails(&f, sale, "/total_gross", json!(29519.99), "VAT");
        fails(&f, sale, "/lines/1/vat_amount", json!(0.01), "VAT");
        fails(&f, sale, "/total_vat", json!(0.01), "VAT");
        fails(&f, sale, "/payments/0/amount", json!(1), "payable amount");
        fails(&f, sale, "/payments", json!([]), "payable amount");
        fails(&f, receipt, "/amount", json!(-29520), "payment direction");
        fails(&f, receipt, "/amount", json!(29520.01), "allocations");
        fails(&f, receipt, "/amount", json!(29519.99), "allocations");
        fails(
            &f,
            receipt,
            "/reconciled_to",
            json!([]),
            "reconciliation target",
        );
        fails(&f, receipt, "/currency", json!("EUR"), "exchange rate");

        let mut vat = f.clone();
        let invoice = vat.get_mut(&format!("{sale}.yaml")).unwrap();
        invoice["lines"][1]["vat_amount"] = json!(50.4);
        invoice["lines"][1]["vat_rate"] = json!(0.01);
        invoice["total_vat"] = json!(50.40);
        invoice["total_gross"] = json!(29570.40);
        invoice["status"] = json!("partially_paid");
        assert!(issues(&vat).is_empty(), "{:?}", issues(&vat));
        let mut fx = f.clone();
        let bank = fx.get_mut(&format!("{receipt}.yaml")).unwrap();
        bank["currency"] = json!("EUR");
        bank["amount"] = json!(24600);
        fx.get_mut(&format!("{sale}.yaml")).unwrap()["payments"][0]["fx_rate"] = json!(1.2);
        assert!(issues(&fx).is_empty(), "{:?}", issues(&fx));
    }

    #[test]
    fn supplier_payments_may_be_split_or_withheld_and_invoices_may_arrive_late() {
        let mut f = examples("forge");
        let purchase = "financials/subledger/invoices-received/sb-0501";
        let first = "financials/subledger/bank-transactions/sb-0501";
        let second = "financials/subledger/bank-transactions/sb-0501-final";
        let inv = f.get_mut(&format!("{purchase}.yaml")).unwrap();
        inv["due_at"] = json!("2026-04-30");
        inv["withholding_tax"] = json!({"kind":"example","rate_pct":10,"amount":660});
        inv["payments"] = json!([
            {"bank_transaction":first,"amount":5000},
            {"bank_transaction":second,"amount":940}
        ]);
        let bank = f.get_mut(&format!("{first}.yaml")).unwrap();
        bank["amount"] = json!(-5000);
        let mut final_row = bank.clone();
        final_row["id"] = json!(second);
        final_row["amount"] = json!(-940);
        f.insert(format!("{second}.yaml"), final_row);
        assert!(issues(&f).is_empty(), "{:?}", issues(&f));
        fails(&f, second, "/amount", json!(940), "payment direction");
        fails(&f, second, "/amount", json!(-939.99), "allocations");
        fails(
            &f,
            purchase,
            "/withholding_tax/amount",
            json!(659.99),
            "payable amount",
        );
    }

    #[test]
    fn grouped_receipts_allow_multiple_invoices_without_spending_the_same_money_twice() {
        let mut f = examples("swim");
        let bank = "financials/subledger/bank-transactions/spring-learning-club";
        let other = "financials/subledger/invoices-issued/second";
        let mut invoice =
            f["financials/subledger/invoices-issued/spring-learning-club.yaml"].clone();
        invoice["id"] = json!(other);
        invoice["invoice_number"] = json!("TS-2026-SP-04");
        f.insert(format!("{other}.yaml"), invoice);
        let row = f.get_mut(&format!("{bank}.yaml")).unwrap();
        row["reconciled_to"]
            .as_array_mut()
            .unwrap()
            .push(json!(other));
        row["amount"] = json!(1200);
        assert!(issues(&f).is_empty(), "{:?}", issues(&f));
        fails(&f, bank, "/amount", json!(600), "invoice allocations");
        f.get_mut(&format!("{bank}.yaml")).unwrap()["reconciliation_status"] =
            json!("partially_reconciled");
        f.get_mut(&format!("{bank}.yaml")).unwrap()["amount"] = json!(1300);
        assert!(issues(&f).is_empty(), "{:?}", issues(&f));
        fails(&f, bank, "/amount", json!(1199.99), "invoice allocations");
    }

    #[test]
    fn production_ties_materials_yield_and_inventory_by_lot_and_day() {
        let f = examples("forge");
        fails(
            &f,
            "operations/locations/dispatch",
            "/parent",
            json!("operations/locations/dispatch"),
            "cycle",
        );
        fails(
            &f,
            "product/revisions/m42",
            "/components/0/item",
            json!("product/revisions/m42"),
            "cycle",
        );
        fails(
            &f,
            "operations/executions/ff-0507",
            "/recovered/units",
            json!(397),
            "rework",
        );
        fails(
            &f,
            "operations/executions/ff-0507",
            "/rejected/units",
            json!(3),
            "material",
        );
        fails(
            &f,
            "operations/stock-movements/transfer",
            "/sequence",
            json!(1),
            "sequence",
        );
        fails(
            &f,
            "operations/stock-movements/transfer",
            "/date",
            json!("2026-05-06"),
            "negative",
        );
        fails(
            &f,
            "operations/stock-movements/sleeves",
            "/lot",
            json!("WR-0418"),
            "negative",
        );
        fails(
            &f,
            "operations/stock-movements/sleeves",
            "/date",
            json!("2026-05-20"),
            "execution",
        );
        fails(
            &f,
            "operations/stock-movements/release",
            "/quantity/units",
            json!(395),
            "stock",
        );
        fails(
            &f,
            "operations/stock-movements/work",
            "/quantity/unit",
            json!("kg"),
            "unit",
        );
        fails(
            &f,
            "operations/stock-movements/work",
            "/from",
            json!("operations/locations/dispatch"),
            "execution",
        );
        fails(
            &f,
            "operations/locations/dispatch",
            "/entity",
            json!("entity/other"),
            "entity",
        );
    }

    #[test]
    fn a_reading_cannot_predate_the_evidence_it_cites() {
        let mut files = examples("relay");
        let key = "metrics/observations/may-platform-fees.yaml";
        let coverage = |files: &BTreeMap<String, Value>| {
            metric_observation_coverage(files.iter().map(|(p, v)| (p.as_str(), v))).is_ok()
        };
        assert!(coverage(&files));
        // May ended before the June 2 bank posting and June 3 meeting.
        // The observation may cover May, but cannot claim either event early.
        for day in ["2026-05-31", "2026-06-02"] {
            files.get_mut(key).unwrap()["recorded_on"] = json!(day);
            assert!(issues(&files).iter().any(|e| e.contains("evidence date")));
            assert!(!coverage(&files));
        }
    }

    #[test]
    fn evidence_availability_uses_the_recorded_event_and_allows_later_due_dates() {
        let value = json!({
            "id":"metrics/observations/one","metric":"metrics/definitions/sample",
            "start":"2026-05-01","end":"2026-05-31","recorded_on":"2026-05-31",
            "value":{"units":1,"scale":0,"unit":"count"},"evidence":["records/source"]
        });
        let definition = json!({"unit":"count"});
        let binding = json!({"direction":"import"});
        for (slug, field) in [
            ("execution", "completed_on"),
            ("stock-movement", "date"),
            ("trade-order", "ordered_on"),
            ("incident", "created_at"),
            ("meeting-record", "held_on"),
            ("integration-run", "finished_on"),
            ("audit-evidence", "collected_on"),
            ("invoice-issued", "issued_at"),
            ("invoice-received", "received_at"),
            ("bank-transaction", "booking_date"),
        ] {
            for (day, valid) in [
                (json!("2026-05-31"), true),
                (json!("2026-06-01"), false),
                (json!("2026-02-29"), false),
                (Value::Null, false),
            ] {
                let source = json!({
                    (field):day, "due_at":"2026-06-15", "due_on":"2026-06-15",
                    "value_date":"2026-06-15", "minutes_approved_on":"2026-06-15",
                    "binding":"integrations/bindings/one","records":["metrics/observations/one"]
                });
                let records = [
                    Record {
                        slug,
                        path: "records/source.yaml",
                        value: &source,
                    },
                    Record {
                        slug: "metric",
                        path: "metrics/definitions/sample.yaml",
                        value: &definition,
                    },
                    Record {
                        slug: "integration-binding",
                        path: "integrations/bindings/one.yaml",
                        value: &binding,
                    },
                ];
                let mut errors = Vec::new();
                check_observation(
                    &value,
                    &Index::new(&records),
                    &mut Check {
                        path: "test.yaml",
                        errors: &mut errors,
                    },
                );
                assert_eq!(errors.is_empty(), valid, "{slug} {day}: {errors:?}");
            }
        }
    }

    #[test]
    fn import_receipts_match_contract_direction_and_observation_provenance() {
        let f = examples("creator-acme");
        let binding = "integrations/bindings/subscribers";
        let run = "integrations/runs/channel-october";
        let obs = "metrics/observations/subscribers-october";
        fails(&f, binding, "/direction", json!("export"), "direction");
        fails(&f, binding, "/key_fields/0", json!("unknown"), "contract");
        fails(&f, binding, "/target_schema", json!("execution"), "target");
        fails(&f, run, "/rows", json!(2), "row");
        fails(&f, run, "/outcome", json!("failed"), "outcome");
        fails(&f, obs, "/value/unit", json!("days"), "unit");
        fails(&f, obs, "/start", json!("2026-11-01"), "interval");
        fails(
            &f,
            obs,
            "/evidence/0",
            json!("integrations/runs/missing"),
            "receipt",
        );
        let mut duplicate = f;
        let mut value = duplicate[&format!("{run}.yaml")].clone();
        value["id"] = json!("integrations/runs/retry");
        duplicate.insert("integrations/runs/retry.yaml".into(), value);
        assert!(issues(&duplicate).iter().any(|e| e.contains("run key")));
    }

    #[test]
    fn snapshot_units_follow_the_metric_with_or_without_observations() {
        let mut files = examples("creator-acme");
        let path = "metrics/snapshots/pipelineco-october.yaml";
        let definition = "metrics/definitions/video-views.yaml";
        files.retain(|p, _| p == path || p == definition);
        let covered = |files: &BTreeMap<String, Value>| {
            metric_observation_coverage(files.iter().map(|(p, v)| (p.as_str(), v))).is_ok()
        };
        for (family, unit, pass) in [
            ("count", json!("count"), true),
            ("count", json!("USD"), false),
            ("count", json!(null), true),
            ("currency", json!("EUR"), true),
            ("currency", json!("eur"), false),
            ("currency", json!("count"), false),
            ("area", json!("acre"), true),
            ("area", json!("kg"), false),
            ("units", json!("messages"), true),
            ("units", json!(" "), false),
        ] {
            files.get_mut(definition).unwrap()["unit"] = json!(family);
            files.get_mut(path).unwrap()["values"][0]["unit"] = unit.clone();
            assert_eq!(issues(&files).is_empty(), pass, "{family}: {unit}");
            assert_eq!(covered(&files), pass, "{family}: {unit}");
        }
    }

    #[test]
    fn calculated_metrics_cannot_be_substituted_by_either_snapshot_variant() {
        let mut files = examples("forge");
        let key = "metrics/definitions/first-pass-yield";
        let definition = format!("{key}.yaml");
        files.retain(|p, _| p == &definition);
        let path = "metrics/snapshots/claim.yaml";
        let accepted = |files: &BTreeMap<String, Value>, pass| {
            assert_eq!(issues(files).is_empty(), pass);
            assert_eq!(
                metric_observation_coverage(files.iter().map(|(p, v)| (p.as_str(), v))).is_ok(),
                pass
            );
        };
        files.insert(
            path.into(),
            json!({"metric":key, "date":"2026-05-10","value":9982}),
        );
        accepted(&files, false);
        files.insert(
            path.into(),
            json!({
                "id":"metrics/snapshots/claim","recorded_at":"2026-05-10","period":"2026-05",
                "values":[{"metric":key,"value":null,"unit":"percentage"}]
            }),
        );
        accepted(&files, true);
        files.get_mut(path).unwrap()["values"][0]["value"] = json!(0);
        accepted(&files, false);
    }

    #[test]
    fn snapshots_distinguish_null_zero_and_duplicate_rows() {
        let mut f = examples("acme");
        let key = "metrics/snapshots/early";
        let path = format!("{key}.yaml");
        let snapshot = json!({"id":key,"period":"2025-12","recorded_at":"2025-12-31","values":[
            {"metric":"metrics/definitions/arr","value":0},{"metric":"metrics/definitions/runway","value":null}
        ]});
        let _: corpospec_types::commerce::MetricSnapshot =
            serde_json::from_value(snapshot.clone()).unwrap();
        f.insert(path, snapshot);
        assert!(issues(&f).is_empty());
        fails(&f, key, "/recorded_at", json!("2026-01-01"), "month");
        fails(
            &f,
            key,
            "/values/1/metric",
            json!("metrics/definitions/arr"),
            "duplicate",
        );
        fails(
            &f,
            "metrics/snapshots/arr-2026-01-01",
            "/as_of",
            json!("2025-12-31"),
            "interval",
        );
    }

    #[test]
    fn production_percentages_use_started_volume_and_half_up_rounding() {
        let mut f = examples("forge");
        let key = "metrics/observations/ff-0507";
        fails(&f, key, "/value/units", json!(990), "yield");
        fails(
            &f,
            "operations/executions/ff-0507",
            "/recovered/units",
            json!(9),
            "yield",
        );
        fails(
            &f,
            key,
            "/evidence",
            json!([
                "operations/executions/ff-0507",
                "operations/executions/ff-0507"
            ]),
            "duplicate evidence",
        );
        fails(
            &f,
            key,
            "/evidence/0",
            json!("operations/executions/sleeves"),
            "manufacturing",
        );
        fails(
            &f,
            key,
            "/calculation",
            json!("scrap_rate"),
            "disagrees with metric",
        );
        fails(
            &f,
            "metrics/definitions/first-pass-yield",
            "/unit",
            json!("weight"),
            "percentage metric",
        );
        fails(
            &f,
            key,
            "/dimensions/0/value",
            json!("another-lot"),
            "released stock",
        );
        fails(
            &f,
            "operations/sops/sleeve-release",
            "/status",
            json!("draft"),
            "draft",
        );
        let path = format!("{key}.yaml");
        for (formula, result) in [
            ("first_pass_yield", 97),
            ("acceptance_rate", 99),
            ("scrap_rate", 1),
        ] {
            let observation = f.get_mut(&path).unwrap();
            observation["calculation"] = json!(formula);
            observation["value"]["scale"] = json!(0);
            observation["value"]["units"] = json!(result);
            f.get_mut("metrics/definitions/first-pass-yield.yaml")
                .unwrap()["calculation"] = json!(formula);
            assert!(issues(&f).is_empty(), "{:?}", issues(&f));
        }
        assert_eq!(percentage(1, 3, 1_000_000_000), Some(33_333_333_333));
        assert_eq!(percentage(2, 3, 1_000_000_000), Some(66_666_666_667));
        assert_eq!(percentage(i128::MAX, i128::MAX, 100), None);
        assert_eq!(percentage(0, 0, 1), None);
    }

    #[test]
    fn rejected_production_consumes_material_without_creating_stock() {
        let mut f = examples("forge");
        for key in [
            "operations/stock-movements/release.yaml",
            "operations/stock-movements/transfer.yaml",
            "operations/stock-movements/sleeves.yaml",
            "operations/executions/sleeves.yaml",
            "operations/returns/cedar-bend.yaml",
        ] {
            f.remove(key);
        }
        f.get_mut("market/orders/cedar-bend.yaml").unwrap()["status"] = json!("open");
        let batch = f.get_mut("operations/executions/ff-0507.yaml").unwrap();
        batch["accepted"]["units"] = json!(0);
        batch["recovered"] = Value::Null;
        batch["rejected"]["units"] = json!(400);
        f.get_mut("metrics/observations/ff-0507.yaml").unwrap()["value"]["units"] = json!(0);
        // The rejected batch never reached dispatch. Its old count now
        // cites movements absent from this scenario.
        assert!(
            issues(&f)
                .iter()
                .any(|e| e.contains("sleeves-dispatch.yaml: observation evidence"))
        );
        f.remove("metrics/observations/sleeves-dispatch.yaml");
        assert!(issues(&f).is_empty(), "{:?}", issues(&f));
        fails(
            &f,
            "operations/stock-movements/work",
            "/quantity/units",
            json!(399),
            "material",
        );
    }

    #[test]
    fn chronology_exact_money_and_receipt_reuse_are_checked() {
        let mut f = examples("forge");
        fails(
            &f,
            "commercial/plans/m42-contract",
            "/base_price_per_period",
            json!(67.99),
            "price plan",
        );
        fails(
            &f,
            "operations/executions/sleeves",
            "/evidence/0",
            json!("financials/subledger/invoices-received/sb-0501"),
            "invoice",
        );
        fails(
            &f,
            "financials/subledger/invoices-issued/ff-0521",
            "/status",
            json!("credit_noted"),
            "invoice",
        );
        let movement = f.get_mut("operations/stock-movements/work.yaml").unwrap();
        movement["date"] = json!("2026-05-08");
        movement["sequence"] = json!(3);
        assert!(issues(&f).iter().any(|s| s.contains("before output")));
        assert_eq!(
            material_needed(500_000_000, &json!({"units":1,"scale":1})),
            Some(50_000_000)
        );
        assert_eq!(material_needed(1, &json!({"units":1,"scale":1})), None);
        assert_eq!(
            material_needed(i128::MAX, &json!({"units":2,"scale":0})),
            None
        );
        assert_eq!(decimal(&json!(0.29), 100), Some(29));
        assert_eq!(decimal(&json!(3.333), 100), None);
        let mut f = examples("creator-acme");
        let mut retry = f["integrations/runs/channel-october.yaml"].clone();
        retry["id"] = json!("integrations/runs/retry");
        retry["run_key"] = json!("distinct");
        f.insert("integrations/runs/retry.yaml".into(), retry);
        f.get_mut("metrics/observations/subscribers-october.yaml")
            .unwrap()["evidence"] = json!([
            "integrations/runs/channel-october",
            "integrations/runs/retry"
        ]);
        assert!(issues(&f).iter().any(|s| s.contains("already imported")));
    }
}
