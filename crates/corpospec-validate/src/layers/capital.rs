//! Dated capitalization records. Current ownership can differ from a prior
//! snapshot. Compare contemporaneous evidence and the snapshot's own arithmetic.
use super::{commerce::decimal, foundation::Record, organization::Index};
use corpospec_types::equity_transaction::EquityTransaction;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Check<T = ()> = Result<T, &'static str>;
const SCALE: i128 = 1_000_000_000;

fn require(ok: bool, message: &'static str) -> Check {
    if ok { Ok(()) } else { Err(message) }
}

fn units(v: &Value) -> Check<i128> {
    decimal(v, SCALE)
        .filter(|n| *n >= 0 && *n <= i64::MAX as i128 * SCALE)
        .ok_or("use nonnegative units with at most nine decimal places")
}
fn sum(a: i128, b: i128) -> Check<i128> {
    a.checked_add(b)
        .ok_or("share total exceeds supported precision")
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}
fn ratio(v: &Value, n: i128, total: i128) -> Check {
    // The percentage is a display value, rounded to hundredths of a point.
    // Quantities and monetary consideration are compared separately, exactly.
    let pct = if total == 0 {
        0.0
    } else {
        100.0 * n as f64 / total as f64
    };
    require(
        n <= total
            && v.as_f64()
                .is_some_and(|p| (0.0..=100.0).contains(&p) && (pct - p).abs() <= 0.0050000001),
        "check each percentage against its units and the corresponding total",
    )
}

fn class<'a>(index: &Index<'a>, owner: &'a Value, reference: &'a Value) -> Check<&'a str> {
    let c = index
        .by_ref(reference, "stock-class")
        .ok_or("use a registered stock class")?;
    let issuer = if c["entity"].is_null() {
        &c["custom"]["entity"]
    } else {
        &c["entity"]
    };
    require(
        issuer.is_null() || index.identity(issuer) == index.canonical(owner, "entity"),
        "choose a stock class of the stated issuer",
    )?;
    Ok(index.identity(reference))
}

fn party<'a>(index: &Index<'a>, owner: &'a Value, reference: &'a Value) -> Check<&'a str> {
    if let Some(person) = index.by_ref(reference, "stakeholder") {
        for key in ["person", "organization"] {
            if person[key].is_string() {
                return Ok(index.canonical(person, key));
            }
        }
        // Display names cannot safely identify an outside organization.
        return Ok(index.identity(reference));
    }
    let direct = index
        .by_ref(reference, "shareholder")
        .ok_or("choose a registered holder")?;
    require(
        index.same_entity(owner, direct),
        "choose a direct holder of this issuer",
    )?;
    Ok(index.canonical(direct, "party"))
}

#[derive(Default)]
struct Class {
    basic: i128,
    diluted: i128,
    assigned: i128,
    assigned_fd: i128,
}

// An explicit reversal cancels one original when it becomes effective.
// It must never enter the same holder's balance as another acquisition.
#[derive(Default)]
struct Events<'a> {
    by_issuer: BTreeMap<&'a str, Vec<&'a Value>>,
    reversals: BTreeMap<&'a str, Vec<&'a Value>>,
}

