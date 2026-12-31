use super::*;
use crate::layers::commerce::tests::examples;
use serde_json::json;

type Files = BTreeMap<String, Value>;

fn replay(files: &Files, date: &str) -> ValidationResult<Vec<Position>> {
    reconstruct(files.iter().map(|(p, v)| (p.as_str(), v)), date)
}

#[test]
fn receipt_and_shipment_invoice_evidence_must_match_their_order() {
    let files = examples("forge");
    let bill = "financials/subledger/invoices-received/sb-0501";
    let invoice = "financials/subledger/invoices-issued/ff-0521";
    for (posting, expected, other) in [("inbound", bill, invoice), ("rings", invoice, bill)] {
        let mut f = files.clone();
        let key = format!("operations/stock-movements/{posting}.yaml");
        f.get_mut(&key).unwrap()["evidence"] = json!(expected);
        assert!(replay(&f, "2026-05-24").is_ok());
        f.get_mut(&key).unwrap()["evidence"] = json!(other);
        assert!(replay(&f, "2026-05-24").is_err(), "{posting}");
        // Even a second invoice of the right kind for the same party cannot
        // substitute for the document actually linked from the order.
        let duplicate = format!("{expected}-other");
        let mut copy = f[&format!("{expected}.yaml")].clone();
        copy["id"] = json!(duplicate);
        if expected == invoice {
            copy["invoice_number"] = json!("FF-OTHER");
        }
        copy["payments"] = json!([]);
        f.insert(format!("{duplicate}.yaml"), copy);
        f.get_mut(&key).unwrap()["evidence"] = json!(expected);
        assert!(replay(&f, "2026-05-24").is_ok());
        f.get_mut(&key).unwrap()["evidence"] = json!(duplicate);
        assert!(replay(&f, "2026-05-24").is_err());
    }
}

#[test]
fn visible_stock_labels_are_required_even_when_postings_agree() {
    let files = examples("forge");
    for (lot, ok) in [
        ("鋼 42", true),
        ("\u{200b}", false),
        ("A\u{202e}B", false),
        ("\u{2800}", false),
    ] {
        let mut f = files.clone();
        for id in ["opening", "rings"] {
            f.get_mut(&format!("operations/stock-movements/{id}.yaml"))
                .unwrap()["lot"] = json!(lot);
        }
        assert_eq!(replay(&f, "2026-05-24").is_ok(), ok, "{lot:?}");
    }
    let mut f = files;
    for (id, field) in [
        ("product/revisions/wr80", "/unit"),
        ("operations/stock-movements/opening", "/quantity/unit"),
        ("operations/stock-movements/rings", "/quantity/unit"),
        ("operations/executions/rings", "/accepted/unit"),
        ("market/orders/cedar-bend", "/lines/1/quantity/unit"),
    ] {
        *f.get_mut(&format!("{id}.yaml"))
            .unwrap()
            .pointer_mut(field)
            .unwrap() = json!("\u{200b}");
    }
    assert!(replay(&f, "2026-05-24").is_err());
}

