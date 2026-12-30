use corpospec_ontology::consolidation::{Consolidation, Difference};
use serde_json::{Value, json};
fn sample() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/flows/close/consolidation.json"
    ))
    .unwrap()
}
fn plan(source: Value) -> Consolidation {
    serde_json::from_value(source).unwrap()
}
#[test]
fn atlas_close_balances_across_currencies_and_eliminates_only_reciprocals() {
    let result = plan(sample()).run().unwrap();
    assert!(result.passed);
    assert_eq!(result.postings.len(), 17);
    assert_eq!(result.eliminations.len(), 3);
    let s = &result.statements;
    assert_eq!(s.cash, 190419222);
    assert_eq!(s.assets, s.cash);
    assert_eq!(s.liabilities, 22500000);
    assert_eq!(s.equity, 167919222);
    assert_eq!(s.translation_reserve, 40600);
    assert_eq!(s.rounding_reserve, 0);
    assert_eq!(s.revenue, 1100000);
    assert_eq!(s.expenses, 1280778);
    assert_eq!(s.net_income, -180778);
    assert_eq!(s.difference, 0);
    assert!(
        result
            .postings
            .iter()
            .any(|p| p.id == "eu-q1-remit" && p.amount == -594000 && p.currency == "EUR")
    );
}
#[test]
fn reject_invalid_evidence_duplicate_cash_and_unbalanced_inputs() {
    for (field, v) in [
        ("/books/0/journals/1/lines/0/amount", json!(-1)),
        (
            "/books/0/journals/1/lines/0/posting",
            json!("finance-term-draw"),
        ),
        ("/books/0/journals/1/lines/0/posting", Value::Null),
        ("/books/0/journals/1/evidence", json!("journals/../bad")),
        ("/books/0/journals/1/date", json!("2026-02-29")),
        ("/books/0/journals/1/date", json!("2025-12-31")),
        ("/books/0/accounts/0/opening", json!(0)),
        ("/books/0/accounts/0/closing", json!(i64::MIN)),
        ("/books/0/accounts/0/id", json!("term-debt")),
        ("/books/1/entity", json!("entity/atlas")),
        ("/rates/0/denominator", json!(0)),
        ("/rates/1/numerator", json!(0)),
        ("/rates/2/date", json!("2026-01-01")),
        ("/rates/3/numerator", json!(9007199254740991i64)),
    ] {
        let mut source = sample();
        *source.pointer_mut(field).unwrap() = v;
        assert!(plan(source).run().is_err(), "{field}");
    }
}
#[test]
fn unconfirmed_trial_never_replaces_journal_amounts() {
    let mut source = sample();
    source["books"][0]["accounts"][0]["closing"] = json!(189209223);
    source["books"][0]["accounts"][3]["closing"] = json!(-168059401);
    let report = plan(source).run().unwrap();
    assert!(!report.passed);
    assert_eq!(report.differences.len(), 2);
    assert_eq!(report.statements.cash, 190419222);
}
#[test]
fn no_rate_or_extension_can_silently_change_the_basis() {
    let mut source = sample();
    source["books"][0]["accounts"][0]["exchange_rate"] = json!(42);
    assert!(serde_json::from_value::<Consolidation>(source).is_err());
    let mut source = sample();
    source["rates"].as_array_mut().unwrap().pop();
    assert!(plan(source).run().is_err());
}

#[test]
fn amounts_that_round_to_the_same_cent_are_not_equal_eliminations() {
    for (basis, numerator, link) in [
        (0, 1000001, "eu-shares"),
        (1, 11000001, "eu-current"),
        (2, 1100001, "eu-services"),
        (3, 1100001, "eu-current"),
    ] {
        let mut source = sample();
        source["rates"][basis]["numerator"] = json!(numerator);
        source["rates"][basis]["denominator"] = json!(if basis == 1 { 10000000 } else { 1000000 });
        let result = plan(source).run().unwrap();
        assert!(!result.passed);
        assert_eq!(result.differences.len(), 1);
        assert_eq!(result.eliminations.len(), 2);
        assert!(result.eliminations.iter().all(|pair| pair.id != link));
        assert_eq!(result.statements.difference, 0);
        match &result.differences[0] {
            Difference::OpeningMismatch { id } if basis < 2 => assert_eq!(id, link),
            Difference::ClosingMismatch { id } if basis >= 2 => assert_eq!(id, link),
            issue => panic!("{issue:?}"),
        }
    }
}