impl<'a> Events<'a> {
    fn new(index: &Index<'a>, records: &[Record<'a>]) -> Self {
        let mut events = Self::default();
        for r in records
            .iter()
            .filter(|r| r.slug == "equity-transaction" && r.value["status"] != "draft")
        {
            if r.value["reversal_of"].is_string() {
                events
                    .reversals
                    .entry(index.canonical(r.value, "reversal_of"))
                    .or_default()
                    .push(r.value);
            } else {
                events
                    .by_issuer
                    .entry(index.canonical(r.value, "entity"))
                    .or_default()
                    .push(r.value);
            }
        }
        events
    }

    fn validate(&self, index: &Index<'a>, tx: &'a Value) -> Check {
        let undo = self.reversals.get(text(tx, "id")).map_or(0, Vec::len);
        require(
            undo == usize::from(tx["status"] == "reversed"),
            "a reversed equity event requires exactly one posted correction",
        )?;
        if tx["reversal_of"].is_null() {
            return Ok(());
        }
        let prior = index
            .target(tx, "reversal_of", "equity-transaction")
            .ok_or("choose the original equity event")?;
        require(
            tx["status"] == "posted"
                && prior["status"] == "reversed"
                && prior["reversal_of"].is_null()
                && index.same_entity(tx, prior)
                && text(tx, "effective_date") >= text(prior, "effective_date")
                && text(tx, "tx_date") >= text(prior, "tx_date")
                && ["stock_class_ref", "instrument_ref", "option_plan_ref"]
                    .iter()
                    .all(|field| index.canonical(tx, field) == index.canonical(prior, field))
                && (tx["quantity"].is_null() && prior["quantity"].is_null()
                    || units(&tx["quantity"])? == units(&prior["quantity"])?),
            "link each correction to the original event, issuer, dates and units",
        )?;
        let kind = text(prior, "tx_type");
        let offset = text(tx, "tx_type");
        require(
            kind == offset
                || matches!(
                    (kind, offset),
                    ("stock_issuance", "stock_cancellation")
                        | ("stock_cancellation", "stock_issuance")
                        | ("stock_repurchase", "stock_issuance")
                        | ("option_grant", "option_cancellation")
                        | ("warrant_issuance", "warrant_cancellation")
                        | ("convertible_issuance", "convertible_cancellation")
                        | ("plan_pool_increase", "plan_pool_decrease")
                        | ("plan_pool_decrease", "plan_pool_increase")
                ),
            "the correction must identify the event being offset",
        )?;
        if !prior["stakeholder_ref"].is_null() || !tx["stakeholder_ref"].is_null() {
            require(
                party(index, prior, &prior["stakeholder_ref"])?
                    == party(index, tx, &tx["stakeholder_ref"])?,
                "correct the original holder",
            )?;
        }
        if kind == "stock_transfer" {
            require(
                party(index, prior, &prior["from_stakeholder"])?
                    == party(index, tx, &tx["to_stakeholder"])?
                    && party(index, prior, &prior["to_stakeholder"])?
                        == party(index, tx, &tx["from_stakeholder"])?,
                "return the transferred units to their original holder",
            )?;
        }
        Ok(())
    }

    fn active(&self, v: &Value, tx: &Value) -> bool {
        let visible = |e: &Value| {
            text(e, "effective_date") <= text(v, "as_of")
                && text(e, "tx_date") <= text(v, "generated_at")
        };
        tx["status"] != "draft"
            && visible(tx)
            && tx["reversal_of"].is_null()
            && !self
                .reversals
                .get(text(tx, "id"))
                .is_some_and(|rows| rows.iter().any(|e| visible(e)))
    }

    // Earlier balances may be absent from an imported history. Posted
    // acquisitions less disposals establish a lower bound in the current
    // unit basis for each position. Splits reset that basis.
    fn positions(
        &self,
        index: &Index<'a>,
        v: &'a Value,
        recorded: &BTreeMap<(&str, &str), i128>,
    ) -> Check {
        let Some(rows) = self.by_issuer.get(index.canonical(v, "entity")) else {
            return Ok(());
        };
        let mut movements = BTreeMap::new();
        let mut rebased = BTreeMap::new();
        let events = rows.iter().copied().filter(|tx| self.active(v, tx));
        for tx in events.clone() {
            if matches!(
                text(tx, "tx_type"),
                "stock_split" | "stock_reclassification" | "stock_class_conversion"
            ) {
                let day = text(tx, "effective_date");
                let end = rebased
                    .entry(index.canonical(tx, "stock_class_ref"))
                    .or_insert(day);
                *end = (*end).max(day);
            }
        }
        for tx in events {
            let key = index.canonical(tx, "stock_class_ref");
            if key.is_empty()
                || tx["quantity"].is_null()
                || rebased
                    .get(key)
                    .is_some_and(|day| *day >= text(tx, "effective_date"))
            {
                continue;
            }
            let n = units(&tx["quantity"])?;
            let mut add = |field: &str, delta| -> Check {
                let owner = party(index, tx, &tx[field])?;
                let position = movements.entry((key, owner)).or_insert(0);
                *position = sum(*position, delta)?;
                Ok(())
            };
            match text(tx, "tx_type") {
                "stock_issuance"
                | "option_exercise"
                | "warrant_exercise"
                | "convertible_conversion"
                    if tx["stakeholder_ref"].is_string() =>
                {
                    add("stakeholder_ref", n)?
                }
                "stock_cancellation" | "stock_repurchase" => add("stakeholder_ref", -n)?,
                "stock_transfer" => {
                    add("from_stakeholder", -n)?;
                    add("to_stakeholder", n)?;
                }
                _ => {}
            }
        }
        require(
            movements
                .iter()
                .all(|(key, n)| *n <= recorded.get(key).copied().unwrap_or_default()),
            "posted acquisitions less disposals exceed the holder's basic position at this date",
        )
    }
}