#[test]
fn end_of_day_positions_use_the_complete_execution_history() {
    let files = examples("forge");
    assert!(replay(&files, "2026-04-30").unwrap().is_empty());
    let receipt = replay(&files, "2026-05-01").unwrap();
    assert_eq!(receipt.len(), 2);
    assert_eq!(receipt[0].quantity, 400 * SCALE);
    assert_eq!(receipt[1].quantity, 120 * SCALE);
    // Components are already consumed. The finished product is still pending.
    let partial = replay(&files, "2026-05-07").unwrap();
    assert_eq!(partial.len(), 2);
    assert_eq!(partial[0].quantity, 0);
    assert_eq!(partial[0].movements[1].kind, "consume");
    let released = replay(&files, "2026-05-08").unwrap();
    assert_eq!(released.len(), 4);
    assert_eq!(released[1].location, "operations/locations/dispatch");
    assert_eq!(released[1].quantity, 396 * SCALE);
    assert_eq!(released[2].location, "operations/locations/shop");
    assert_eq!(released[2].quantity, 0);
    assert_eq!(released[2].movements[0].kind, "produce");
    assert_eq!(released[2].movements[0].sequence, 1);
    let debit = &released[2].movements[1];
    let credit = &released[1].movements[0];
    assert_eq!(debit.id, "operations/stock-movements/transfer");
    assert_eq!(debit.id, credit.id);
    assert_eq!(debit.delta, -credit.delta);
    assert_eq!(debit.balance, 0);
    let shipped = replay(&files, "2026-05-21").unwrap();
    assert_eq!(
        shipped,
        reconstruct(
            files.iter().rev().map(|(p, v)| (p.as_str(), v)),
            "2026-05-21"
        )
        .unwrap()
    );
    assert_eq!(shipped[1].lot, "FF-0507");
    assert_eq!(shipped[1].item, "product/revisions/m42");
    assert_eq!(shipped[1].entity, "entity/company");
    assert_eq!(shipped[1].unit, "piece");
    assert_eq!(shipped[1].quantity, 36 * SCALE);
    assert_eq!(shipped[1].movements[1].date, "2026-05-21");
    assert_eq!(shipped[1].movements[1].delta, -360 * SCALE);
    assert_eq!(shipped[3].quantity, 0);
}

#[test]
fn reject_inconsistent_later_activity_instead_of_returning_partial_stock() {
    let initial = examples("forge");
    for (path, field, changed) in [
        (
            "operations/stock-movements/rings",
            "/quantity/units",
            json!(121),
        ),
        ("operations/stock-movements/transfer", "/sequence", json!(1)),
        (
            "operations/stock-movements/transfer",
            "/to",
            json!("operations/locations/missing"),
        ),
        (
            "operations/stock-movements/release",
            "/quantity/unit",
            json!("kg"),
        ),
        (
            "operations/stock-movements/sleeves",
            "/date",
            json!("2026-02-29"),
        ),
        (
            "operations/executions/ff-0507",
            "/recovered/units",
            json!(397),
        ),
        (
            "product/revisions/m42",
            "/components/0/quantity/units",
            json!(2),
        ),
    ] {
        let mut files = initial.clone();
        *files
            .get_mut(&format!("{path}.yaml"))
            .unwrap()
            .pointer_mut(field)
            .unwrap() = changed;
        assert!(replay(&files, "2026-05-01").is_err(), "{path} {field}");
    }
}

#[test]
fn entity_aliases_are_canonical_and_cannot_shadow_other_paths() {
    let mut files = examples("forge");
    for bad in [json!("entity/.."), json!(""), Value::Null] {
        files.get_mut("entity/company.yaml").unwrap()["id"] = bad;
        assert!(replay(&files, "2026-05-08").is_err());
    }
    files.get_mut("entity/company.yaml").unwrap()["id"] = json!("entity/forge");
    files
        .get_mut("operations/stock-movements/release.yaml")
        .unwrap()["entity"] = json!("entity/forge");
    let result = replay(&files, "2026-05-08").unwrap();
    assert!(result.iter().all(|p| p.entity == "entity/forge"));
    let mut duplicate = files["entity/company.yaml"].clone();
    duplicate["id"] = json!("entity/company");
    files.insert("entity/company-two.yaml".into(), duplicate);
    assert!(replay(&files, "2026-05-08").is_err());
    files.get_mut("entity/company-two.yaml").unwrap()["id"] = json!("entity/other");
    files
        .get_mut("operations/stock-movements/transfer.yaml")
        .unwrap()["entity"] = json!("entity/other");
    assert!(replay(&files, "2026-05-08").is_err());
}

