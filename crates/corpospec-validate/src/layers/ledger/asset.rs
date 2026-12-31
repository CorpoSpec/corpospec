//! Validate each declared fixed-asset period on its own merits. Partial
//! schedules can start mid-life and omit intervening periods.
use super::{Check, Index, add, amount, list, require, text};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Allocations<'a> = BTreeMap<(&'a str, &'a str), i128>;

fn in_currency(value: &Value, currency: &str) -> Check<i128> {
    require(
        value["currency"] == currency,
        "use the asset's carrying currency throughout its schedule",
    )?;
    amount(&value["amount"])
}

fn owner(index: &Index<'_>, asset: &Value, record: &Value) -> Check {
    require(
        std::ptr::eq(
            index.target(asset, "entity", "entity")?,
            index.target(record, "entity", "entity")?,
        ),
        "the accounting period, chart and journal must belong to the asset owner",
    )
}

// A consolidated posting can serve several assets. Its gross amount is
// an upper bound, not proof of attribution. Use original-currency legs
// only when the journal actually supplies them. The journal check verifies FX.
fn capacity(journal: &Value, currency: &str) -> Check<i128> {
    let (mut debits, mut credits) = (0, 0);
    for line in list(journal, "lines") {
        let debit = !line["debit"].is_null();
        let value = if journal["currency"] == currency {
            amount(&line[if debit { "debit" } else { "credit" }])?
        } else if line["original_currency"] == currency {
            amount(&line["original_amount"])?
        } else {
            continue;
        };
        let total = if debit { &mut debits } else { &mut credits };
        *total = add(*total, value)?;
    }
    // A native amount may appear on only one side of the converted posting.
    require(
        debits.max(credits) > 0,
        "linked journal lacks the asset currency",
    )?;
    Ok(debits.max(credits))
}

fn posting<'a>(
    index: &Index<'a>,
    asset: &'a Value,
    row: &Value,
    period: Option<&Value>,
    charge: i128,
    allocations: &mut Allocations<'a>,
) -> Check {
    if row["gl_entry"].is_null() {
        return Ok(());
    }
    let journal = index.target(row, "gl_entry", "journal")?;
    owner(index, asset, journal)?;
    let id = text(journal, "id");
    let date = text(journal, "effective_date");
    let booked = index.period(journal, date)?;
    require(
        journal["status"] == "posted"
            && !index.reversals.contains_key(id)
            && date >= text(asset, "acquired_at")
            && match period {
                Some(p) => std::ptr::eq(booked, p),
                None => (text(booked, "start")..=text(booked, "end")).contains(&text(row, "date")),
            },
        "gl_entry needs an unreversed posting in the matching asset period",
    )?;
    let currency = text(&asset["acquisition_cost"], "currency");
    use std::collections::btree_map::Entry;
    let remaining = match allocations.entry((id, currency)) {
        Entry::Vacant(slot) => slot.insert(capacity(journal, currency)?),
        Entry::Occupied(slot) => slot.into_mut(),
    };
    require(
        charge.abs() <= *remaining,
        "asset charges exceed the linked journal amount",
    )?;
    *remaining -= charge.abs();
    Ok(())
}

