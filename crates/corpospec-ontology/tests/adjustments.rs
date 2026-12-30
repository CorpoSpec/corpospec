use corpospec_ontology::adjustments::{Adjustments, Report};
use serde_json::{Value, json};

fn example() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/flows/group-close/adjustments.json"
    ))
    .expect("example")
}

fn run(value: Value) -> Report {
    serde_json::from_value::<Adjustments>(value)
        .expect("input")
        .run()
        .expect("schedule")
}

#[test]
fn nine_treatments_roll_to_an_independently_runnable_consolidation() {
    let result = run(example());
    assert!(result.passed);
    assert_eq!(result.before.statements.net_income, 35000);
    let s = &result.after.statements;
    assert_eq!(
        (s.cash, s.assets, s.liabilities, s.equity),
        (660000, 861000, 62000, 799000)
    );
    assert_eq!(
        (s.revenue, s.expenses, s.net_income, s.difference),
        (101000, 86600, 14400, 0)
    );
    assert_eq!(result.before.postings, result.after.postings);
    assert_eq!(result.after.eliminations.len(), 3);
    let rerun = result.adjusted.run().expect("replay");
    assert_eq!(
        serde_json::to_value(&result.after).expect("after"),
        serde_json::to_value(&rerun).expect("rerun")
    );
    assert_eq!(result.schedules.len(), 9);
    for (row, delta) in result
        .schedules
        .iter()
        .zip([31000, -27900, -4200, -17000, 500, 2000, -3000, 4000, -6000])
    {
        assert_eq!(row.after - row.before, delta);
        let journal = row.journal.as_ref().expect("nonzero");
        assert_eq!(journal.id, row.rule.id);
        assert_eq!(journal.lines.len(), 2);
        assert_eq!(journal.lines[0].amount, delta);
        assert_eq!(journal.lines[1].amount, -delta);
        assert!(journal.lines.iter().all(|l| l.posting.is_none()));
    }
    assert_eq!(result.adjusted.books[0].journals[0].id, "reverse-december");
    let reversal = result.schedules[6].reversal.as_ref().expect("next month");
    assert_eq!(reversal.date, "2026-02-01");
    assert_eq!(reversal.lines[0].amount, 3000);
    assert_eq!(reversal.lines[1].amount, -3000);
}

#[test]
fn neither_observed_trial_can_override_or_mask_the_other() {
    for (path, prior) in [
        ("/book/books/0/accounts/0/closing", true),
        ("/trials/0/balances/0/amount", false),
    ] {
        let mut raw = example();
        *raw.pointer_mut(path).expect("field") = json!(660001);
        let result = run(raw);
        assert!(!result.passed);
        assert_eq!(result.before.passed, !prior);
        assert_eq!(result.after.passed, prior);
        assert_eq!(result.after.statements.cash, 660000);
    }
}

#[test]
fn reject_unsupported_fields_wrong_roles_and_unsubstantiated_bases() {
    let mut malformed = example();
    malformed["rules"][0]["treatment"]["extra"] = json!(true);
    assert!(serde_json::from_value::<Adjustments>(malformed).is_err());
    for (path, replacement) in [
        ("/version", json!("corpospec.adjustments/v2")),
        ("/trials/0/balances/1/account", json!("bank")),
        ("/trials/1/entity", json!("entity/northstar")),
        ("/trials/1/evidence", json!("trial/foundry/raw")),
        ("/rules/0/evidence", json!("records/purchase")),
        ("/rules/1/evidence", json!("adjustments/../wear")),
        ("/rules/1/id", json!("quarter-support")),
        ("/rules/1/id", json!("earn-support")),
        ("/rules/0/income", json!("utilities")),
        ("/rules/0/balance", json!("bank")),
        ("/rules/0/treatment/total", json!(90001)),
        ("/rules/0/treatment/service_end", json!("2025-12-31")),
        ("/rules/0/treatment/service_start", json!("2026-02-01")),
        ("/rules/1/treatment/residual", json!(120001)),
        ("/rules/1/treatment/in_service", json!("2025-12-02")),
        ("/rules/2/treatment/recoverable", json!(-1)),
        ("/rules/3/treatment/in_service", json!("2026-02-29")),
        ("/rules/4/treatment/currency", json!("USD")),
        ("/rules/4/treatment/quote/as_of", json!("2026-01-30")),
        ("/rules/4/treatment/quote/denominator", json!(0)),
        (
            "/rules/4/treatment/quote/numerator",
            json!(9007199254740991_i64),
        ),
        ("/rules/4/treatment/foreign_amount", json!(i64::MIN)),
        ("/rules/5/treatment/accrued_on", json!("2026-01-01")),
        ("/rules/5/treatment/amount", json!(2001)),
        ("/rules/6/treatment/amount", json!(0)),
        ("/rules/7/treatment/remaining_units", json!(3)),
        ("/rules/7/treatment/opening_units", json!(i64::MAX)),
        ("/rules/7/treatment/cost_per_unit", json!(1000)),
        ("/rules/8/treatment/seller_cost", json!("components")),
        ("/rules/8/treatment/units", json!(3)),
        ("/rules/8/treatment/link", json!("lot-payable")),
        ("/rules/8/treatment/remaining_units", json!(11)),
    ] {
        let mut raw = example();
        *raw.pointer_mut(path).expect("field") = replacement;
        if let Ok(plan) = serde_json::from_value::<Adjustments>(raw) {
            assert!(plan.run().is_err(), "accepted {path}");
        }
    }
}

