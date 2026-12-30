use super::*;
use serde_json::{Value, json};

const ATLAS: &str = include_str!("../../../../examples/flows/close/financing.json");

fn plan() -> Financing {
    serde_json::from_str(ATLAS).unwrap()
}

fn run(input: Value) -> Result<Report, Error> {
    serde_json::from_value::<Financing>(input).unwrap().run()
}

#[test]
fn atlas_matches_independent_cash_schedule_and_cap_table() {
    let report = plan().run().unwrap();
    assert!(report.passed);
    let cash = [
        ("2026-01-01", "finance-term-draw", 30_000_000),
        ("2026-01-01", "finance-term-fee", -300_000),
        ("2026-01-31", "finance-term-interest-202601", -242_055),
        ("2026-01-31", "finance-term-principal-202601", -2_500_000),
        ("2026-02-10", "finance-seed-issue", 150_000_000),
        ("2026-02-10", "finance-seed-fee", -3_000_000),
        ("2026-02-28", "finance-term-interest-202602", -200_411),
        ("2026-02-28", "finance-term-principal-202602", -2_500_000),
        ("2026-03-31", "finance-term-interest-202603", -201_712),
        ("2026-03-31", "finance-term-principal-202603", -2_500_000),
    ];
    let mut balance = 20_000_000;
    assert_eq!(report.postings.len(), cash.len());
    for (post, (date, id, amount)) in report.postings.iter().zip(cash) {
        assert_eq!(post.entity, "entity/atlas");
        assert_eq!(post.account, "operating-usd");
        assert_eq!(post.currency, "USD");
        assert_eq!(post.date, date);
        assert_eq!(post.id, id);
        assert_eq!(post.amount, amount);
        balance += post.amount;
    }
    assert_eq!(balance, 188_555_822);
    assert_eq!(report.closing_cash, balance as u64);
    assert_eq!(report.principal, 22_500_000);
    assert_eq!(
        report
            .months
            .iter()
            .map(|m| m.closing_cash)
            .collect::<Vec<_>>(),
        [46_957_945, 191_257_534, 188_555_822]
    );
    assert_eq!(report.opening_shares, 8_000_000);
    assert_eq!(report.closing_shares, 10_000_000);
    assert_eq!(report.issuances[0].pre_money, 600_000_000);
    assert_eq!(report.issuances[0].post_money, 750_000_000);
    let founders = report
        .ownership
        .iter()
        .find(|h| h.holder == "founders")
        .unwrap();
    assert_eq!(founders.opening_bps, 9000);
    assert_eq!(founders.closing_bps, 7200);
    assert_eq!(founders.change_bps, -1800);
    assert_eq!(
        report
            .ownership
            .iter()
            .map(|h| h.closing_shares)
            .sum::<u64>(),
        report.closing_shares
    );
}

#[test]
fn conversion_extinguishes_only_remaining_principal_without_phantom_receipts() {
    let mut v: Value = serde_json::from_str(ATLAS).unwrap();
    v["events"][0]["conversion_price"] = json!(50);
    v["events"].as_array_mut().unwrap().push(json!({
        "kind":"convert", "id":"exchange", "date":"2026-03-01", "loan":"term"
    }));
    let r = run(v.clone()).unwrap();
    assert!(r.passed);
    assert_eq!(r.postings.len(), 8);
    assert_eq!(r.closing_cash, 191_257_534);
    assert_eq!(r.principal, 0);
    assert_eq!(r.closing_shares, 10_500_000);
    assert_eq!(r.issuances[1].shares, 500_000);
    assert_eq!(r.loans[0].principal_converted, 25_000_000);
    assert_eq!(r.loans[0].principal_repaid, 5_000_000);
    assert_eq!(r.issuances[1].holder, "harbor-bank");
    for (path, mutation) in [
        ("/events/2/date", json!("2026-03-02")),
        ("/events/2/loan", json!("seed")),
        ("/events/0/conversion_price", Value::Null),
        ("/events/0/conversion_price", json!(3)),
        ("/authorized_shares", json!(10_000_000)),
    ] {
        let mut bad = v.clone();
        *bad.pointer_mut(path).unwrap() = mutation;
        assert!(run(bad).is_err(), "{path}");
    }
    v["events"][2]["id"] = json!("next");
    let mut twice = v["events"][2].clone();
    twice["id"] = json!("again");
    v["events"].as_array_mut().unwrap().push(twice);
    assert!(run(v).is_err());
}