fn table<'a>(index: &Index<'a>, events: &Events<'a>, v: &'a Value) -> Check {
    let date = text(v, "as_of");
    require(
        date <= text(v, "generated_at"),
        "generation date precedes the snapshot date",
    )?;
    if v["triggering_event"].is_string() {
        let t = index
            .target(v, "triggering_event", "equity-transaction")
            .ok_or("choose a recorded triggering event")?;
        require(
            events.active(v, t) && index.same_entity(v, t),
            "use a posted event of this issuer effective by the snapshot date",
        )?;
    }
    let basic = units(&v["total_basic"])?;
    let fd = units(&v["total_fd"])?;
    let pool = units(&v["option_pool_unallocated_shares"])?;
    require(
        fd >= basic && pool <= fd - basic,
        "check basic, diluted and unallocated units",
    )?;
    ratio(&v["option_pool_unallocated_pct"], pool, fd)?;
    let mut classes = BTreeMap::new();
    let (mut basic_sum, mut fd_sum) = (0, 0);
    for row in rows(&v["classes"]) {
        let key = class(index, v, &row["stock_class"])?;
        let b = units(&row["issued_basic"])?;
        let d = units(&row["issued_fd"])?;
        require(
            b <= units(&row["authorized"])? && d >= b,
            "check basic issuance against historical authorization and dilution",
        )?;
        ratio(&row["percent_basic"], b, basic)?;
        ratio(&row["percent_fd"], d, fd)?;
        basic_sum = sum(basic_sum, b)?;
        fd_sum = sum(fd_sum, d)?;
        require(
            classes
                .insert(
                    key,
                    Class {
                        basic: b,
                        diluted: d,
                        ..Class::default()
                    },
                )
                .is_none(),
            "list each class once",
        )?;
    }
    require(
        basic_sum == basic && fd_sum == fd,
        "sum the class totals into the basic and diluted totals",
    )?;
    let mut positions = BTreeMap::new();
    let mut assigned_fd = 0;
    for position in rows(&v["stakeholder_positions"]) {
        let key = index.canonical(position, "stock_class");
        let c = classes
            .get_mut(key)
            .ok_or("position refers to an absent class")?;
        let holder = party(index, v, &position["stakeholder"])?;
        let b = units(&position["shares_basic"])?;
        require(
            positions.insert((key, holder), b).is_none(),
            "combine positions for the same holder and class",
        )?;
        let d = units(&position["shares_fd"])?;
        require(d >= b, "diluted units fall below basic units")?;
        ratio(&position["pct_basic"], b, basic)?;
        ratio(&position["pct_fd"], d, fd)?;
        c.assigned = sum(c.assigned, b)?;
        c.assigned_fd = sum(c.assigned_fd, d)?;
        assigned_fd = sum(assigned_fd, d)?;
    }
    require(
        assigned_fd <= fd - pool
            && classes
                .values()
                .all(|c| c.assigned == c.basic && c.assigned_fd <= c.diluted),
        "reconcile holders to each class and leave the unallocated pool unassigned",
    )?;
    events.positions(index, v, &positions)?;
    let mut instruments = BTreeSet::new();
    let mut projected = 0;
    for row in rows(&v["convertibles_outstanding"]) {
        let instrument = index
            .target(row, "instrument", "convertible-instrument-doc")
            .ok_or("identify each outstanding instrument")?;
        require(
            index.same_entity(v, instrument)
                && instrument["status"] != "draft"
                && instruments.insert(index.canonical(row, "instrument")),
            "use distinct executed instruments of this issuer",
        )?;
        for key in ["principal_outstanding", "accrued_interest"] {
            require(
                row[key]["currency"] == instrument["currency"],
                "use the instrument currency for principal and interest",
            )?;
            units(&row[key]["amount"])?;
        }
        projected = sum(projected, units(&row["projected_shares_on_conversion"])?)?;
    }
    require(
        projected <= fd - basic - pool,
        "projected conversions exceed available diluted units",
    )
}