pub(super) fn check<'a>(
    index: &Index<'a>,
    asset: &'a Value,
    allocations: &mut Allocations<'a>,
) -> Check {
    let acquired = text(asset, "acquired_at");
    let disposed = asset["disposed_at"].as_str().unwrap_or("9999-12-31");
    require(
        acquired <= disposed,
        "asset disposal occurs before acquisition",
    )?;
    let currency = text(&asset["acquisition_cost"], "currency");
    let cost = amount(&asset["acquisition_cost"]["amount"])?;
    let salvage = if asset["salvage_value"].is_null() {
        0
    } else {
        in_currency(&asset["salvage_value"], currency)?
    };
    require(
        (0..=cost).contains(&salvage)
            && asset["useful_life_months"].as_i64().is_none_or(|n| n >= 0),
        "asset cost, salvage value and useful life must be nonnegative and salvage cannot exceed cost",
    )?;

    for field in ["gl_account_asset", "gl_account_depreciation"] {
        if !asset[field].is_null() {
            owner(index, asset, index.target(asset, field, "coa")?)?;
        }
    }
    for event in list(asset, "impairment_events") {
        require(
            (acquired..=disposed).contains(&text(event, "date")),
            "impairment is outside the asset lifetime",
        )?;
        let charge = in_currency(&event["amount"], currency)?;
        posting(index, asset, event, None, charge, allocations)?;
    }
    let mut periods = BTreeSet::new();
    let mut last_end = "";
    for row in list(asset, "schedule") {
        let p = index.target(row, "period", "accounting-period")?;
        owner(index, asset, p)?;
        let (start, end) = (text(p, "start"), text(p, "end"));
        require(
            periods.insert(text(p, "id")),
            "duplicate period in the asset schedule",
        )?;
        require(
            start <= disposed && acquired <= end,
            "depreciation period is outside the asset lifetime",
        )?;
        // The SDK exposes the final row as the current carrying amount.
        require(
            last_end <= end,
            "asset periods must be in chronological order",
        )?;
        last_end = end;
        let expense = in_currency(&row["depreciation"], currency)?;
        let accumulated = in_currency(&row["accumulated"], currency)?;
        let carrying = in_currency(&row["net_book_value"], currency)?;
        require(
            (0..=accumulated).contains(&expense) && accumulated <= cost - salvage,
            "depreciation must fit accumulated depreciation and acquisition cost less salvage",
        )?;
        // A separate impairment can lower the carrying value. Do not
        // reconstruct a complete history or infer a depreciation method.
        require(
            (0..=cost - accumulated).contains(&carrying),
            "net book value must fit the remaining asset cost",
        )?;
        posting(index, asset, row, Some(p), expense, allocations)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Record, validate};
    use serde_json::{Value, json};

    type Row = (&'static str, &'static str, Value);
    fn fixture() -> Vec<Row> {
        vec![
            (
                "fixed-asset",
                "assets/mill.yaml",
                json!({
                    "id":"assets/mill","entity":"entity/company", "acquired_at":"2024-06-01",
                    "acquisition_cost":{"currency":"USD","amount":48000},
                    "salvage_value":{"currency":"USD","amount":6000},
                    "useful_life_months":84, "depreciation_method":"straight_line",
                    "schedule":[{"period":"periods/may",
                        "depreciation":{"currency":"USD","amount":500},
                        "accumulated":{"currency":"USD","amount":12000},
                        "net_book_value":{"currency":"USD","amount":36000}}]
                }),
            ),
            (
                "accounting-period",
                "periods/may.yaml",
                json!({
                    "id":"books/may","entity":"entity/plant","kind":"month",
                    "start":"2026-05-01","end":"2026-05-31","status":"open"
                }),
            ),
            (
                "entity",
                "entity/company.yaml",
                json!({"id":"entity/plant"}),
            ),
            ("entity", "entity/other.yaml", json!({"id":"entity/other"})),
        ]
    }
    fn issues(rows: &[Row]) -> String {
        let docs: Vec<_> = rows
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect();
        let mut errors = Vec::new();
        validate(&docs, &mut errors);
        errors.join("\n")
    }

    #[test]
    fn acquisition_and_disposal_can_share_a_period_but_must_overlap_it() {
        let mut rows = fixture();
        assert_eq!(issues(&rows), "");
        rows[0].2["acquired_at"] = json!("2026-06-01");
        assert!(issues(&rows).contains("asset lifetime"));
        rows[0].2["acquired_at"] = json!("2026-05-10");
        rows[0].2["disposed_at"] = json!("2026-05-15");
        assert_eq!(issues(&rows), "");
        rows[0].2["disposed_at"] = json!("2026-05-09");
        assert!(issues(&rows).contains("before acquisition"));
        rows[0].2["acquired_at"] = json!("2024-06-01");
        rows[0].2["disposed_at"] = json!("2026-04-30");
        assert!(issues(&rows).contains("asset lifetime"));
    }

    #[test]
    fn dates_cannot_substitute_for_owner_or_unambiguous_period_identity() {
        let mut rows = fixture();
        rows[1].2["entity"] = json!("entity/other");
        assert!(issues(&rows).contains("asset owner"));
        let mut rows = fixture();
        let mut duplicate = rows[0].2["schedule"][0].clone();
        duplicate["period"] = json!("books/may");
        rows[0].2["schedule"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        assert!(issues(&rows).contains("duplicate"));
        let mut rows = fixture();
        rows.push((
            "accounting-period",
            "periods/other.yaml",
            json!({
                "id":"periods/may","entity":"entity/company","kind":"month",
                "start":"2026-04-01","end":"2026-04-30","status":"open"
            }),
        ));
        assert!(issues(&rows).contains("one local record"));
        let mut rows = fixture();
        rows.push((
            "entity",
            "entity/third.yaml",
            json!({"id":"entity/company"}),
        ));
        assert!(issues(&rows).contains("one local record"));
    }

    #[test]
    fn amounts_cannot_cross_the_cost_or_currency_boundaries() {
        for (path, value) in [
            ("/schedule/0/depreciation/currency", json!("EUR")),
            ("/schedule/0/net_book_value/currency", json!("EUR")),
            ("/schedule/0/accumulated/currency", json!("EUR")),
            ("/salvage_value/currency", json!("EUR")),
            ("/salvage_value/amount", json!(49000)),
            ("/schedule/0/net_book_value/amount", json!(36000.01)),
            ("/schedule/0/net_book_value/amount", json!(-1)),
            ("/schedule/0/accumulated/amount", json!(499)),
            ("/useful_life_months", json!(-2)),
        ] {
            let mut rows = fixture();
            *rows[0].2.pointer_mut(path).unwrap() = value;
            assert!(issues(&rows).contains("assets/mill"), "{path}");
        }
        let mut rows = fixture();
        rows[0].2["schedule"][0]["net_book_value"]["amount"] = json!(5000);
        rows[0].2["schedule"][0]["accumulated"]["amount"] = json!(43000);
        assert!(issues(&rows).contains("salvage"));
    }

    fn posted() -> Vec<Row> {
        let mut rows = fixture();
        rows[0].2["gl_account_asset"] = json!("ledger/chart");
        rows[0].2["schedule"][0]["gl_entry"] = json!("ledger/depreciation");
        rows.push((
            "coa",
            "ledger/chart.yaml",
            json!({
                "id":"ledger/chart","entity":"entity/company","currency":"USD",
                "effective_from":"2024-01-01","accounts":[]
            }),
        ));
        rows.push((
            "journal",
            "ledger/posted.yaml",
            json!({
                "id":"ledger/depreciation","entity":"entity/plant","status":"posted",
                "source":"depreciation","period":"books/may","effective_date":"2026-05-31",
                "posted_at":"2026-06-02","currency":"USD","lines":[
                    {"account":"ledger/chart","debit":500},{"account":"ledger/chart","credit":500}
                ]
            }),
        ));
        rows
    }

    #[test]
    fn linked_charges_need_the_owners_period_and_unreversed_posting() {
        let mut rows = posted();
        assert_eq!(issues(&rows), "");
        for (i, key, change, reason) in [
            (4, "entity", "entity/other", "asset owner"),
            (5, "entity", "entity/other", "asset owner"),
            (5, "status", "draft", "unreversed"),
            (5, "status", "reversed", "unreversed"),
        ] {
            let mut bad = rows.clone();
            bad[i].2[key] = json!(change);
            assert!(issues(&bad).contains(reason), "{key}");
        }
        rows.push((
            "accounting-period",
            "periods/q2.yaml",
            json!({
                "id":"books/q2","kind":"quarter","entity":"entity/plant",
                "start":"2026-04-01","end":"2026-06-30","status":"open"
            }),
        ));
        rows[5].2["period"] = json!("books/q2");
        assert!(issues(&rows).contains("matching asset period"));
    }

    #[test]
    fn a_shared_posting_cannot_pay_for_the_same_charge_twice_under_an_alias() {
        let mut rows = posted();
        let mut second = rows[0].2.clone();
        second["id"] = json!("assets/second");
        second["schedule"][0]["gl_entry"] = json!("ledger/posted");
        rows.push(("fixed-asset", "assets/second.yaml", second));
        assert!(issues(&rows).contains("charges exceed"));
        rows[5].2["lines"][0]["debit"] = json!(1000);
        rows[5].2["lines"][1]["credit"] = json!(1000);
        assert_eq!(issues(&rows), "");
    }

    #[test]
    fn foreign_currency_journals_must_show_the_original_amount() {
        let mut rows = posted();
        rows[4].2["currency"] = json!("EUR");
        rows[5].2["currency"] = json!("EUR");
        assert!(issues(&rows).contains("lacks the asset currency"));
        rows[5].2["lines"][0] = json!({
            "account":"ledger/chart","debit":500,"original_amount":625,
            "original_currency":"USD","fx_rate":0.8
        });
        assert_eq!(issues(&rows), "");
        rows[0].2["impairment_events"] = json!([{
            "date":"2026-05-15","amount":{"currency":"USD","amount":125},
            "reason":"damage","gl_entry":"ledger/posted"
        }]);
        rows[0].2["schedule"][0]["net_book_value"]["amount"] = json!(35875);
        assert_eq!(issues(&rows), "");
        rows[0].2["impairment_events"][0]["date"] = json!("2026-04-15");
        assert!(issues(&rows).contains("matching asset period"));
    }

    #[test]
    fn sparse_depreciation_and_a_separate_impairment_are_valid() {
        let mut rows = fixture();
        rows.push((
            "accounting-period",
            "periods/aug.yaml",
            json!({
                "id":"books/aug","kind":"month","entity":"entity/plant",
                "start":"2026-08-01","end":"2026-08-31","status":"open"
            }),
        ));
        let asset = &mut rows[0].2;
        asset["impairment_events"] = json!([{
            "date":"2026-07-14","amount":{"currency":"USD","amount":2000},"reason":"damage"
        }]);
        asset["schedule"].as_array_mut().unwrap().push(json!({
            "period":"books/aug","depreciation":{"currency":"USD","amount":400},
            "accumulated":{"currency":"USD","amount":13400},
            "net_book_value":{"currency":"USD","amount":32600}
        }));
        assert_eq!(issues(&rows), "");
        rows[0].2["impairment_events"][0]["date"] = json!("2024-05-31");
        assert!(issues(&rows).contains("impairment"));
        rows[0].2["impairment_events"][0]["date"] = json!("2026-07-14");
        rows[0].2["schedule"].as_array_mut().unwrap().reverse();
        assert!(issues(&rows).contains("chronological"));
    }
}