#[test]
fn shortfalls_carry_forward_before_principal_and_remain_visible_after_recovery() {
    let mut v: Value = serde_json::from_str(ATLAS).unwrap();
    v["opening_cash"] = json!(0);
    v["events"][0]["fee"] = json!(29_999_900);
    v["events"][0]["term_months"] = json!(1);
    let r = run(v.clone()).unwrap();
    let jan = &r.months[0];
    assert!(!r.passed && !jan.passed);
    assert_eq!(jan.closing_cash, 0);
    assert_eq!(jan.principal_arrears, 30_000_000);
    assert_eq!(jan.interest_arrears, 241_955);
    assert_eq!(jan.payments[0].interest_paid, 100);
    assert_eq!(jan.payments[0].principal_paid, 0);
    assert_eq!(r.postings[2].amount, -100);
    let feb = &r.months[1];
    assert_eq!(feb.payments[0].interest_paid, 241_955 + 218_630);
    assert_eq!(feb.payments[0].principal_paid, 30_000_000);
    assert_eq!(feb.principal, 0);
    assert!(feb.passed);
    assert!(r.postings.iter().all(|p| p.amount != 0));
    v["events"][0]["conversion_price"] = json!(1);
    v["events"][1] = json!({"kind":"convert", "id":"exchange", "date":"2026-02-01", "loan":"term"});
    assert!(run(v).is_err());
}

#[test]
fn leap_day_stub_and_fractional_principal_remainders() {
    let mut v: Value = serde_json::from_str(ATLAS).unwrap();
    v["start"] = json!("2024-02-01");
    v["end"] = json!("2024-04-30");
    v["events"] = json!([{
        "kind":"draw","id":"stub","date":"2024-02-29","lender":"bank",
        "amount":5475,"annual_bps":1000,"term_months":3,"fee":0
    }]);
    // One day of Actual/365 interest is exactly 1.5 cents.
    assert_eq!(
        run(v.clone()).unwrap().months[0].payments[0].interest_paid,
        2
    );
    v["events"][0]["amount"] = json!(1825);
    let r = run(v).unwrap();
    assert_eq!(r.months[0].payments[0].interest_paid, 0); // 0.5 -> even
    assert_eq!(
        r.months
            .iter()
            .map(|m| m.payments[0].principal_paid)
            .collect::<Vec<_>>(),
        [608, 608, 609]
    );
    assert_eq!(r.principal, 0);
}

#[test]
fn covenant_thresholds_are_inclusive_and_check_peak_debt() {
    let mut p = plan();
    p.covenants.minimum_cash = 46_957_945;
    p.covenants.maximum_principal = 30_000_000;
    p.monthly_burn = 46_957_945;
    p.covenants.minimum_runway_months = 1;
    assert!(p.run().unwrap().passed);
    p.covenants.minimum_cash += 1;
    assert!(!p.run().unwrap().months[0].cash_ok);
    p.covenants.minimum_cash -= 1;
    p.monthly_burn += 1;
    assert!(!p.run().unwrap().months[0].runway_ok);
    p.monthly_burn -= 1;
    p.covenants.maximum_principal -= 1;
    assert!(!p.run().unwrap().months[0].debt_ok);
}

#[test]
fn rejects_bad_identity_chronology_loan_terms_cap_and_overflow() {
    for (pointer, value) in [
        ("/entity", json!("entity/../atlas")),
        ("/account", json!("bad/account")),
        ("/currency", json!("usd")),
        ("/start", json!("2026-01-02")),
        ("/end", json!("2026-03-30")),
        ("/end", json!("2025-12-31")),
        ("/end", json!("2070-12-31")),
        ("/events/0/date", json!("2026-03-01")),
        ("/events/1/date", json!("2026-02-29")),
        ("/events/1/date", json!("2026-04-01")),
        ("/events/1/id", json!("term")),
        ("/holders/1/holder", json!("founders")),
        ("/holders/0/shares", json!(0)),
        ("/events/0/term_months", json!(0)),
        ("/events/0/annual_bps", json!(10001)),
        ("/events/0/fee", json!(30_000_000)),
        ("/events/1/fee", json!(150_000_000)),
        ("/events/1/price_per_share", json!(0)),
        ("/events/1/price_per_share", json!(MAX_AMOUNT)),
        ("/events/0/amount", json!(u64::MAX)),
        ("/opening_cash", json!(MAX_AMOUNT)),
        ("/authorized_shares", json!(9_999_999)),
        ("/monthly_burn", json!(0)),
    ] {
        let mut v: Value = serde_json::from_str(ATLAS).unwrap();
        *v.pointer_mut(pointer).unwrap() = value;
        assert!(run(v).is_err(), "{pointer}");
    }
}

#[test]
fn wire_rejects_unknown_fields_new_versions_and_fractional_units() {
    for (path, key, value) in [
        ("", "version", json!("corpospec.financing/v2")),
        ("", "opening_cash", json!(0.01)),
        ("/holders/0", "weight", json!(2)),
        ("/events/0", "annual_rate", json!(0.25)),
        ("/events/1", "loan", json!("term")),
        ("/covenants", "maximum_debt", json!(0)),
    ] {
        let mut v: Value = serde_json::from_str(ATLAS).unwrap();
        v.pointer_mut(path).unwrap()[key] = value;
        assert!(
            serde_json::from_value::<Financing>(v).is_err(),
            "{path}/{key}"
        );
    }
}

