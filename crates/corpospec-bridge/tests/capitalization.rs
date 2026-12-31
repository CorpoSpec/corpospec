use corpospec_bridge::{cap_table, cap_tables};
use corpospec_types::aggregate::EquityData;
use serde_json::{Value, json};

fn sample() -> Value {
    let class = "entity/equity/stock-classes/common";
    let issuer = "entity/issuer";
    let party = "people/team/founder";
    let holder = "entity/equity/stakeholders/founder";
    let tx = "entity/equity/transactions/initial";
    json!({
        "stock_classes": [
            {"id":class,"entity":issuer,"type":"common","name":"Units","status":"active","authorized_shares":100},
            {"id":"entity/equity/stock-classes/unrelated","entity":issuer,"type":"preferred",
             "name":"Spare","status":"active","authorized_shares":500}
        ],
        "stakeholders":[{
            "id":holder,"person":party,"type":"founder","relationship_status":"active",
            "stock_holdings":[{"stock_class":class,"quantity":100,"acquisition_date":"2025-01-03"}]
        }],
        "shareholders":[{
            "id":"entity/shareholders/owner","entity":issuer,"party":party,"kind":"founder","status":"active",
            "holdings":[{"share_class":class,"units":100,"voting_units":100,"vesting":false}],
            "fully_diluted_voting_pct":100,"fully_diluted_economic_pct":100,"board_representation":"none",
            "onboarded_at":"2025-01-01","confidentiality":"restricted"
        }],
        "transactions":[{
            "id":tx,"entity":issuer,"tx_type":"stock_issuance","tx_date":"2025-01-01",
            "effective_date":"2025-01-03","stakeholder_ref":holder,"stock_class_ref":class,"quantity":100,
            "certificate_no":"C1","status":"posted","posted_by":party,"content_hash":"fixture"
        }],
        "share_registers":[{
            "id":"entity/equity/share-registers/closing","entity":issuer,"as_of":"2025-01-31",
            "entries":[{"holder":"entity/shareholders/owner","stock_class":class,"quantity":100,
                "acquired_date":"2025-01-03","acquired_via":tx,"serial_numbers":["C1"]}]
        }]
    })
}

fn parse(v: Value) -> EquityData {
    serde_json::from_value(v).unwrap()
}

#[test]
fn three_views_of_one_position_count_once() {
    let data = parse(sample());
    let table = cap_table(&data).unwrap();
    assert_eq!(table.scenario.total_outstanding, 100);
    assert_eq!(table.scenario.founder_shares, 100);
    assert_eq!(table.register_as_of, Some("2025-01-31"));
    assert!(!table.register_only);
    assert_eq!(table.authorization_deficit(), 0);

    let mut current = sample();
    current["stock_classes"][0]["reserved_shares"] = json!(7);
    current["stakeholders"][0]["stock_holdings"].as_array_mut().unwrap().push(
        json!({"stock_class":"entity/equity/stock-classes/common","quantity":20,"acquisition_date":"2025-02-02"}));
    current["shareholders"][0]["holdings"][0]["units"] = json!(120);
    let data = parse(current);
    let table = cap_table(&data).unwrap();
    assert_eq!(table.scenario.total_outstanding, 120);
    assert_eq!(table.authorization_deficit(), 27);
}

#[test]
fn latest_register_can_supply_the_basis_but_never_masks_a_newer_issue() {
    let mut input = sample();
    input["stakeholders"][0]["stock_holdings"] = json!([]);
    input["shareholders"][0]["holdings"] = json!([]);
    let mut prior = input["share_registers"][0].clone();
    prior["id"] = json!("entity/equity/share-registers/prior");
    prior["as_of"] = json!("2025-01-15");
    input["share_registers"].as_array_mut().unwrap().push(prior);
    let data = parse(input.clone());
    let table = cap_table(&data).unwrap();
    assert_eq!(table.register_as_of, Some("2025-01-31"));
    assert!(table.register_only);
    assert_eq!(table.scenario.total_outstanding, 100);

    let mut later = input["transactions"][0].clone();
    later["id"] = json!("entity/equity/transactions/later");
    later["certificate_no"] = json!("C2");
    later["effective_date"] = json!("2025-02-02");
    input["transactions"].as_array_mut().unwrap().push(later);
    assert!(cap_tables(&parse(input)).is_err());
}