#[test]
fn checks_dedicated_controls_and_evidence_even_for_zero_entries() {
    let mut raw = example();
    raw["rules"][2]["treatment"]["recoverable"] = json!(200000);
    raw["trials"][0]["balances"][5]["amount"] = json!(64200);
    raw["trials"][0]["balances"][7]["amount"] = json!(0);
    let result = run(raw.clone());
    assert!(result.passed);
    assert!(result.schedules[2].journal.is_none());
    let mut duplicate = raw["rules"][2].clone();
    duplicate["id"] = json!("second");
    duplicate["evidence"] = json!("adjustments/second");
    raw["rules"].as_array_mut().unwrap().push(duplicate);
    assert!(
        serde_json::from_value::<Adjustments>(raw)
            .unwrap()
            .run()
            .is_err()
    );
}

#[test]
fn dates_use_inclusive_windows_and_cumulative_rounding_including_leap_day() {
    // The original license was paid for before opening. Recognition starts
    // on January 31, over 32 days. 60,000 / 32 is exactly 1,875.
    let mut raw = example();
    raw["rules"][3]["treatment"]["in_service"] = json!("2026-01-31");
    raw["rules"][3]["treatment"]["through"] = json!("2026-03-03");
    raw["trials"][0]["balances"][8]["amount"] = json!(58125);
    raw["trials"][0]["balances"][9]["amount"] = json!(1875);
    let report = run(raw);
    assert!(report.passed);
    let mut leap = example();
    // From Jan 1 2026 through Mar 1 2028 inclusive: 791 days.
    leap["rules"][0]["treatment"]["service_end"] = json!("2028-03-01");
    let report = run(leap);
    match report.schedules[0].calculation {
        corpospec_ontology::adjustments::Calculation::StraightLine {
            total_days,
            elapsed_through,
            recognized_through,
            ..
        } => assert_eq!(
            (total_days, elapsed_through, recognized_through),
            (791, 31, 3527)
        ),
        _ => panic!("expected a straight line"),
    }
    // Late funding cannot masquerade as an advance available at service start.
    let mut late = example();
    late["book"]["books"][0]["journals"][0]["date"] = json!("2026-01-02");
    assert!(
        serde_json::from_value::<Adjustments>(late)
            .unwrap()
            .run()
            .is_err()
    );
}