#[test]
fn exact_subunits_and_zeroes_stay_separate_by_lot() {
    let mut files = examples("forge");
    let mut opening = files["operations/stock-movements/opening.yaml"].clone();
    let mut write_off = opening.clone();
    let extra = "operations/stock-movements/extra";
    let loss = "operations/stock-movements/loss";
    opening["id"] = json!(extra);
    opening["sequence"] = json!(3);
    opening["lot"] = json!("reserve");
    opening["quantity"] = json!({"units":125,"scale":2,"unit":"piece"});
    write_off["id"] = json!(loss);
    write_off["lot"] = json!("reserve");
    write_off["kind"] = json!("write_off");
    write_off["date"] = json!("2026-05-07");
    write_off["sequence"] = json!(4);
    write_off["from"] = write_off["to"].take();
    write_off["quantity"] = json!({"units":1249999999,"scale":9,"unit":"piece"});
    write_off["evidence"] = json!("operations/incidents/2026-05-07-reference-drift");
    files.insert(format!("{extra}.yaml"), opening);
    files.insert(format!("{loss}.yaml"), write_off);
    let positions = replay(&files, "2026-05-07").unwrap();
    assert_eq!(positions.len(), 3);
    let residual = positions.iter().find(|p| p.lot == "reserve").unwrap();
    assert_eq!(residual.quantity, 1);
    assert_eq!(residual.movements[0].balance, 1_250_000_000);
    for (field, invalid) in [
        ("/quantity/scale", json!(10)),
        ("/quantity/units", json!(9007199254740992_i64)),
        ("/quantity/units", json!(1.0)),
        ("/sequence", json!(4294967296_i64)),
        ("/evidence", Value::Null),
        ("/evidence", json!("entity/company")),
    ] {
        let mut wrong = files.clone();
        *wrong
            .get_mut(&format!("{loss}.yaml"))
            .unwrap()
            .pointer_mut(field)
            .unwrap() = invalid;
        assert!(replay(&wrong, "2026-05-01").is_err(), "{field}");
    }
    for cutoff in ["", "2026-02-29", "2026-2-01", "2026-05-01T00:00:00Z"] {
        assert!(replay(&files, cutoff).is_err());
    }
}

#[test]
fn same_lot_and_sequence_in_distinct_entities_are_independent() {
    let mut files = examples("forge");
    let entity = "entity/east";
    let mut company = files["entity/company.yaml"].clone();
    company["id"] = json!(entity);
    files.insert("entity/company-east.yaml".into(), company);
    for (original, new_id) in [
        ("product/revisions/blank", "product/revisions/east"),
        ("operations/locations/shop", "operations/locations/east"),
        (
            "operations/stock-movements/opening",
            "operations/stock-movements/east",
        ),
    ] {
        let mut v = files[&format!("{original}.yaml")].clone();
        v["id"] = json!(new_id);
        v["entity"] = json!(entity);
        if original.ends_with("opening") {
            v["item"] = json!("product/revisions/east");
            v["to"] = json!("operations/locations/east");
            v["quantity"]["units"] = json!(9_007_199_254_740_991_i64);
        }
        files.insert(format!("{new_id}.yaml"), v);
    }
    let result = replay(&files, "2026-05-21").unwrap();
    assert_eq!(result.len(), 5);
    assert_eq!(result[3].lot, result[4].lot);
    assert_eq!(result[3].quantity, 0);
    assert_eq!(result[4].entity, entity);
    assert_eq!(result[4].quantity, 9_007_199_254_740_991 * SCALE);
}

#[test]
fn services_have_no_stock_and_a_large_alias_cannot_amplify_the_trace() {
    assert!(replay(&examples("swim"), "2026-06-30").unwrap().is_empty());
    let mut trace = Trace {
        as_of: "2026-05-01".into(),
        positions: BTreeMap::new(),
        remaining: Some(512),
    };
    let entity = "x".repeat(512);
    let v = json!({"date":"2026-05-01","sequence":1,"id":"operations/stock-movements/opening","kind":"opening","quantity":{"unit":"piece"}});
    trace.post((&entity, "item", "lot", "bin"), &v, 1, 1);
    assert!(trace.remaining.is_none());
    assert!(trace.positions.is_empty());
}
