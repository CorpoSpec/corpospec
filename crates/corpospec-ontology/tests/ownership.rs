use corpospec_ontology::ownership::{Method, Ownership, Report};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn sample() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/flows/group-close/ownership.json"
    ))
    .unwrap()
}
fn plan(input: Value) -> Ownership {
    serde_json::from_value(input).unwrap()
}
fn row<'a>(r: &'a Report, id: &str) -> &'a corpospec_ontology::ownership::Entity {
    r.entities
        .iter()
        .find(|e| e.entity == format!("entity/{id}"))
        .unwrap()
}

#[test]
fn multi_tier_group_uses_controlled_votes_and_path_weighted_income() {
    let r = plan(sample()).run().unwrap();
    assert!(r.passed, "{:?}", r.differences);
    let east = row(&r, "east");
    // Direct parent 10% plus 70% x 50%. The group controls both voting blocks.
    assert_eq!(
        (east.method, east.economic_bps, east.voting_bps),
        (Method::Subsidiary, 6000, 6000)
    );
    assert_eq!(east.parent_economic_fraction, "0.45");
    assert_eq!((east.opening_nci, east.goodwill), (400_000, 60_000));
    assert_eq!(
        (east.native_income, east.parent_income, east.nci_income),
        (100_000, 45_000, 55_000)
    );
    let north = row(&r, "north");
    assert_eq!((north.opening_nci, north.goodwill), (600_000, 100_000));
    assert_eq!(
        (
            north.equity_method_income,
            north.parent_income,
            north.nci_income
        ),
        (30_000, 231_000, 99_000)
    );
    assert_eq!(row(&r, "lens").method, Method::Associate);
    assert_eq!(row(&r, "lens").parent_economic_fraction, "0.21");
    assert_eq!(row(&r, "harbor").method, Method::JointVenture);
    assert_eq!(row(&r, "ridge").equity_method_income, -20_000);
    let s = &r.statements;
    assert_eq!(
        (s.cash, s.assets, s.liabilities, s.equity),
        (5_800_000, 7_020_000, 1_310_000, 5_710_000)
    );
    assert_eq!(
        (s.goodwill, s.equity_method_investments),
        (160_000, 660_000)
    );
    assert_eq!(
        (s.revenue, s.expenses, s.equity_method_income, s.net_income),
        (1_500_000, 800_000, 10_000, 710_000)
    );
    assert_eq!((s.parent_income, s.nci_income), (556_000, 154_000));
    assert_eq!(
        (s.parent_equity, s.nci_equity, s.difference),
        (4_556_000, 1_154_000, 0)
    );
    assert_eq!(
        (
            east.native_cash,
            east.native_assets,
            east.native_liabilities
        ),
        (1_050_000, 1_250_000, 150_000)
    );
    assert_eq!(
        (east.native_revenue, east.native_expenses),
        (400_000, 300_000)
    );
    assert_eq!(east.journals[2].evidence, "journals/east/support-service");
    assert_eq!(east.journals[2].debits, east.journals[2].credits);
    assert_eq!(r.eliminations.len(), 4); // two acquisitions, charge and balance
    assert_eq!(r.postings.len(), 6);
    assert_eq!(r.postings.iter().map(|p| p.amount).sum::<i64>(), 700_000);
    assert_eq!(
        r.postings
            .iter()
            .map(|p| p.entity.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["entity/ridge", "entity/north", "entity/east"])
    );
}

#[test]
fn book_and_interest_order_cannot_change_the_close() {
    let mut p = plan(sample());
    let report = serde_json::to_value(p.run().unwrap()).unwrap();
    p.books.reverse();
    p.interests.rotate_left(2);
    for b in &mut p.books {
        b.accounts.reverse();
    }
    assert_eq!(serde_json::to_value(p.run().unwrap()).unwrap(), report);
}

#[test]
fn local_trial_and_group_controls_cannot_override_results_even_if_balanced() {
    let mut p = plan(sample());
    p.books[0].accounts[0].closing += 900;
    p.books[0].accounts[1].closing -= 900;
    p.books[4].accounts[0].closing += 1;
    p.reported.parent_income += 500;
    p.reported.nci_income -= 500;
    let report = p.run().unwrap();
    assert!(!report.passed);
    assert_eq!(report.differences.len(), 5);
    assert_eq!(report.statements.cash, 5_800_000);
    assert_eq!(report.statements.parent_income, 556_000);
}