#[test]
fn unmatched_accounts_stay_in_the_report_and_cannot_cancel_other_balances() {
    let mut source = sample();
    source["books"][1]["accounts"][8]["elimination"]["id"] = json!("another-charge");
    let report = plan(source).run().unwrap();
    assert!(!report.passed);
    assert_eq!(report.differences.len(), 2);
    assert_eq!(report.statements.revenue, 1210000);
    assert_eq!(report.statements.expenses, 1390778);
    assert_eq!(report.statements.net_income, -180778);
    assert!(
        report
            .differences
            .iter()
            .all(|d| matches!(d, Difference::MissingReciprocal { .. }))
    );
    let mut source = sample();
    source["books"][1]["accounts"][1]["elimination"]["evidence"] = json!("agreements/different");
    let report = plan(source).run().unwrap();
    assert!(!report.passed);
    assert_eq!(report.statements.assets, 190825222);
    assert!(matches!(
        report.differences[0],
        Difference::IncompatibleReciprocal { .. }
    ));
}

#[test]
fn second_subsidiary_keeps_fx_and_even_rounding_separate_from_operating_income() {
    let mut source = sample();
    // Eight GBP minor units earned at the period average 5/4. GBP cash
    // and inventory each translate from 1 to 1.5, both rounded to 2.
    source["books"].as_array_mut().unwrap().push(json!({
        "entity":"entity/west","currency":"GBP","opening_evidence":"trial/west/open","closing_evidence":"trial/west/close",
        "accounts":[
            {"id":"bank","kind":"cash","opening":1,"closing":1},
            {"id":"inventory","kind":"asset","opening":1,"closing":1},
            {"id":"receivables","kind":"asset","opening":398,"closing":406},
            {"id":"sales","kind":"revenue","opening":0,"closing":-8},
            {"id":"shares","kind":"capital","opening":-400,"closing":-400,
                "elimination":{"id":"west","counterparty":"entity/atlas","evidence":"agreements/west"}}
        ],
        "journals":[{"id":"invoice","date":"2026-03-31","evidence":"journals/west",
            "lines":[{"account":"receivables","amount":8},{"account":"sales","amount":-8}]}]
    }));
    let parent = &mut source["books"][0]["accounts"];
    parent[3]["opening"] = json!(-21059900);
    parent[3]["closing"] = json!(-168059900);
    parent.as_array_mut().unwrap().push(json!({
        "id":"west-investment","kind":"investment","opening":500,"closing":500,
        "elimination":{"id":"west","counterparty":"entity/west","evidence":"agreements/west"}
    }));
    for (basis, date, num, den) in [
        ("historical", "2024-02-29", 5, 4),
        ("opening", "2026-01-01", 13, 10),
        ("average", "2026-03-31", 5, 4),
        ("closing", "2026-03-31", 3, 2),
    ] {
        source["rates"].as_array_mut().unwrap().push(json!({"basis":basis,"currency":"GBP","date":date,"numerator":num,"denominator":den,"evidence":"fx/gbp-usd"}));
    }
    let report = plan(source).run().unwrap();
    assert!(report.passed);
    let s = &report.entities[2].translated;
    assert_eq!(
        (
            s.assets,
            s.revenue,
            s.translation_reserve,
            s.rounding_reserve
        ),
        (613, 10, 102, 1)
    );
    assert_eq!(report.statements.net_income, -180768);
    assert_eq!(report.statements.translation_reserve, 40702);
    assert_eq!(report.statements.rounding_reserve, 1);
    assert_eq!(report.statements.assets, 190419835);
    assert_eq!(report.statements.difference, 0);
}

#[test]
fn invalid_scopes_and_non_cash_posting_ids_are_rejected() {
    let mut source = sample();
    source["books"][0]["journals"][0]["lines"][1]["posting"] = json!("unearned");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    source["books"][0]["accounts"][1]["elimination"]["counterparty"] = json!("entity/atlas");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    source["books"][1]["accounts"][1]["kind"] = json!("equity");
    source["books"][1]["accounts"][1]
        .as_object_mut()
        .unwrap()
        .remove("elimination");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    source["books"][0]["journals"][0]["lines"][1]["account"] = json!("eu-investment");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    source["books"][1]["journals"][0]["lines"][1]["account"] = json!("sales-tax");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    source["books"][0]["journals"][2]["evidence"] = json!("journals/finance-term-draw");
    assert!(plan(source).run().is_err());
    let mut source = sample();
    let repeated = source["rates"][2].clone();
    source["rates"].as_array_mut().unwrap().push(repeated);
    assert!(plan(source).run().is_err());
}

#[test]
fn aggregate_overflow_is_rejected_even_when_debits_and_credits_offset() {
    let mut source = sample();
    let max = corpospec_ontology::flow::MAX_AMOUNT as i64;
    let draw = &mut source["books"][0]["journals"][0]["lines"];
    draw[0]["amount"] = json!(max);
    draw[1]["amount"] = json!(-max);
    assert!(matches!(
        plan(source).run(),
        Err(corpospec_ontology::consolidation::Error::Overflow)
    ));
    let mut source = sample();
    source["books"][0]["journals"][0]["lines"][0]["amount"] = json!(i64::MIN);
    assert!(plan(source).run().is_err());
}