#[test]
fn conflicting_evidence_is_never_silently_substituted() {
    for (field, bad) in [
        ("/transactions/0/status", json!("draft")),
        ("/transactions/0/quantity", json!(99)),
        ("/transactions/0/entity", json!("entity/subsidiary")),
        ("/transactions/0/tx_type", json!("stock_cancellation")),
        ("/transactions/0/certificate_no", json!("C2")),
        (
            "/transactions/0/stakeholder_ref",
            json!("entity/shareholders/missing"),
        ),
        ("/transactions/0/effective_date", json!("2025-02-01")),
        ("/share_registers/0/as_of", json!("2025-01-02")),
        ("/share_registers/0/entries", json!([])),
        ("/shareholders/0/entity", json!("entity/subsidiary")),
        ("/shareholders/0/status", json!("exited")),
        ("/shareholders/0/kind", json!("employee")),
        ("/shareholders/0/holdings/0/units", json!(99)),
        ("/shareholders/0/holdings/0/units", json!(99.5)),
        ("/stock_classes/0/authorized_shares", json!(-1)),
        ("/stakeholders/0/stock_holdings/0/quantity", json!(-1)),
        ("/stakeholders/0/person", Value::Null),
    ] {
        let mut input = sample();
        *input.pointer_mut(field).unwrap() = bad;
        assert!(cap_tables(&parse(input)).is_err(), "{field}");
    }
}

#[test]
fn institutions_are_matched_by_identifier_and_never_by_display_name() {
    let mut input = sample();
    input["shareholders"] = json!([]);
    input["transactions"] = json!([]);
    input["share_registers"] = json!([]);
    input["stakeholders"][0]["organization_name"] = json!("Outside firm");
    assert!(cap_tables(&parse(input.clone())).is_err());
    input["stakeholders"][0]
        .as_object_mut()
        .unwrap()
        .remove("person");
    let mut second = input["stakeholders"][0].clone();
    second["id"] = json!("entity/equity/stakeholders/second");
    input["stakeholders"].as_array_mut().unwrap().push(second);
    let data = parse(input);
    let table = cap_table(&data).unwrap();
    assert_eq!(table.scenario.total_outstanding, 200);
    assert_eq!(table.authorization_deficit(), 100);
}

#[test]
fn register_cannot_drop_a_posted_issuance_even_without_current_positions() {
    let mut input = sample();
    input["stakeholders"][0]["stock_holdings"] = json!([]);
    input["shareholders"][0]["holdings"] = json!([]);
    let mut second = input["stakeholders"][0].clone();
    second["id"] = json!("entity/equity/stakeholders/second");
    second["person"] = json!("people/team/second");
    let mut issue = input["transactions"][0].clone();
    issue["stakeholder_ref"] = second["id"].clone();
    issue["id"] = json!("entity/equity/transactions/second");
    issue["certificate_no"] = json!("C2");
    input["stakeholders"].as_array_mut().unwrap().push(second);
    input["transactions"]
        .as_array_mut()
        .unwrap()
        .push(issue.clone());
    assert!(cap_tables(&parse(input.clone())).is_err());

    // A prior holder whose entire position was cancelled should be absent.
    issue["id"] = json!("entity/equity/transactions/cancel");
    issue["tx_type"] = json!("stock_cancellation");
    issue["effective_date"] = json!("2025-01-15");
    input["transactions"].as_array_mut().unwrap().push(issue);
    let data = parse(input.clone());
    assert_eq!(cap_table(&data).unwrap().scenario.total_outstanding, 100);
    input["transactions"][2]["quantity"] = json!(99);
    assert!(cap_tables(&parse(input)).is_err());
}

#[test]
fn register_cutoff_and_holder_eligibility_are_not_inferred_from_matching_totals() {
    for (field, bad) in [
        (
            "/stakeholders/0/stock_holdings/0/acquisition_date",
            json!("2025-01-12"),
        ),
        ("/shareholders/0/fully_diluted_voting_pct", json!(101)),
        ("/shareholders/0/fully_diluted_economic_pct", json!(-0.2)),
        ("/shareholders/0/holdings/0/voting_units", json!(-1)),
    ] {
        let mut input = sample();
        *input.pointer_mut(field).unwrap() = bad;
        assert!(cap_tables(&parse(input)).is_err(), "{field}");
    }
    let mut input = sample();
    input["shareholders"][0]["holdings"] = json!([]);
    input["stakeholders"][0]["stock_holdings"] = json!([]);
    input["shareholders"][0]["kind"] = json!("employee");
    assert!(cap_tables(&parse(input)).is_err());
}