#[test]
fn missing_control_duplicate_edges_cycles_bad_trials_and_elimination_abuse_fail() {
    let cases = [
        ("/interests/0/economic_bps", json!(0)),
        ("/interests/2/economic_bps", json!(9001)),
        ("/interests/2/voting_bps", json!(8001)),
        ("/interests/0/voting_bps", json!(5000)), // associates cannot direct subsidiary votes
        ("/interests/3/voting_bps", json!(1999)),
        ("/interests/4/voting_bps", json!(5001)), // incompatible JV declaration
        ("/interests/1/owner", json!("entity/north")),
        ("/interests/0/owner", json!("entity/east")),
        ("/interests/0/investee", json!("entity/ridge")),
        ("/interests/0/account", json!("bank")),
        ("/interests/1/cost", json!(109999)),
        ("/interests/2/evidence", json!("stakes/../bad")),
        ("/joint_ventures/0/entity", json!("entity/lens")),
        ("/books/1/currency", json!("EUR")),
        ("/books/2/entity", json!("entity/north")),
        ("/books/1/accounts/8/elimination/id", json!("unrelated")),
        (
            "/books/1/accounts/9/elimination/counterparty",
            json!("entity/ridge"),
        ),
        (
            "/books/2/accounts/7/elimination/evidence",
            json!("agreements/wrong"),
        ),
        ("/books/1/journals/1/lines/0/amount", json!(1)),
        ("/books/0/journals/1/date", json!("2026-03-01")),
        ("/books/0/journals/1/lines/0/account", json!("north-stock")),
        (
            "/books/1/journals/0/lines/0/posting",
            json!("ridge-collections"),
        ),
        ("/books/4/accounts/0/opening", json!(i64::MIN)),
        ("/reported/evidence", json!("trial/ridge/open")),
        ("/start", json!("2026-02-29")),
    ];
    for (path, mutation) in cases {
        let mut v = sample();
        *v.pointer_mut(path).unwrap() = mutation;
        assert!(plan(v).run().is_err(), "{path}");
    }
}

#[test]
fn unknown_wire_fields_and_new_versions_are_explicit_errors() {
    for (path, key, value) in [
        ("", "version", json!("corpospec.ownership/v2")),
        ("/interests/0", "shares", json!(1)),
        ("/interests/2", "economic_bps", json!(0.5)),
        ("/books/0/journals/0", "net", json!(123)),
        ("/joint_ventures/0", "quorum", json!(2)),
        ("/reported", "reserve", json!(42)),
    ] {
        let mut v = sample();
        v.pointer_mut(path).unwrap()[key] = value;
        assert!(serde_json::from_value::<Ownership>(v).is_err());
    }
}

fn chain(depth: usize) -> Ownership {
    let mut input = sample();
    input["parent"] = json!("entity/h0");
    input["interests"] = json!([]);
    input["joint_ventures"] = json!([]);
    input["books"] = json!([]);
    for i in 0..=depth {
        let entity = format!("entity/h{i}");
        let mut b = json!({"entity":entity,"currency":"USD","opening_evidence":format!("trial/h{i}/open"),
          "closing_evidence":format!("trial/h{i}/close"), "accounts":[
             {"id":"equity","kind":"equity","opening":-10000,"closing":-10000},
             {"id":"bank","kind":"cash","opening":10000,"closing":10000}],
          "journals":[]});
        if i < depth {
            b["accounts"][1] =
                json!({"id":"stake","kind":"investment","opening":10000,"closing":10000});
            input["interests"].as_array_mut().unwrap().push(json!({
                "owner":entity,"investee":format!("entity/h{}",i+1),"account":"stake",
                "economic_bps":5001,"voting_bps":5001,"cost":10000,"evidence":format!("agreements/h{i}")
            }));
        }
        input["books"].as_array_mut().unwrap().push(b);
    }
    plan(input)
}

#[test]
fn exact_path_products_and_a_structurally_valid_cycle() {
    use corpospec_ontology::consolidation::Kind;
    let p = chain(5);
    let r = p.run().unwrap();
    assert_eq!(
        row(&r, "h5").parent_economic_fraction,
        "0.03128126250250025001"
    );
    assert_eq!(r.statements.goodwill, 4999 * 5);
    assert_eq!(r.statements.cash, 10000);
    assert_eq!(r.statements.nci_equity, 4999 * 5);
    assert!(chain(6).run().is_err());
    let mut p = chain(2);
    p.books[2].accounts[1].kind = Kind::Investment;
    let mut cycle = p.interests[0].clone();
    cycle.owner = "entity/h2".into();
    cycle.account = "bank".into();
    cycle.voting_bps = 1;
    cycle.economic_bps = 1;
    cycle.evidence = "agreements/back".into();
    p.interests.push(cycle);
    assert!(p.run().unwrap_err().to_string().contains("cyclic"));
}