#[test]
fn remeasurement_rounds_ties_to_even_and_respects_payable_direction() {
    for (n, expected, error) in [(21001, 10500, -10000), (21003, 10502, 10000)] {
        let mut raw = example();
        let quote = &mut raw["rules"][4]["treatment"]["quote"];
        quote["numerator"] = json!(n);
        quote["denominator"] = json!(20000);
        raw["trials"][0]["balances"][10]["amount"] = json!(expected);
        raw["trials"][0]["balances"][11]["amount"] = json!(10500 - expected);
        let result = run(raw);
        assert!(result.passed);
        assert_eq!(result.schedules[4].after, expected);
        match result.schedules[4].calculation {
            corpospec_ontology::adjustments::Calculation::Remeasure { rounding_numerator } => {
                assert_eq!(rounding_numerator, error)
            }
            _ => panic!("expected FX"),
        }
    }
    let mut raw = example();
    let accounts = &mut raw["book"]["books"][0]["accounts"];
    accounts[10]["kind"] = json!("liability");
    for column in ["opening", "closing"] {
        accounts[10][column] = json!(-10500);
        accounts[2][column] = json!(-763600);
    }
    raw["trials"][0]["balances"][2]["amount"] = json!(-763600);
    raw["trials"][0]["balances"][10]["amount"] = json!(-11000);
    raw["trials"][0]["balances"][11]["amount"] = json!(500);
    let report = run(raw);
    assert!(report.passed);
    assert_eq!(report.after.statements.net_income, 13400);
}

#[test]
fn forbid_inconsistent_fx_even_if_rounding_hides_the_difference() {
    let mut raw = example();
    let mut extra = raw["rules"][4].clone();
    extra["id"] = json!("second-euro");
    extra["evidence"] = json!("reviews/second-euro");
    extra["balance"] = json!("second-invoice");
    extra["treatment"]["quote"]["evidence"] = json!("quotes/second-euro");
    extra["treatment"]["quote"]["numerator"] = json!(1100000);
    extra["treatment"]["quote"]["denominator"] = json!(1000000);
    raw["rules"].as_array_mut().unwrap().push(extra);
    let accounts = &mut raw["book"]["books"][0]["accounts"];
    accounts[2]["opening"] = json!(-795600);
    accounts[2]["closing"] = json!(-795600);
    accounts
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"second-invoice","kind":"asset","opening":11000,"closing":11000}));
    let observed = &mut raw["trials"][0]["balances"];
    observed[2]["amount"] = json!(-795600);
    observed
        .as_array_mut()
        .unwrap()
        .push(json!({"account":"second-invoice","amount":11000}));
    assert!(run(raw.clone()).passed);
    raw["rules"][9]["treatment"]["quote"]["numerator"] = json!(1100001);
    assert!(
        serde_json::from_value::<Adjustments>(raw)
            .unwrap()
            .run()
            .is_err()
    );
}

#[test]
fn preserve_cost_evidence_across_the_inventory_worksheet() {
    // A normal closing stock with an unrelated credit leaves the book
    // balanced, but cannot establish the inventory cost reclassification.
    let mut raw = example();
    let parent = &mut raw["book"]["books"][0];
    parent["journals"][5]["lines"][1]["account"] = json!("utilities");
    parent["accounts"][20]["closing"] = json!(0);
    parent["accounts"][14]["closing"] = json!(-20000);
    let program = serde_json::from_value::<Adjustments>(raw).unwrap();
    assert!(program.book.run().unwrap().passed);
    assert!(program.run().is_err());
    // Using a seller liability as the stock credited on shipment is
    // impossible even when the same net production cost is reported.
    let mut raw = example();
    raw["book"]["books"][1]["accounts"][0]["kind"] = json!("liability");
    let program = serde_json::from_value::<Adjustments>(raw).unwrap();
    assert!(program.book.run().unwrap().passed);
    assert!(program.run().is_err());
}

#[test]
fn prior_recognition_and_the_final_cent_survive_a_period_boundary() {
    // A 90,001 cent Dec-Jan contract was funded in December. At the
    // halfway point 45,000.5 rounds to 45,000, leaving 45,001 to earn.
    let mut raw = example();
    raw["rules"][0]["treatment"] = json!({
        "type":"deferred_revenue", "total":90001,
        "service_start":"2025-12-01", "service_end":"2026-01-31"
    });
    let book = &mut raw["book"]["books"][0];
    book["journals"].as_array_mut().unwrap().remove(0);
    for (i, opening, closing) in [
        (0, 590001, 660001),
        (2, -829600, -829600),
        (3, -45001, -45001),
    ] {
        book["accounts"][i]["opening"] = json!(opening);
        book["accounts"][i]["closing"] = json!(closing);
    }
    let balances = &mut raw["trials"][0]["balances"];
    for (i, amount) in [(0, 660001), (2, -829600), (3, 0), (4, -45001)] {
        balances[i]["amount"] = json!(amount);
    }
    let result = run(raw);
    assert!(result.passed);
    assert_eq!(result.schedules[0].before, -45001);
    assert_eq!(result.schedules[0].after, 0);
}

