use corpospec_ontology::{
    flow::{Flow, MAX_AMOUNT},
    group::Group,
    portfolio::{Direction, Portfolio, Side},
    reconcile::Difference,
};
use serde_json::{Value, json};

const FACTORY: &str = include_str!("../../../examples/flows/portfolio-factory.json");
const STORE: &str = include_str!("../../../examples/flows/portfolio-store.json");

fn factory() -> Flow {
    serde_json::from_str(include_str!("../../../examples/flows/factory.json")).expect("flow")
}

fn group() -> Group {
    serde_json::from_str(include_str!(
        "../../../examples/flows/group-distribution.json"
    ))
    .expect("group")
}

fn portfolio(input: &str) -> Portfolio {
    serde_json::from_str(input).expect("portfolio")
}

#[test]
fn convert_split_postings_once_and_document_round_to_even() {
    let p = portfolio(FACTORY);
    let r = p.reconcile(&factory()).expect("priced movements");
    assert!(r.passed());
    assert_eq!(r.periods.len(), 4);
    assert_eq!(r.periods[0].recorded.inflow, 0);
    for day in &r.periods[1..] {
        assert_eq!(day.expected.inflow, 6400);
        assert_eq!(day.projected, day.expected);
        assert_eq!(day.projected, day.recorded);
    }
    let export = &r.accounts[1];
    let days = &export.periods;
    assert!(export.passed());
    assert_eq!(export.lines[0].recorded.len(), 2);
    assert_eq!(days[1].quote, Some("day-2"));
    assert_eq!(days[1].recorded.inflow, 2560);
    assert_eq!(days[1].base_recorded.inflow, 3200);
    assert!(days[1].rounding.is_empty());
    assert_eq!(days[2].rounding.len(), 2);
    let tie = &days[2].rounding[0];
    assert_eq!(tie.side, Side::Expected);
    assert_eq!(tie.direction, Direction::Inflow);
    assert_eq!((tie.remainder, tie.denominator), (1, 2));
    assert!(!tie.rounded_up);
    assert!(days[3].rounding[1].rounded_up);
    assert_eq!(days[3].rounding[1].side, Side::Recorded);
}

#[test]
fn owner_and_native_unit_checks_survive_rounded_or_net_cancellation() {
    let mut store = portfolio(STORE);
    let company = group();
    let result = store.reconcile_group(&company).expect("group");
    assert!(result.passed());
    let day = &result.periods[1];
    assert_eq!(day.projected.inflow, 8);
    assert_eq!(day.projected.outflow, 6);
    // One missing euro cent disappears in the converted total.
    store.accounts[1].recorded[1].amount += 1;
    let r = store.reconcile_group(&company).expect("valid statement");
    assert_eq!(r.periods[1].recorded, r.periods[1].projected);
    assert!(!r.passed());
    assert_eq!(r.accounts[1].lines[1].differences, [Difference::Amount]);
    store.accounts[1].recorded[1].amount -= 1;
    store.entity = "entity/factory".into();
    for a in &mut store.accounts {
        for row in &mut a.recorded {
            row.entity.clone_from(&store.entity);
        }
    }
    assert!(store.reconcile_group(&company).is_err());
}

#[test]
fn opposing_errors_in_different_accounts_fail_even_if_base_receipts_match() {
    let mut p = portfolio(FACTORY);
    p.accounts[0].recorded[0].amount -= 5;
    p.accounts[1].recorded[0].amount += 4;
    let r = p.reconcile(&factory()).expect("report");
    assert_eq!(r.periods[1].projected, r.periods[1].recorded);
    assert!(!r.passed());
    assert!(r.accounts.iter().all(|a| !a.passed()));
}

#[test]
fn native_contracts_can_agree_while_base_gross_receipts_and_expenses_are_wrong() {
    let mut p = portfolio(STORE);
    p.accounts[0].expected[0].amount += 1;
    p.accounts[0].recorded[0].amount += 1;
    p.accounts[1].expected[1].amount -= 80;
    p.accounts[1].recorded[1].amount -= 80;
    let r = p.reconcile_group(&group()).expect("report");
    assert!(r.accounts.iter().all(|a| a.passed()));
    assert_eq!(r.periods[1].expected, r.periods[1].recorded);
    assert!(!r.passed());
}