#[test]
fn a_majority_of_economics_does_not_imply_control_at_half_the_votes() {
    let mut p = plan(sample());
    p.interests[4].economic_bps = 5500;
    p.joint_ventures.clear();
    let minority = p.run().unwrap();
    assert_eq!(row(&minority, "harbor").method, Method::Associate);
    assert_eq!(minority.statements.equity_method_income, 8_000);
    assert_eq!(minority.statements.equity_method_investments, 658_000);
    p.interests[4].voting_bps += 1;
    let controlled = p.run().unwrap();
    assert_eq!(row(&controlled, "harbor").method, Method::Subsidiary);
    assert_eq!(controlled.statements.equity_method_income, 30_000);
    assert_eq!(controlled.statements.equity_method_investments, 230_000);
    assert_eq!(controlled.statements.goodwill, 170_000);
    assert_eq!(
        controlled.statements.cash,
        minority.statements.cash + 760_000
    );
    assert_eq!(
        controlled.statements.parent_income,
        minority.statements.parent_income
    );
    assert_eq!(
        controlled.statements.nci_income,
        minority.statements.nci_income - 18_000
    );
    assert_eq!(controlled.postings.len(), 8);
}

#[test]
fn allocating_income_uses_even_rounding_with_residuals_in_outside_income() {
    for (profit, expected) in [
        (100010, 45004),
        (100030, 45014),
        (-100010, -45004),
        (-100030, -45014),
    ] {
        let mut p = plan(sample());
        let b = &mut p.books[2];
        let delta = profit - 100000;
        b.accounts[0].closing += delta;
        b.accounts[2].closing -= delta;
        b.journals[0].lines[0].amount += delta;
        b.journals[0].lines[1].amount -= delta;
        let r = p.run().unwrap();
        let east = row(&r, "east");
        assert_eq!(
            (east.parent_income, east.nci_income),
            (expected, profit - expected)
        );
        assert_eq!(r.statements.net_income, 610000 + profit);
    }
}

#[test]
fn two_parties_in_one_associate_cannot_each_round_up_a_half_unit() {
    use corpospec_ontology::consolidation::{Account, Kind};
    let mut p = plan(sample());
    let parent = &mut p.books[0];
    parent.accounts.push(Account {
        id: "lens".into(),
        kind: Kind::Investment,
        opening: 200000,
        closing: 200000,
        elimination: None,
    });
    parent.accounts[0].opening -= 200000;
    parent.accounts[0].closing -= 200000;
    let mut edge = p.interests[3].clone();
    edge.owner = "entity/ridge".into();
    edge.account = "lens".into();
    edge.evidence = "stakes/ridge/lens".into();
    p.interests.push(edge);
    let b = &mut p.books[3];
    b.accounts[0].closing += 5;
    b.accounts[2].closing -= 5;
    b.journals[0].lines[0].amount += 5;
    b.journals[0].lines[1].amount -= 5;
    let r = p.run().unwrap();
    // Both direct claims equal 30001.5. The group records 60003 in total.
    assert_eq!(r.statements.equity_method_income, 40003);
    assert_eq!(row(&r, "north").equity_method_income, 30002);
    assert_eq!(row(&r, "ridge").equity_method_income, 10001);
}

#[test]
fn matched_closing_balances_do_not_hide_unilateral_gross_reversals() {
    let mut p = plan(sample());
    let b = &mut p.books[1];
    let mut j = b.journals[2].clone();
    j.id = "reversal".into();
    j.evidence = "journals/north/undo".into();
    for l in &mut j.lines {
        l.amount = -l.amount;
    }
    for l in &mut b.journals[2].lines {
        l.amount *= 2;
    }
    b.journals.push(j);
    assert!(p.run().unwrap_err().to_string().contains("gross"));
}

#[test]
fn losses_beyond_cost_bargain_purchases_and_group_overflow_are_rejected() {
    use corpospec_ontology::{
        consolidation::{Account, Kind},
        flow::MAX_AMOUNT,
        ownership::Error,
    };
    let mut p = plan(sample());
    let jv = &mut p.books[4];
    jv.accounts.push(Account {
        id: "funding".into(),
        kind: Kind::Liability,
        opening: -1000000,
        closing: -1000000,
        elimination: None,
    });
    jv.accounts[0].opening += 1_000_000;
    jv.accounts[0].closing += 40_000;
    jv.accounts[3].closing += 960_000;
    jv.journals[1].lines[0].amount += 960_000;
    jv.journals[1].lines[1].amount -= 960_000;
    assert!(p.run().unwrap_err().to_string().contains("loss exceeds"));
    let mut p = plan(sample());
    p.interests[0].economic_bps = 8000;
    assert!(p.run().unwrap_err().to_string().contains("bargain"));
    let mut p = plan(sample());
    let accounts = &mut p.books[0].accounts;
    let max = MAX_AMOUNT as i64;
    accounts[0].opening = max - 2_360_000;
    accounts[0].closing = max - 2_060_000;
    accounts[1].opening = -(max - 1_360_000);
    accounts[1].closing = accounts[1].opening;
    assert!(matches!(p.run(), Err(Error::Overflow)));
}