#[test]
fn register_and_current_holdings_distinguish_own_shares_from_another_issuers_units() {
    let mut input = sample();
    let holder = &mut input["stakeholders"][0];
    holder.as_object_mut().unwrap().remove("person");
    holder["organization"] = json!("entity/issuer");
    holder["type"] = json!("investor");
    input["shareholders"][0]["kind"] = json!("treasury");
    input["shareholders"][0]["party"] = json!("entity/issuer");
    input["shareholders"][0]["fully_diluted_voting_pct"] = json!(0);
    input["shareholders"][0]["fully_diluted_economic_pct"] = json!(0);
    input["shareholders"][0]["holdings"][0]["voting_units"] = json!(0);
    for register_only in [false, true] {
        if register_only {
            input["shareholders"][0]["holdings"] = json!([]);
            input["stakeholders"][0]["stock_holdings"] = json!([]);
        }
        let data = parse(input.clone());
        let table = cap_table(&data).unwrap();
        assert_eq!(table.register_only, register_only);
        assert_eq!(table.scenario.total_outstanding, 0);
        assert_eq!(table.issued_shares, 100);
        assert_eq!(table.treasury_shares, 100);
        assert_eq!(
            table.classes["entity/equity/stock-classes/common"].treasury,
            100
        );
        assert_eq!(
            table.classes["entity/equity/stock-classes/common"].issued,
            100
        );
    }
    input["shareholders"][0]["kind"] = json!("holding_company");
    input["shareholders"][0]["party"] = json!("entity/parent");
    input["stakeholders"][0]["organization"] = json!("entity/parent");
    let data = parse(input);
    assert_eq!(cap_table(&data).unwrap().scenario.total_outstanding, 100);
}

fn corrected_issuance() -> Value {
    let mut input = sample();
    input["shareholders"][0]["holdings"] = json!([]);
    input["stakeholders"][0]["stock_holdings"] = json!([]);
    input["transactions"][0]["status"] = json!("reversed");
    let mut correction = input["transactions"][0].clone();
    correction["id"] = json!("entity/equity/transactions/undo");
    correction["status"] = json!("posted");
    correction["reversal_of"] = input["transactions"][0]["id"].clone();
    correction["tx_date"] = json!("2025-01-30");
    correction["effective_date"] = json!("2025-02-01");
    // A shareholder and a stakeholder may both identify the original party.
    correction["stakeholder_ref"] = input["shareholders"][0]["id"].clone();
    input["transactions"]
        .as_array_mut()
        .unwrap()
        .push(correction);
    input["share_registers"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id":"entity/equity/share-registers/corrected", "entity":"entity/issuer",
            "as_of":"2025-02-01", "entries":[]
        }));
    input
}

#[test]
fn register_recognizes_the_original_only_until_the_correction_takes_effect() {
    for kind in ["stock_issuance", "stock_cancellation"] {
        let mut v = corrected_issuance();
        v["transactions"][1]["tx_type"] = json!(kind);
        let data = parse(v.clone());
        let table = cap_table(&data).unwrap();
        assert_eq!(table.register_as_of, Some("2025-02-01"));
        assert_eq!(table.issued_shares, 0);

        let prior = v["share_registers"][0]["entries"].clone();
        let mut stale = v.clone();
        stale["share_registers"].as_array_mut().unwrap().pop();
        assert!(cap_tables(&parse(stale)).is_err());

        // Neither the cancelled acquisition nor its correction conveys shares now.
        v["share_registers"][1]["entries"] = prior;
        assert!(cap_tables(&parse(v.clone())).is_err());
        v["share_registers"][1]["entries"][0]["acquired_via"] = v["transactions"][1]["id"].clone();
        v["share_registers"][1]["entries"][0]["acquired_date"] = json!("2025-02-01");
        assert!(cap_tables(&parse(v)).is_err());
    }
}

#[test]
fn cancelling_a_duplicate_issue_cannot_hide_a_shortfall_in_an_independent_issue() {
    let mut v = corrected_issuance();
    v["share_registers"] = json!([]);
    v["transactions"][1]["tx_type"] = json!("stock_cancellation");
    let original = sample();
    let mut standalone = original["transactions"][0].clone();
    standalone["id"] = json!("entity/equity/transactions/real");
    v["transactions"].as_array_mut().unwrap().push(standalone);
    v["stakeholders"] = original["stakeholders"].clone();
    let data = parse(v.clone());
    assert_eq!(cap_table(&data).unwrap().issued_shares, 100);
    v["stakeholders"][0]["stock_holdings"][0]["quantity"] = json!(99);
    assert!(cap_tables(&parse(v)).is_err());
}

