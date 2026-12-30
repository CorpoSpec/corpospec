use corpospec_ontology::{expansion::*, flow::MAX_AMOUNT};

const PLAN: &str = include_str!("../../../examples/flows/close/expansion.json");
fn plan() -> Expansion {
    serde_json::from_str(PLAN).unwrap()
}

#[test]
fn atlas_transfers_surplus_once_and_keeps_alternatives_separate() {
    let report = plan().run().unwrap();
    assert!(report.passed);
    let rows = &report.scenarios;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].contribution, 700_000);
    assert_eq!(rows[0].closing_cash, 1_100_000);
    assert_eq!(rows[0].receipts, 653_400);
    assert_eq!(rows[1].receipts, 0);
    assert_eq!(rows[1].closing_cash, 1_700_000);
    assert!(!rows[2].passed);
    let entries: Vec<_> = report
        .postings
        .iter()
        .map(|p| (p.id.as_str(), p.amount))
        .collect();
    assert_eq!(
        entries,
        [
            ("eu-q1-sales", 1_100_000),
            ("eu-q1-tax", -100_000),
            ("eu-q1-processor", -25_000),
            ("eu-q1-cost", -275_000),
            ("eu-q1-fx-fee", -6_000),
            ("eu-q1-remit", -594_000),
            ("eu-q1-receipt", 653_400)
        ]
    );
    assert!(report.postings.iter().all(|p| p.date == "2026-03-31"));
    assert_eq!(report.postings[6].account, "operating-usd");
    assert_eq!(report.postings[0].entity, "entity/atlas-eu");
    let mut p = plan();
    p.selected = "slow".into();
    let r = p.run().unwrap();
    assert!(!r.passed && r.postings.is_empty());
    assert_eq!(r.scenarios[2].holds.len(), 2);
}

#[test]
fn missing_renewal_days_and_future_approvals_fail_closed() {
    let mut p = plan();
    p.gates[0].windows[1].from = "2026-03-02".into();
    let report = p.run().unwrap();
    assert!(!report.passed && report.postings.is_empty());
    assert!(report.scenarios[0].holds[0].contains("service-readiness"));
    let mut p = plan();
    p.gates[1].windows[0].approved_on = "2026-01-02".into();
    let r = p.run().unwrap();
    assert!(!r.passed);
    assert!(
        !r.scenarios[2]
            .holds
            .iter()
            .any(|s| s.contains("customer-tax-review"))
    );
    let mut p = plan();
    p.gates[2].windows.clear();
    assert!(!p.run().unwrap().passed);
    p.selected = "retain".into();
    let r = p.run().unwrap();
    assert!(r.passed);
    assert_eq!(r.postings.len(), 4);
}

#[test]
fn reject_tampered_scope_evidence_and_unbounded_amounts() {
    fn bad(change: impl FnOnce(&mut Expansion)) {
        let mut p = plan();
        change(&mut p);
        assert!(p.run().is_err());
    }
    bad(|p| p.local.entity = p.parent.entity.clone());
    bad(|p| p.local.currency = p.parent.currency.clone());
    bad(|p| p.parent.currency = "usd".into());
    bad(|p| p.periods[0].from = "2026-02-29".into());
    bad(|p| p.periods[0].quote.as_mut().unwrap().denominator = 0);
    bad(|p| p.periods[0].quote.as_mut().unwrap().to_currency = "CHF".into());
    bad(|p| p.periods[0].quote.as_mut().unwrap().valid_through = "2026-03-30".into());
    bad(|p| p.periods[0].quote.as_mut().unwrap().evidence = p.policy.evidence.clone());
    bad(|p| p.periods[0].quote.as_mut().unwrap().numerator = MAX_AMOUNT);
    bad(|p| p.periods[0].quote.as_mut().unwrap().denominator = MAX_AMOUNT);
    bad(|p| p.periods[0].price = MAX_AMOUNT);
    bad(|p| p.policy.opening_orders = MAX_AMOUNT);
    bad(|p| p.policy.processor_bps = 10001);
    bad(|p| p.policy.before.rate_bps = 1);
    bad(|p| p.scenarios[0].remit_bps = 10001);
    bad(|p| p.scenarios[1].id = p.selected.clone());
    bad(|p| p.scenarios[2].orders[0].period = "other".into());
    bad(|p| p.gates.clear());
    bad(|p| p.gates[0].owner = "../foreign".into());
    bad(|p| p.selected = "other".into());
    assert!(
        serde_json::from_str::<Expansion>(
            &PLAN.replace("\"numerator\":", "\"extra\": 9, \"numerator\":")
        )
        .is_err()
    );
}