#[test]
fn same_day_draw_order_prioritizes_debt_and_cash_cannot_go_negative() {
    let mut p = plan();
    p.opening_cash = 0;
    p.covenants.minimum_cash = 0;
    p.covenants.minimum_runway_months = 0;
    p.events = ["a", "b"]
        .into_iter()
        .map(|name| Event::Draw {
            id: name.to_string(),
            date: "2026-01-31".to_string(),
            lender: name.to_string(),
            amount: 100,
            annual_bps: 0,
            term_months: 1,
            fee: 25,
            conversion_price: None,
        })
        .collect();
    for first in ["a", "b"] {
        let report = p.run().unwrap();
        assert!(!report.passed);
        assert_eq!(report.loans[0].id, first);
        assert_eq!(report.loans[0].principal_repaid, 100);
        assert_eq!(report.loans[1].principal_repaid, 50);
        assert_eq!(report.loans[1].principal_arrears, 50);
        assert_eq!(report.principal, 50);
        assert!(
            report
                .months
                .iter()
                .all(|m| m.closing_cash == 0 && m.principal_arrears == 50)
        );
        assert_eq!(report.postings.len(), 6);
        p.events.reverse();
    }
}

#[test]
fn many_loan_terms_preserve_cumulative_principal_and_match_the_cash_journal() {
    let mut p = plan();
    p.end = "2028-12-31".into();
    p.monthly_burn = 5_000_000;
    for term_months in 1..=36 {
        let amount = 100_003;
        p.events = vec![Event::Draw {
            id: "working-capital".into(),
            date: "2026-01-20".into(),
            lender: "bank".into(),
            amount,
            annual_bps: 825,
            term_months,
            fee: 123,
            conversion_price: None,
        }];
        let r = p.run().unwrap();
        assert!(r.passed);
        assert_eq!(r.principal, 0);
        let mut balance = p.opening_cash as i64;
        let mut previous_day = "";
        let mut unique = BTreeSet::new();
        for post in &r.postings {
            balance += post.amount;
            assert!(balance >= 0);
            assert!(post.date.as_str() >= previous_day);
            previous_day = &post.date;
            assert!(valid_id(&post.id) && unique.insert(&post.id));
        }
        let mut principal_paid = 0;
        for (i, month) in r.months.iter().enumerate() {
            if i < term_months as usize {
                let payment = &month.payments[0];
                assert_eq!(payment.opening_principal, amount - principal_paid);
                assert_eq!(payment.principal_due, payment.principal_paid);
                principal_paid += payment.principal_paid;
                assert_eq!(
                    principal_paid,
                    amount * (i as u64 + 1) / u64::from(term_months)
                );
            } else {
                assert!(month.payments.is_empty());
            }
            assert_eq!(month.principal, amount - principal_paid);
        }
        assert_eq!(r.loans[0].principal_repaid, amount);
        assert_eq!(r.closing_cash, balance as u64);
        assert_eq!(
            r.closing_cash + r.loans[0].interest_paid + 123,
            p.opening_cash
        );
    }
}

#[test]
fn bounds_apply_to_intermediate_balances_and_the_posting_list() {
    let mut p = plan();
    p.events.clear();
    p.authorized_shares = 7_999_999;
    assert!(p.run().is_err());
    p.authorized_shares = MAX_AMOUNT;
    p.opening_cash = 0;
    p.holders.clear();
    p.events = vec![Event::Draw {
        id: "upper-bound".into(),
        date: p.start.clone(),
        lender: "bank".into(),
        amount: MAX_AMOUNT,
        annual_bps: 10_000,
        term_months: 1,
        fee: MAX_AMOUNT - 1,
        conversion_price: None,
    }];
    let r = p.run().unwrap();
    assert_eq!(r.loans[0].interest_paid, 1);
    assert_eq!(r.loans[0].principal_arrears, MAX_AMOUNT);
    p.end = "2027-01-31".into();
    assert!(matches!(p.run(), Err(Error::Overflow))); // 13 months' unpaid interest
    p.end = "2035-12-31".into();
    p.events = (0..100)
        .map(|i| Event::Draw {
            id: format!("loan-{i}"),
            date: p.start.clone(),
            lender: "bank".into(),
            amount: 120,
            annual_bps: 0,
            term_months: 120,
            fee: 0,
            conversion_price: None,
        })
        .collect();
    assert!(matches!(
        p.run(),
        Err(Invalid("at most 10000 financing postings"))
    ));
}