#[test]
fn corrections_require_one_valid_pair_even_without_register_evidence() {
    let mut v = corrected_issuance();
    v["share_registers"] = json!([]);
    v["transactions"][1]["tx_type"] = json!("stock_cancellation");
    let mut other = v["stakeholders"][0].clone();
    other["person"] = json!("people/team/other");
    other["id"] = json!("entity/equity/stakeholders/other");
    v["stakeholders"].as_array_mut().unwrap().push(other);
    let mut missing = v.clone();
    missing["transactions"].as_array_mut().unwrap().pop();
    assert!(cap_tables(&parse(missing)).is_err());

    let mut extra = v["transactions"][1].clone();
    extra["id"] = json!("entity/equity/transactions/duplicate");
    let mut duplicate = v.clone();
    duplicate["transactions"]
        .as_array_mut()
        .unwrap()
        .push(extra);
    assert!(cap_tables(&parse(duplicate)).is_err());

    for (field, bad) in [
        ("reversal_of", json!("entity/equity/transactions/missing")),
        ("reversal_of", json!("entity/equity/transactions/undo")),
        ("status", json!("draft")),
        ("status", json!("reversed")),
        ("tx_date", json!("2024-12-31")),
        ("effective_date", json!("2025-01-02")),
        ("effective_date", json!("2025-02-29")),
        ("stakeholder_ref", json!("entity/equity/stakeholders/other")),
        (
            "stock_class_ref",
            json!("entity/equity/stock-classes/unrelated"),
        ),
        ("tx_type", json!("stock_repurchase")),
        ("quantity", json!(99)),
        ("entity", json!("entity/other")),
        ("option_plan_ref", json!("plans/other")),
        ("instrument_ref", json!("notes/other")),
    ] {
        let mut wrong = v.clone();
        wrong["transactions"][1][field] = bad;
        assert!(cap_tables(&parse(wrong)).is_err(), "{field}");
    }
    v["transactions"][0]["status"] = json!("posted");
    assert!(cap_tables(&parse(v)).is_err());
}

#[test]
fn reversing_a_transfer_returns_the_units_to_the_same_parties() {
    let mut v = corrected_issuance();
    v["share_registers"] = json!([]);
    let mut second = v["stakeholders"][0].clone();
    second["person"] = json!("people/team/recipient");
    second["id"] = json!("entity/equity/stakeholders/recipient");
    v["stakeholders"].as_array_mut().unwrap().push(second);
    for (i, j) in [(0, 1), (1, 0)] {
        v["transactions"][i]["tx_type"] = json!("stock_transfer");
        v["transactions"][i]["stakeholder_ref"] = Value::Null;
        v["transactions"][i]["from_stakeholder"] = v["stakeholders"][i]["id"].clone();
        v["transactions"][i]["to_stakeholder"] = v["stakeholders"][j]["id"].clone();
    }
    // A separate real issuance is unaffected by either leg of the reversal.
    v["stakeholders"][0]["stock_holdings"] = sample()["stakeholders"][0]["stock_holdings"].clone();
    let mut issue = sample()["transactions"][0].clone();
    issue["id"] = json!("entity/equity/transactions/real");
    v["transactions"].as_array_mut().unwrap().push(issue);
    v["transactions"].as_array_mut().unwrap().reverse();
    let data = parse(v.clone());
    assert_eq!(cap_table(&data).unwrap().issued_shares, 100);
    for key in ["from_stakeholder", "to_stakeholder"] {
        v["transactions"][1][key] = v["transactions"][2][key].clone();
    }
    assert!(cap_tables(&parse(v)).is_err());
}

#[test]
fn correction_links_resolve_file_aliases_before_matching_the_original() {
    let mut v = corrected_issuance();
    let alias = "entity/equity/transactions/2025/01/initial";
    v["transactions"][1]["reversal_of"] = json!(alias);
    let mut data = parse(v);
    let aliases = [(alias.to_owned(), data.transactions[0].id.0.clone())].into();
    corpospec_bridge::resolve_equity_refs(&mut data, &aliases).unwrap();
    assert_eq!(
        data.transactions[1].reversal_of.as_ref(),
        Some(&data.transactions[0].id)
    );
    assert_eq!(cap_table(&data).unwrap().issued_shares, 0);
}

#[test]
fn an_ordinary_posting_still_matters_after_a_split_is_reversed() {
    let mut v = sample();
    v["share_registers"] = json!([]);
    v["shareholders"] = json!([]);
    let data = parse(v.clone());
    assert_eq!(cap_table(&data).unwrap().issued_shares, 100);
    v["stakeholders"][0]["stock_holdings"][0]["quantity"] = json!(99);
    assert!(cap_tables(&parse(v.clone())).is_err());

    // A real split changes the unit basis. Reversing it restores the prior basis.
    let mut split = v["transactions"][0].clone();
    split["id"] = json!("entity/equity/transactions/split");
    split["tx_type"] = json!("stock_split");
    split["effective_date"] = json!("2025-01-20");
    split["quantity"] = Value::Null;
    v["transactions"]
        .as_array_mut()
        .unwrap()
        .push(split.clone());
    assert!(cap_tables(&parse(v.clone())).is_ok());
    v["transactions"][1]["status"] = json!("reversed");
    split["reversal_of"] = split["id"].clone();
    split["id"] = json!("entity/equity/transactions/undo");
    split["effective_date"] = json!("2025-02-01");
    v["transactions"].as_array_mut().unwrap().push(split);
    assert!(cap_tables(&parse(v)).is_err());
}