#[test]
fn crossing_in_second_period_changes_tax_and_gates_without_repricing_first() {
    let mut p = plan();
    p.selected = "retain".into();
    p.scenarios.retain(|s| s.id == p.selected);
    p.scenarios[0].orders = vec![
        Orders {
            period: "early".into(),
            quantity: 50,
        },
        Orders {
            period: "late".into(),
            quantity: 50,
        },
    ];
    p.gates[1].windows[0].from = "2026-03-01".into();
    p.policy.after.treatment = Treatment::Inclusive;
    p.policy.sales_threshold = None;
    p.policy.opening_orders = 50;
    let period = &mut p.periods[0];
    period.quote = None;
    period.price = 11_000;
    period.id = "early".into();
    period.through = "2026-02-28".into();
    let mut march = period.clone();
    march.id = "late".into();
    march.from = "2026-03-01".into();
    march.through = "2026-03-31".into();
    p.periods.push(march);
    let r = p.run().unwrap();
    assert!(r.passed);
    let steps = &r.scenarios[0].periods;
    assert!(!steps[0].registered && steps[1].registered);
    assert_eq!((steps[0].tax, steps[1].tax), (0, 50_000));
    assert_eq!(steps[1].gross_receipts, 550_000);
    assert_eq!(steps[1].processor, 12_500);
    assert_eq!(steps[1].cumulative_sales, 1_100_000);
    assert_eq!(steps[1].cumulative_orders, 150);
    assert_eq!(steps[1].closing_cash, 1_675_000);
    assert_eq!(r.postings.iter().map(|p| p.amount).sum::<i64>(), 675_000);
    p.periods[1].from = "2026-03-02".into();
    assert!(p.run().is_err());
    p.periods[1].from = "2026-02-28".into();
    assert!(p.run().is_err());
}

#[test]
fn round_order_tax_and_fx_to_even_but_never_exceed_remittance_limit() {
    let mut p = plan();
    p.scenarios.truncate(1);
    let s = &mut p.scenarios[0];
    s.orders[0].quantity = 1;
    s.reserve = 0;
    s.remit_bps = 7500;
    s.minimum_receipts = 0;
    s.minimum_contribution = 0;
    p.policy.opening_cash = 0;
    p.policy.sales_threshold = Some(0);
    p.policy.processor_bps = 0;
    p.policy.per_order_fee = 0;
    p.policy.fx_fee_bps = 0;
    let period = &mut p.periods[0];
    period.price = 5;
    period.unit_cost = 0;
    period.fixed_cost = 0;
    let q = period.quote.as_mut().unwrap();
    q.numerator = 1;
    q.denominator = 2;
    let r = p.run().unwrap();
    assert!(r.passed);
    let line = &r.scenarios[0].periods[0];
    assert_eq!(
        (
            line.tax,
            line.remitted,
            line.parent_receipt,
            line.closing_cash
        ),
        (0, 3, 2, 2)
    );
    let up: Vec<_> = line
        .rounding
        .iter()
        .map(|a| (a.item, a.rounded_up))
        .collect();
    assert_eq!(
        up,
        [
            (Calculation::OrderTax, false),
            (Calculation::RemittanceLimit, false),
            (Calculation::ParentReceipt, true)
        ]
    );
    p.periods[0].price = 15;
    assert_eq!(p.run().unwrap().scenarios[0].periods[0].tax, 2);
    p.periods[0].quote = None;
    assert!(p.run().is_err());
    p.parent.currency = p.local.currency.clone();
    let r = p.run().unwrap();
    let line = &r.scenarios[0].periods[0];
    assert_eq!(line.remitted, line.parent_receipt);
    assert_eq!(r.postings.iter().map(|e| e.amount).sum::<i64>(), 15);
}

#[test]
fn late_approval_cannot_fill_a_gap_or_hide_an_earlier_loss() {
    let mut p = plan();
    p.reviewed_on = "2026-03-30".into();
    p.gates[2].windows[0].approved_on = "2026-03-31".into();
    let r = p.run().unwrap();
    assert_eq!(r.readiness[2].first_missing.as_deref(), Some("2026-03-31"));
    assert!(!r.passed && r.postings.is_empty());
    p.gates[2].windows[0].approved_on = "2026-03-30".into();
    p.gates[0].windows[0].through = "2026-03-05".into();
    assert!(p.run().unwrap().passed);
    p.scenarios[0].orders[0].quantity = 0;
    p.scenarios[0].minimum_contribution = -100_000;
    p.scenarios[0].minimum_receipts = 0;
    let r = p.run().unwrap();
    assert_eq!(r.scenarios[0].contribution, -75_000);
    assert_eq!(r.scenarios[0].closing_cash, 925_000);
    assert!(r.scenarios[0].holds[0].contains("reserve"));
    assert!(!r.passed && r.postings.is_empty());
}