#[test]
fn compare_foreign_books_using_exact_ratios_before_translation() {
    let mut book: Value = serde_json::from_str(include_str!(
        "../../../examples/flows/close/consolidation.json"
    ))
    .unwrap();
    let subsidiary = &mut book["books"][1];
    subsidiary["accounts"].as_array_mut().unwrap().extend([
        json!({"id":"invoice","kind":"asset","opening":9950,"closing":9950}),
        json!({"id":"deposit","kind":"liability","opening":-9950,"closing":-9950}),
        json!({"id":"exchange","kind":"expense","opening":0,"closing":0}),
    ]);
    let trials = book["books"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let rows = b["accounts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| {
                    let amount = match a["id"].as_str().unwrap() {
                        "invoice" => 10000,
                        "exchange" => -50,
                        _ => a["closing"].as_i64().unwrap(),
                    };
                    json!({"account":a["id"],"amount":amount})
                })
                .collect::<Vec<_>>();
            json!({"entity":b["entity"],"evidence":format!("adjusted/trial-{i}"),"balances":rows})
        })
        .collect::<Vec<_>>();
    let mut plan = json!({
        "version":"corpospec.adjustments/v1","book":book,"trials":trials,
        "rules":[{"id":"fx","entity":"entity/atlas-eu","evidence":"reviews/fx",
            "income":"exchange","balance":"invoice","treatment":{
                "type":"remeasurement","currency":"USD","foreign_amount":11000,
                "quote":{"as_of":"2026-03-31","numerator":1000000,"denominator":1100000,"evidence":"quotes/inverse"}
            }}]
    });
    let report = run(plan.clone());
    assert!(report.passed);
    assert_eq!(
        report.after.statements.net_income - report.before.statements.net_income,
        55
    );
    plan["rules"][0]["treatment"]["quote"]["numerator"] = json!(1000001);
    assert!(
        serde_json::from_value::<Adjustments>(plan)
            .unwrap()
            .run()
            .is_err()
    );
}

#[test]
fn reject_early_inventory_and_mismatched_internal_shipment_dates() {
    for (book, journal, date) in [
        (0, 5, "2026-01-01"), // Buyer records stock before receiving it.
        (1, 0, "2026-01-31"), // Seller invoice differs from the purchase.
        (1, 1, "2026-01-31"), // Seller delays the cost release.
    ] {
        let mut raw = example();
        let entries = raw["book"]["books"][book]["journals"]
            .as_array_mut()
            .unwrap();
        entries[journal]["date"] = json!(date);
        entries.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
        let plan = serde_json::from_value::<Adjustments>(raw).unwrap();
        assert!(plan.book.run().unwrap().passed);
        assert!(plan.run().is_err(), "book {book}, journal {journal}");
    }
}

#[test]
fn compare_gross_daily_shipments_even_when_period_totals_match() {
    let mut raw = example();
    for (book, journal, first) in [(0, 1, 20000), (1, 0, 20000), (1, 1, 14000)] {
        let entries = raw["book"]["books"][book]["journals"]
            .as_array_mut()
            .unwrap();
        let mut later = entries[journal].clone();
        later["id"] = json!(format!("part-{book}-{journal}"));
        later["evidence"] = json!(format!("records/part-{book}-{journal}"));
        later["date"] = json!("2026-01-06");
        for i in 0..2 {
            let amount = entries[journal]["lines"][i]["amount"].as_i64().unwrap();
            let initial = amount.signum() * first;
            entries[journal]["lines"][i]["amount"] = json!(initial);
            later["lines"][i]["amount"] = json!(amount - initial);
        }
        entries.push(later);
        entries.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
    }
    assert!(run(raw.clone()).passed);
    let entries = raw["book"]["books"][1]["journals"].as_array_mut().unwrap();
    for (i, amount) in [(0, 15000), (2, 35000)] {
        entries[i]["lines"][0]["amount"] = json!(amount);
        entries[i]["lines"][1]["amount"] = json!(-amount);
    }
    let plan = serde_json::from_value::<Adjustments>(raw).unwrap();
    assert!(plan.book.run().unwrap().passed);
    assert!(plan.run().is_err());
}