#[test]
fn reject_invalid_quotes_duplicate_evidence_and_impossible_amounts() {
    let f = factory();
    for (field, replacement) in [
        ("/unit", json!("USD")),
        ("/accounts", json!([])),
        ("/accounts/0/account", json!("financials/accounts/export")),
        ("/accounts/0/recorded/0/entity", json!("entity/other")),
        (
            "/accounts/0/recorded/0/account",
            json!("financials/accounts/export"),
        ),
        ("/accounts/0/recorded/0/unit", json!("EUR-cent")),
        (
            "/accounts/0/recorded/0/evidence",
            json!("financials/subledger/bank-transactions/002"),
        ),
        (
            "/accounts/0/recorded/0/evidence",
            json!("financials/rates/002"),
        ),
        ("/accounts/0/recorded/0/amount", json!(i64::MIN)),
        ("/accounts/1/recorded/0/amount", json!(MAX_AMOUNT)),
        ("/accounts/1/expected/0/amount", json!(MAX_AMOUNT)),
        ("/quotes", json!([])),
        ("/quotes/0/denominator", json!(0)),
        ("/quotes/0/numerator", json!(0)),
        ("/quotes/0/numerator", json!(MAX_AMOUNT + 1)),
        ("/quotes/0/denominator", json!(MAX_AMOUNT + 1)),
        ("/quotes/0/unit", json!("USD-cent")),
        ("/quotes/0/unit", json!("unallocated")),
        ("/quotes/0/id", json!("day-3")),
        ("/quotes/0/evidence", json!("financials/rates/003")),
        ("/quotes/0/evidence", json!("rates/../outside")),
        ("/quotes/0/period", json!(0)),
        ("/quotes/0/period", json!(5)),
        ("/quotes/0/period", json!(3)),
    ] {
        let mut v: Value = serde_json::from_str(FACTORY).expect("json");
        *v.pointer_mut(field).expect("field") = replacement;
        let model: Portfolio = serde_json::from_value(v).expect("typed input");
        assert!(model.reconcile(&f).is_err(), "{field}");
    }
}

#[test]
fn quote_changes_cannot_silently_change_the_projected_base_amount() {
    let mut p = portfolio(FACTORY);
    p.quotes[0].numerator = 6;
    let report = p.reconcile(&factory()).expect("variance");
    assert!(!report.passed());
    assert!(report.accounts.iter().all(|a| a.passed()));
    assert_eq!(report.periods[1].expected, report.periods[1].recorded);
    assert_eq!(report.periods[1].expected.inflow, 7040);
    assert_eq!(report.periods[1].projected.inflow, 6400);
    // A missing rate on the actual payment date is invalid even when the
    // obligation itself has a rate on its expected date.
    p.accounts[1].recorded[0].period = 1;
    assert!(p.reconcile(&factory()).is_err());
    let mut first = p.quotes[0].clone();
    first.period = 1;
    first.id = "day-1".into();
    first.evidence = "financials/rates/001".into();
    p.quotes.push(first);
    let late = p.reconcile(&factory()).expect("timing");
    assert_eq!(late.accounts[1].lines[0].differences, [Difference::Timing]);
}

#[test]
fn splitting_a_receipt_does_not_change_its_conversion() {
    let mut p = portfolio(FACTORY);
    let recorded = &mut p.accounts[1].recorded;
    // Rounding 1, 1, 1 and 2557 separately at 5/4 would give 3199.
    recorded[0].amount = 1;
    recorded[1].amount = 2557;
    for id in ["part-a", "part-b"] {
        let mut part = recorded[0].clone();
        part.id = id.into();
        part.evidence = format!("financials/receipts/{id}");
        recorded.push(part);
    }
    let report = p.reconcile(&factory()).expect("split receipts");
    assert!(report.passed());
    assert_eq!(report.accounts[1].periods[1].base_recorded.inflow, 3200);
    assert!(report.accounts[1].periods[1].rounding.is_empty());
}