fn transaction<'a>(index: &Index<'a>, events: &Events<'a>, v: &'a Value) -> Check {
    if v["status"] == "draft" {
        return Ok(());
    }
    events.validate(index, v)?;
    for key in ["price_per_share", "total_consideration", "cost_basis"] {
        if !v[key].is_null() {
            units(&v[key]["amount"])?;
        }
    }
    let tx: EquityTransaction =
        serde_json::from_value(v.clone()).map_err(|_| "check the transaction fields")?;
    require(
        tx.required_fields_satisfied(),
        "provide the parties, class, instruments and units required by the event",
    )?;
    if v["stock_class_ref"].is_string() {
        class(index, v, &v["stock_class_ref"])?;
    }
    if v["stakeholder_ref"].is_string() {
        party(index, v, &v["stakeholder_ref"])?;
    }
    if v["tx_type"] == "stock_transfer" {
        require(
            party(index, v, &v["from_stakeholder"])? != party(index, v, &v["to_stakeholder"])?,
            "a transfer requires two distinct parties",
        )?;
    }
    for (field, slug) in [
        ("option_plan_ref", "option-plan"),
        ("instrument_ref", "convertible-instrument-doc"),
        ("governing_resolution", "resolution"),
        ("journal_entry", "journal"),
        ("related_round", "round"),
    ] {
        if let Some(target) = index.target(v, field, slug) {
            require(
                field != "journal_entry" || target["status"] != "draft",
                "a draft journal cannot substantiate a posted transaction",
            )?;
            require(
                target["entity"].is_null() || index.same_entity(v, target),
                "linked records must agree on the issuer",
            )?;
        }
    }
    if !v["quantity"].is_null() {
        let n = units(&v["quantity"])?;
        require(n > 0, "record a positive event quantity")?;
        let price = &v["price_per_share"];
        let total = &v["total_consideration"];
        if !price.is_null() && !total.is_null() {
            let product = units(&price["amount"])?.checked_mul(n);
            require(
                price["currency"] == total["currency"]
                    && product.is_some()
                    && product == units(&total["amount"])?.checked_mul(SCALE),
                "consideration must match quantity times price in the same currency",
            )?;
        }
    }
    Ok(())
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let events = Events::new(&index, records);
    for r in records {
        let result = match r.slug {
            "cap-table" => table(&index, &events, r.value),
            "equity-transaction" => transaction(&index, &events, r.value),
            "shareholder" => require(
                (r.value["kind"] == "treasury")
                    == (index.canonical(r.value, "entity") == index.canonical(r.value, "party")),
                "identify units held by the issuer as treasury shares",
            ),
            _ => continue,
        };
        if let Err(why) = result {
            errors.push(format!("Layer 4: {} {why}.", r.path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ENTITY: &str = "entity/acme-corp";
    const CLASS: &str = "entity/equity/stock-classes/common-a";
    const HOLDER: &str = "entity/equity/stakeholders/alex-chen";
    const OTHER: &str = "entity/equity/stakeholders/sarah-kim";

    fn table() -> Value {
        serde_yaml::from_str(include_str!(
            "../../../../examples/acme/entity/equity/cap-tables/2025-06-15.yaml"
        ))
        .unwrap()
    }
    fn issue() -> Value {
        serde_yaml::from_str(include_str!(
            "../../../../examples/acme/entity/equity/transactions/2025-06-15-sarah-kim.yaml"
        ))
        .unwrap()
    }
    fn review(snapshot: Value, tx: Value) -> Vec<String> {
        additional(snapshot, tx, vec![])
    }
    fn additional(
        mut snapshot: Value,
        mut tx: Value,
        more: Vec<(&str, &str, Value)>,
    ) -> Vec<String> {
        for doc in [&mut snapshot, &mut tx] {
            doc["content_hash"] = json!(crate::integrity::content_hash(doc).unwrap());
        }
        let mut docs = vec![
            ("entity", "entity/company.yaml", json!({"id":ENTITY})),
            (
                "stock-class",
                "classes/1.yaml",
                json!({"id":CLASS, "entity":ENTITY,"authorized_shares":20000000}),
            ),
            (
                "stock-class",
                "classes/2.yaml",
                json!({"id":"classes/b","entity":"entity/other"}),
            ),
            (
                "stakeholder",
                "holders/1.yaml",
                json!({"id":HOLDER,"person":"people/team/alex"}),
            ),
            (
                "stakeholder",
                "holders/2.yaml",
                json!({"id":OTHER,"person":"people/team/sarah"}),
            ),
            (
                "shareholder",
                "holders/3.yaml",
                json!({"id":"owners/sarah","party":"people/team/sarah","entity":ENTITY}),
            ),
            (
                "resolution",
                "governance/resolutions/001-incorporation.yaml",
                json!({"entity":ENTITY}),
            ),
            ("equity-transaction", "events/issue.yaml", tx),
            ("cap-table", "snapshots/formation.yaml", snapshot),
        ];
        docs.extend(more);
        let records = docs
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    #[test]
    fn a_reversal_needs_one_distinct_original_and_an_effective_date() {
        let mut original = issue();
        let mut cancellation = issue();
        cancellation["tx_type"] = json!("stock_cancellation");
        cancellation["id"] = json!("events/undo");
        cancellation["reversal_of"] = original["id"].clone();
        cancellation["effective_date"] = json!("2025-06-17");
        let extra = |v: Value| vec![("equity-transaction", "events/undo.yaml", v)];
        assert!(!additional(table(), original.clone(), extra(cancellation.clone())).is_empty());
        original["status"] = json!("reversed");
        assert!(!review(table(), original.clone()).is_empty());
        let errors = additional(table(), original.clone(), extra(cancellation.clone()));
        assert!(errors.is_empty(), "{errors:?}");
        let mut wrong = cancellation.clone();
        wrong["quantity"] = json!(30);
        assert!(!additional(table(), original.clone(), extra(wrong)).is_empty());
        let mut changed = table();
        changed["as_of"] = json!("2025-06-17");
        changed["generated_at"] = json!("2025-06-18");
        assert!(!additional(changed, original.clone(), extra(cancellation.clone())).is_empty());
        original["reversal_of"] = cancellation["id"].clone();
        cancellation["status"] = json!("reversed");
        assert!(!additional(table(), original, extra(cancellation)).is_empty());
        let mut same = issue();
        same["reversal_of"] = same["id"].clone();
        assert!(!review(table(), same).is_empty());
    }

    #[test]
    fn posted_acquisitions_do_not_disappear_unless_later_disposed_of() {
        let mut tx = issue();
        tx["quantity"] = json!(5000000);
        assert!(!review(table(), tx.clone()).is_empty());
        let mut transfer = tx.clone();
        transfer["tx_type"] = json!("stock_transfer");
        transfer["id"] = json!("events/transfer");
        transfer["quantity"] = json!(1000000);
        transfer["from_stakeholder"] = json!("owners/sarah");
        transfer["to_stakeholder"] = json!(HOLDER);
        transfer.as_object_mut().unwrap().remove("stakeholder_ref");
        let moved = |v: Value| vec![("equity-transaction", "events/transfer.yaml", v)];
        assert!(additional(table(), tx.clone(), moved(transfer.clone())).is_empty());
        transfer["effective_date"] = json!("2025-06-17");
        assert!(!additional(table(), tx, moved(transfer)).is_empty());
    }

    #[test]
    fn standalone_negative_terms_and_draft_journals_are_not_evidence() {
        for key in ["price_per_share", "total_consideration", "cost_basis"] {
            let mut tx = issue();
            tx[key] = json!({"amount":-1,"currency":"USD"});
            assert!(!review(table(), tx).is_empty(), "{key}");
        }
        let mut tx = issue();
        tx["journal_entry"] = json!("books/1");
        let journal = |s: &str| {
            vec![(
                "journal",
                "books/1.yaml",
                json!({"entity":ENTITY,"status":s}),
            )]
        };
        assert!(!additional(table(), tx.clone(), journal("draft")).is_empty());
        assert!(additional(table(), tx, journal("posted")).is_empty());
    }

    #[test]
    fn current_authorization_and_historical_issuance_can_differ() {
        let mut v = table();
        v["classes"][0]["stock_class"] = json!("classes/1");
        v["entity"] = json!("entity/company");
        let errors = review(v, issue());
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn reject_rehashed_mismatches_in_dates_counts_classes_and_percentages() {
        for (pointer, value) in [
            ("/as_of", json!("2025-06-14")),
            ("/generated_at", json!("2025-06-13")),
            ("/classes/0/authorized", json!(9999999)),
            ("/classes/0/issued_basic", json!(-1)),
            ("/classes/0/issued_fd", json!(10000000.001)),
            ("/classes/0/percent_fd", json!(80)),
            ("/total_basic", json!(9999999)),
            ("/total_fd", json!(9999999)),
            ("/option_pool_unallocated_pct", json!(2)),
            ("/stakeholder_positions/0/shares_basic", json!(5999999)),
            ("/stakeholder_positions/0/pct_basic", json!(62)),
            ("/stakeholder_positions/1/shares_fd", json!(4000000.1)),
            ("/stakeholder_positions/1/stock_class", json!("classes/b")),
            (
                "/stakeholder_positions/0/stakeholder",
                json!("owners/sarah"),
            ),
        ] {
            let mut v = table();
            *v.pointer_mut(pointer).unwrap() = value;
            assert!(!review(v, issue()).is_empty(), "{pointer}");
        }
    }

    #[test]
    fn a_balanced_partition_cannot_double_count_one_holder_or_alias() {
        let mut v = table();
        let mut position = v["stakeholder_positions"][1].clone();
        for field in ["shares_basic", "shares_fd"] {
            position[field] = json!(2000000);
        }
        for field in ["pct_basic", "pct_fd"] {
            position[field] = json!(20);
        }
        v["stakeholder_positions"][1] = position.clone();
        position["stakeholder"] = json!("holders/2");
        v["stakeholder_positions"]
            .as_array_mut()
            .unwrap()
            .push(position);
        assert!(!review(v, issue()).is_empty());
    }

    #[test]
    fn trigger_requires_posted_issuer_evidence_and_consistent_consideration() {
        let mut tx = issue();
        tx["price_per_share"] = json!({"amount":0.001,"currency":"USD"});
        tx["total_consideration"] = json!({"amount":4000,"currency":"USD"});
        let errors = review(table(), tx.clone());
        assert!(errors.is_empty(), "{errors:?}");
        for (pointer, value) in [
            ("/total_consideration/amount", json!(4000.01)),
            ("/total_consideration/currency", json!("EUR")),
            ("/quantity", json!(0)),
            ("/status", json!("draft")),
            ("/entity", json!("entity/other")),
            ("/stock_class_ref", json!("classes/b")),
            ("/tx_date", json!("2025-07-01")),
            ("/stakeholder_ref", Value::Null),
        ] {
            let mut row = tx.clone();
            *row.pointer_mut(pointer).unwrap() = value;
            assert!(!review(table(), row).is_empty(), "{pointer}");
        }
    }

    #[test]
    fn diluted_classes_can_include_unallocated_units() {
        let mut v = table();
        v["classes"][0]["issued_fd"] = json!(12500000);
        v["total_fd"] = json!(12500000);
        v["option_pool_unallocated_pct"] = json!(20);
        v["option_pool_unallocated_shares"] = json!(2500000);
        v["stakeholder_positions"][0]["pct_fd"] = json!(48);
        v["stakeholder_positions"][1]["pct_fd"] = json!(32);
        let errors = review(v.clone(), issue());
        assert!(errors.is_empty(), "{errors:?}");
        v["option_pool_unallocated_shares"] = json!(3000000);
        assert!(!review(v, issue()).is_empty());
    }
}
