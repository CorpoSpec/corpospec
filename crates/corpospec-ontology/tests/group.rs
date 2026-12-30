use corpospec_ontology::{flow::MAX_AMOUNT, group::Group};
use serde_json::{Value, json};

fn source() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/flows/group-distribution.json"
    ))
    .expect("valid example")
}

fn load(v: Value) -> Group {
    serde_json::from_value(v).expect("group")
}

#[test]
fn each_transfer_settles_goods_and_cash_together_without_creating_group_revenue() {
    let report = load(source()).run().expect("group report");
    assert!(report.passed());
    assert_eq!(report.runs.len(), 2);
    for (run, opening, trades) in [
        (&report.runs[0], 5, [1, 2, 1]),
        (&report.runs[1], 6, [2, 2, 0]),
    ] {
        let mut delivered = 0;
        assert_eq!(run.periods.len(), 3);
        for (day, batches) in run.periods.iter().zip(trades) {
            let at_start = delivered;
            delivered += batches;
            let tx = &day.transfers[0];
            assert_eq!(tx.batches, batches);
            assert_eq!(tx.sent["kits"], batches);
            assert_eq!(tx.received["cash"], 3 * batches);
            let b = &day.balances;
            assert_eq!(b["factory.cash"], 3 * delivered);
            assert_eq!(b["store.sold"], at_start);
            assert_eq!(b["store.cash"], opening + 8 * at_start - 3 * delivered);
            assert_eq!(day.consolidated["cash"]["USD"], opening + 8 * at_start);
            assert_eq!(
                day.consolidated["kits"]["units"] + b["factory.parts"] + b["store.sold"],
                4
            );
        }
    }
}

#[test]
fn no_cash_means_no_delivery_and_no_partial_payment() {
    let mut v = source();
    v["entities"][1]["stocks"][0]["opening"] = json!(2);
    let r = load(v).run().expect("valid run");
    assert!(!r.passed());
    let day = &r.runs[0].periods[0];
    assert_eq!(day.transfers[0].batches, 0);
    assert_eq!(day.transfers[0].shortages, ["store.cash"]);
    assert_eq!(day.balances["store.cash"], 2);
    assert_eq!(day.balances["store.kits"], 0);
}

#[test]
fn rejects_owner_calendar_scope_and_currency_mistakes() {
    for (pointer, replacement) in [
        ("/entities/1/id", json!("factory")),
        ("/entities/1/period_unit", json!("month")),
        ("/entities/1/scenarios/1/periods", json!(2)),
        ("/entities/1/scenarios/0/id", json!("alternate")),
        ("/entities/1/stocks/0/unit", json!("EUR")),
        ("/entities/1/stocks/0/renew", json!(true)),
        ("/entities/0/rules/0/inputs/0/stock", json!("store.cash")),
        (
            "/entities/0/rules/0/limit",
            json!({"calc":[{"balance":"store.cash"}]}),
        ),
        (
            "/entities/1/scenarios/1/events/0/stock",
            json!("factory.cash"),
        ),
        (
            "/entities/1/scenarios/0/checks/0/stock",
            json!("factory.cash"),
        ),
        ("/transfers/0/from", json!("store")),
        ("/transfers/0/to", json!("unknown")),
        ("/transfers/0/send/0/stock", json!("parts")),
        ("/transfers/0/receive/0/stock", json!("kits")),
        ("/transfers/0/send/0/amount", json!(0)),
        ("/transfers/0/limit", json!(MAX_AMOUNT + 1)),
        ("/transfers/0/send", json!([])),
    ] {
        let mut v = source();
        *v.pointer_mut(pointer).expect("field") = replacement;
        assert!(load(v).run().is_err(), "{pointer}");
    }
}

#[test]
fn never_merge_two_different_units_and_check_consolidation_overflow() {
    let mut v = source();
    v["transfers"][0]["receive"] = json!([]);
    v["entities"][1]["stocks"][0]["unit"] = json!("EUR");
    let r = load(v.clone()).run().expect("unrelated currencies");
    let cash = &r.runs[0].periods[0].consolidated["cash"];
    assert_eq!(cash["EUR"], 5);
    assert_eq!(cash["USD"], 0);
    v["entities"][1]["stocks"][0]["unit"] = json!("USD");
    v["entities"][0]["stocks"][0]["opening"] = json!(MAX_AMOUNT);
    assert!(load(v).run().is_err());
}

#[test]
fn owner_ids_must_be_valid_ledger_entity_slugs() {
    let mut v = source();
    v["entities"][0]["id"] = json!("Factory");
    v["transfers"][0]["from"] = json!("Factory");
    assert!(load(v).compile().is_err());
}

#[test]
fn transfer_owner_cannot_impersonate_a_stock_prefix() {
    let mut v = source();
    v["entities"][0]["stocks"][2]["id"] = json!("finished--kits");
    v["entities"][0]["rules"][0]["outputs"][0]["stock"] = json!("finished--kits");
    v["transfers"][0]["from"] = json!("factory--finished");
    v["transfers"][0]["receive"] = json!([]);
    assert!(load(v).compile().is_err());
}

const CASH: &str = include_str!("../../../examples/flows/group-store-ledger.json");

#[test]
fn reconcile_trade_payments_and_customer_collections_from_independent_observations() {
    let group = load(source());
    let mut ledger: corpospec_ontology::reconcile::Ledger =
        serde_json::from_str(CASH).expect("ledger");
    let joint = group.compile().expect("joint program");
    let statement = ledger.reconcile(&joint).expect("joint cash statement");
    let scoped = group.reconcile(&ledger).expect("owner cash statement");
    assert!(statement.passed() && scoped.passed());
    assert_eq!(
        serde_json::to_value(statement).expect("report"),
        serde_json::to_value(&scoped).expect("report")
    );
    let closing = group.run().expect("report");
    let mut cash = 5_i64;
    for (period, day) in scoped.periods.iter().zip(&closing.runs[0].periods) {
        let settlements = ledger
            .recorded
            .iter()
            .filter(|row| row.period == period.period);
        cash += settlements.map(|row| row.amount).sum::<i64>();
        assert_eq!(
            u64::try_from(cash).expect("cash"),
            day.balances["store.cash"]
        );
        assert_eq!(period.recorded.outflow, day.transfers[0].received["cash"]);
    }
    // A perfectly matching ledger for the wrong counterparty cannot establish ownership.
    ledger.entity = "entity/factory".into();
    for row in &mut ledger.recorded {
        row.entity.clone_from(&ledger.entity);
    }
    assert!(group.reconcile(&ledger).is_err());
}

#[test]
fn matching_net_cash_does_not_hide_wrong_gross_movements() {
    let group = load(source());
    let mut ledger: corpospec_ontology::reconcile::Ledger =
        serde_json::from_str(CASH).expect("ledger");
    for row in &mut ledger.expected {
        if row.period == 2 {
            row.amount += row.amount.signum();
        }
    }
    for row in &mut ledger.recorded {
        if row.period == 2 {
            row.amount += row.amount.signum();
        }
    }
    let report = group.reconcile(&ledger).expect("variance report");
    assert!(report.lines.iter().all(|l| l.differences.is_empty()));
    assert_eq!(report.periods[1].recorded, report.periods[1].expected);
    assert!(!report.passed());
}