#[test]
fn ties_round_outflows_to_even_and_nonzero_native_gross_cannot_disappear() {
    let mut p = portfolio(STORE);
    p.quotes[1].denominator = 2;
    p.accounts[1].expected[1].amount = -11;
    p.accounts[1].recorded[1].amount = -11;
    let r = p.reconcile_group(&group()).expect("tie");
    assert!(r.passed());
    let day = &r.accounts[1].periods[1];
    let detail = &day.rounding[1];
    assert_eq!(detail.direction, Direction::Outflow);
    assert!(detail.rounded_up);
    assert_eq!(day.base_recorded.outflow, 6);
    // The projected and reconciled base inflows would both be zero on day one.
    let mut first = p.accounts[1].recorded[0].clone();
    first.id = "micro".into();
    first.expected_id = "extra".into();
    first.amount = 40;
    first.evidence = "financials/receipts/micro".into();
    p.accounts[1].recorded.push(first);
    p.accounts[1]
        .expected
        .push(corpospec_ontology::reconcile::Expected {
            id: "extra".into(),
            period: 1,
            amount: 40,
        });
    let r = p.reconcile_group(&group()).expect("small movement");
    assert_eq!(r.periods[0].recorded, r.periods[0].projected);
    assert_eq!(r.accounts[1].periods[0].base_recorded.inflow, 0);
    assert!(!r.accounts[1].passed());
    assert!(!r.passed());
}

#[test]
fn amounts_keep_wide_intermediates_and_enforce_exact_combined_limits() {
    let mut p = portfolio(FACTORY);
    let max = i64::try_from(MAX_AMOUNT).expect("exact");
    p.quotes[1].numerator = MAX_AMOUNT;
    p.quotes[1].denominator = MAX_AMOUNT;
    p.accounts[1].expected[1].amount = max;
    p.accounts[1].recorded[2].amount = max;
    let r = p.reconcile(&factory()).expect("wide product");
    assert_eq!(r.periods[2].expected.inflow, MAX_AMOUNT);
    assert!(!r.passed());
    // Each account can be within bounds yet their sum too large.
    p.accounts[0].expected[0].amount = max;
    assert!(p.reconcile(&factory()).is_err());
    p.accounts[0].expected[0].amount = 3200;
    p.quotes[1].denominator -= 1;
    assert!(p.reconcile(&factory()).is_err());
}

#[test]
fn limits_and_duplicate_ids_apply_at_the_declared_scope() {
    let mut p = portfolio(FACTORY);
    p.accounts[1].expected[0].id = "sale-a".into();
    for row in &mut p.accounts[1].recorded[..2] {
        row.expected_id = "sale-a".into();
    }
    p.accounts[1].recorded[0].id = "entry-1".into();
    assert!(p.reconcile(&factory()).expect("separate accounts").passed());
    p.accounts[1].recorded[1].id = "entry-1".into();
    assert!(p.reconcile(&factory()).is_err());
    let mut p = portfolio(FACTORY);
    let entry = p.accounts[1].expected[0].clone();
    p.accounts[1].expected.resize(9999, entry);
    let err = p.reconcile(&factory()).expect_err("combined entry limit");
    assert!(err.to_string().contains("10,000"));
    let mut p = portfolio(FACTORY);
    p.quotes.resize(10_001, p.quotes[0].clone());
    assert!(p.reconcile(&factory()).is_err());
    let mut p = portfolio(FACTORY);
    p.accounts.resize(65, p.accounts[0].clone());
    assert!(p.reconcile(&factory()).is_err());
}

#[test]
fn resolve_a_single_fact_once_for_every_account_and_reject_failed_targets() {
    let mut flow = factory();
    flow.rules[1].outputs[1].amount = serde_json::from_value(json!({
        "document":"terms/customer","pointer":"/payment"
    }))
    .expect("fact");
    let p = portfolio(FACTORY);
    let mut calls = 0;
    let report = p
        .reconcile_with(&flow, |_| {
            calls += 1;
            Ok(3200)
        })
        .expect("report");
    assert!(report.passed());
    assert_eq!(calls, 1);
    assert!(p.reconcile_with(&flow, |_| Ok(3199)).is_err());
    assert!(p.reconcile(&flow).is_err());
}

#[test]
fn keyed_input_rejects_unknown_fields_at_each_level() {
    for parent in [
        "",
        "/accounts/0",
        "/quotes/0",
        "/accounts/0/recorded/0",
        "/accounts/0/expected/0",
    ] {
        let mut v: Value = serde_json::from_str(FACTORY).expect("json");
        v.pointer_mut(parent).expect("scope")["unknown"] = json!(1);
        assert!(serde_json::from_value::<Portfolio>(v).is_err());
    }
}

#[cfg(feature = "schema")]
#[test]
fn schema_is_versioned_and_closed() {
    let schema = serde_json::to_value(corpospec_ontology::portfolio::schema()).expect("schema");
    assert_eq!(schema["additionalProperties"], false);
    assert!(schema.to_string().contains("corpospec.portfolio/v1"));
}
