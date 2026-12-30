use corpospec_ontology::flow::{Amount, Flow, MAX_AMOUNT};
use corpospec_ontology::reconcile::{Difference, Ledger};
use serde_json::json;

fn factory() -> (Flow, Ledger) {
    let flow =
        serde_json::from_str(include_str!("../../../examples/flows/factory.json")).expect("flow");
    let ledger = serde_json::from_str(include_str!(
        "../../../examples/flows/reconcile-factory.json"
    ))
    .expect("ledger");
    (flow, ledger)
}

#[test]
fn one_invoice_may_have_multiple_independent_payments() {
    let (flow, ledger) = factory();
    let report = ledger.reconcile(&flow).expect("reconciliation");
    assert!(report.passed());
    assert_eq!(report.periods[1].recorded.inflow, 6400);
    assert_eq!(report.lines[0].recorded.len(), 2);
    assert_eq!(report.lines[0].recorded[0].id, "entry-1");
    assert_eq!(report.lines[0].recorded[1].amount, 2000);
}

#[test]
fn equal_period_totals_do_not_hide_short_over_or_reversed_payments() {
    let (flow, mut ledger) = factory();
    ledger.recorded[0].amount -= 500;
    ledger.recorded[2].amount += 500;
    let report = ledger.reconcile(&flow).expect("report");
    assert!(!report.passed());
    assert_eq!(report.periods[1].recorded, report.periods[1].projected);
    assert_eq!(report.lines[0].differences, [Difference::Amount]);
    assert_eq!(report.lines[1].differences, [Difference::Amount]);

    ledger.recorded[0].amount = -500;
    ledger.recorded[1].amount = 3700;
    let report = ledger.reconcile(&flow).expect("report");
    assert_eq!(report.lines[0].differences, [Difference::Direction]);
}

#[test]
fn timing_is_checked_for_each_split_even_when_the_total_matches() {
    let (flow, mut ledger) = factory();
    ledger.recorded[0].period = 3;
    let report = ledger.reconcile(&flow).expect("report");
    assert!(!report.passed());
    assert_eq!(report.lines[0].differences, [Difference::Timing]);
    assert_eq!(report.periods[1].recorded.inflow, 5200);
    assert_eq!(report.periods[2].recorded.inflow, 7600);
}

#[test]
fn wrong_references_produce_both_missing_and_extra_lines() {
    let (flow, mut ledger) = factory();
    ledger.recorded[2].expected_id = "unexpected".into();
    let report = ledger.reconcile(&flow).expect("report");
    assert!(!report.passed());
    assert_eq!(report.lines[1].differences, [Difference::Missing]);
    assert_eq!(
        report.lines.last().expect("extra").differences,
        [Difference::Extra]
    );
}

#[test]
fn plan_cannot_drop_equal_inflows_and_outflows_even_if_balances_match() {
    let (mut flow, mut ledger) = factory();
    let mut rule = flow.rules[1].clone();
    rule.id = "deposit".into();
    rule.limit = 1.into();
    rule.inputs = vec![rule.outputs[1].clone()];
    rule.outputs = rule.inputs.clone();
    flow.rules.push(rule);
    let report = ledger.reconcile(&flow).expect("report");
    assert!(!report.passed());
    assert_eq!(report.periods[1].projected.inflow, 9600);
    assert_eq!(report.periods[1].projected.outflow, 3200);
    assert_eq!(report.periods[1].expected.outflow, 0);
    ledger.expected.clear();
    ledger.recorded.clear();
    assert!(!ledger.reconcile(&flow).expect("empty statement").passed());
}

#[test]
fn events_post_at_start_delayed_outputs_post_on_arrival_and_facts_bind_once() {
    let source = json!({"document":"terms/customer","pointer":"/payment"});
    let flow: Flow = serde_json::from_value(json!({
        "version":"corpospec.flow/v1","id":"kit-assembly","period_unit":"day",
        "stocks":[{"id":"cash","unit":"USD-cent","opening":100}],
        "rules":[{"id":"pay","limit":1,"inputs":[{"stock":"cash","amount":100}],
            "outputs":[{"stock":"cash","amount":{"calc":[{"fact":source},{"literal":2},"mul"]}}],"delay":1}],
        "scenarios":[{"id":"regular","periods":2,"events":[{"period":1,"stock":"cash","add":source}]}]
    })).expect("flow");
    let (_, mut ledger) = factory();
    ledger.recorded.remove(0);
    for ((expected, recorded), (period, amount)) in ledger
        .expected
        .iter_mut()
        .zip(&mut ledger.recorded)
        .zip([(1, 200), (1, -100), (2, 400), (2, -100)])
    {
        expected.amount = amount;
        expected.period = period;
        recorded.amount = amount;
        recorded.period = period;
    }
    assert!(ledger.reconcile(&flow).is_err());
    let mut calls = 0;
    let report = ledger
        .reconcile_with(&flow, |_| {
            calls += 1;
            Ok(200)
        })
        .expect("report");
    assert_eq!(calls, 1);
    assert!(report.passed());
    assert_eq!(report.periods[1].projected.inflow, 400);
}

#[test]
fn malformed_scope_duplicates_and_unsafe_amounts_fail_before_reporting() {
    let (flow, ledger) = factory();
    for (field, invalid) in [
        ("/flow", json!("different")),
        ("/scenario", json!("missing")),
        ("/unit", json!("EUR")),
        ("/stock", json!("work")),
        ("/stock", json!("unknown")),
        ("/entity", json!("../company")),
        ("/expected/0/id", json!("sale-b")),
        ("/expected/0/period", json!(0)),
        ("/expected/0/amount", json!(0)),
        ("/recorded/0/period", json!(5)),
        ("/recorded/0/id", json!("entry-2")),
        ("/recorded/0/evidence", json!("other:logs/a")),
        ("/recorded/0/evidence", json!(ledger.recorded[1].evidence)),
        ("/recorded/0/amount", json!(i64::MIN)),
        ("/recorded/0/amount", json!(MAX_AMOUNT)),
        ("/recorded/0/account", json!("financials/accounts/wrong")),
        ("/recorded/0/entity", json!("entity/other")),
        ("/recorded/0/unit", json!("USD")),
    ] {
        let mut v = serde_json::to_value(&ledger).expect("serialize ledger");
        *v.pointer_mut(field).expect("field") = invalid;
        let bad: Ledger = serde_json::from_value(v).expect("ledger shape");
        assert!(bad.reconcile(&flow).is_err(), "accepted {field}");
    }
    let mut renew = flow.clone();
    renew
        .stocks
        .iter_mut()
        .find(|s| s.id == "cash")
        .expect("stock")
        .renew = true;
    assert!(ledger.reconcile(&renew).is_err());

    let mut fail = flow.clone();
    fail.scenarios[0].checks[0].min = Some(Amount::Literal(7));
    fail.scenarios[0].checks[0].max = None;
    assert!(ledger.reconcile(&fail).is_err());
}

#[test]
fn oversized_ledger_fails_before_fact_resolution() {
    let (flow, mut ledger) = factory();
    ledger.expected.resize(10_001, ledger.expected[0].clone());
    let error = ledger.reconcile(&flow).expect_err("row limit");
    assert!(error.to_string().contains("10,000"));
}
