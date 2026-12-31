//! Isolated cash evidence on credits, including reversals of supplier payments.
use super::{BTreeMap, Value, examples, fails, issues, json};

const INVOICE: &str = "financials/subledger/invoices-issued/mill-survey";
const RECEIPT: &str = "financials/subledger/bank-transactions/mill-survey";
const BILL: &str = "financials/subledger/invoices-received/sightline";
const PAYMENT: &str = "financials/subledger/bank-transactions/sightline";
const SECOND: &str = "financials/subledger/bank-transactions/second";
const THIRD: &str = "financials/subledger/bank-transactions/third";

fn credit(amounts: &[(i64, i64)]) -> BTreeMap<String, Value> {
    let mut files = examples("studio");
    let inv = files.get_mut(&format!("{INVOICE}.yaml")).unwrap();
    inv["total_net"] = json!(-100);
    inv["total_gross"] = json!(-100);
    inv["lines"][0]["quantity"] = json!(-1);
    inv["lines"][0]["unit_price"] = json!(100);
    inv["lines"][0]["total_net"] = json!(-100);
    inv["payments"] = json!([]);
    let mut applications = vec![];
    for (id, (application, cash)) in [RECEIPT, SECOND, THIRD].into_iter().zip(amounts) {
        let mut row = files[&format!("{RECEIPT}.yaml")].clone();
        row["id"] = json!(id);
        row["amount"] = json!(cash);
        files.insert(format!("{id}.yaml"), row);
        applications.push(json!({"bank_transaction":id,"amount":application}));
    }
    files.get_mut(&format!("{INVOICE}.yaml")).unwrap()["payments"] = json!(applications);
    files
}

#[test]
fn dedicated_unsigned_credit_has_one_exact_magnitude() {
    for direction in [-1, 1] {
        let files = credit(&[(100, direction * 100)]);
        assert!(issues(&files).is_empty(), "{:?}", issues(&files));
        fails(
            &files,
            INVOICE,
            "/payments/0/amount",
            json!(999999),
            "credit",
        );
        for invalid in [0, 1, -1, 99, -99] {
            assert!(!issues(&credit(&[(100, invalid)])).is_empty(), "{invalid}");
        }
    }
}

#[test]
fn original_and_refund_each_have_one_face_across_all_rows() {
    for amounts in [
        &[(100, 100), (100, -100)][..],
        &[(70, -70), (30, -30), (100, 100)][..],
        &[(-30, -30), (70, -70), (100, 100)][..],
    ] {
        assert!(issues(&credit(amounts)).is_empty(), "{amounts:?}");
    }
    for amounts in [
        &[(100, -20), (100, -20), (100, -20)][..],
        &[(100, -100), (1, -1)][..],
        &[(100, 100), (1, 1)][..],
        &[(-80, -80), (21, -21)][..],
    ] {
        assert!(!issues(&credit(amounts)).is_empty(), "{amounts:?}");
    }
}

#[test]
fn legacy_applications_cannot_exceed_both_legs_even_on_partial_imports() {
    let mut files = credit(&[(100, -20), (100, -20), (100, -20)]);
    for row in [RECEIPT, SECOND, THIRD] {
        files.get_mut(&format!("{row}.yaml")).unwrap()["reconciliation_status"] =
            json!("partially_reconciled");
    }
    assert!(issues(&files).iter().any(|e| e.contains("credit")));
    files.get_mut(&format!("{INVOICE}.yaml")).unwrap()["payments"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(issues(&files).is_empty());
}

#[test]
fn dedicated_foreign_credits_use_the_invoice_side_of_each_application() {
    let mut files = credit(&[(60, -70), (40, -45)]);
    let inv = files.get_mut(&format!("{INVOICE}.yaml")).unwrap();
    inv["currency"] = json!("EUR");
    for application in inv["payments"].as_array_mut().unwrap() {
        application["fx_rate"] = json!(1.1);
    }
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, INVOICE, "/payments/1/amount", json!(41), "credit");
}

#[test]
fn dedicated_original_and_signed_refund_can_net_to_zero() {
    let mut files = credit(&[(100, 0)]);
    files.get_mut(&format!("{INVOICE}.yaml")).unwrap()["payments"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bank_transaction":RECEIPT,"amount":-100}));
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, RECEIPT, "/amount", json!(-1), "invoice allocations");
}

#[test]
fn grouped_receipt_requires_the_whole_ambiguous_leg() {
    let mut files = examples("studio");
    let copy = credit(&[(100, -100)]);
    let first = "financials/subledger/invoices-issued/refund-a";
    let second = "financials/subledger/invoices-issued/refund-b";
    for (key, n) in [(first, 100), (second, 40)] {
        let mut note = copy[&format!("{INVOICE}.yaml")].clone();
        note["id"] = json!(key);
        note["invoice_number"] = json!(key);
        note["payments"][0]["amount"] = json!(n);
        files.insert(format!("{key}.yaml"), note);
        files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["reconciled_to"]
            .as_array_mut()
            .unwrap()
            .push(json!(key));
        // A single unknown must add or subtract 100. With a second
        // application of 40 the net must be ±60 or ±140.
        let allowed: &[i64] = if key == first {
            &[-100, 100]
        } else {
            &[-140, -60, 60, 140]
        };
        for delta in [-140, -100, -60, -1, 0, 1, 60, 100, 140] {
            files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(24000 + delta);
            assert_eq!(
                issues(&files).is_empty(),
                allowed.contains(&delta),
                "{key}, delta {delta}"
            );
        }
    }
}

#[test]
fn a_dedicated_refund_reserves_its_balance_before_group_allocation() {
    let mut files = credit(&[(60, -60)]);
    let mut earlier = files[&format!("{RECEIPT}.yaml")].clone();
    let key = "financials/subledger/bank-transactions/earlier";
    earlier["id"] = json!(key);
    earlier["amount"] = json!(-40);
    files.insert(format!("{key}.yaml"), earlier);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, key, "/amount", json!(-40.01), "invoice allocations");
}

#[test]
fn withholding_caps_the_reversal_of_a_supplier_charge() {
    let mut files = examples("studio");
    let inv = files.get_mut(&format!("{BILL}.yaml")).unwrap();
    inv["status"] = json!("credit_noted");
    inv["withholding_tax"] = json!({"kind":"illustrative","rate_pct":10,"amount":720});
    inv["payments"][0]["amount"] = json!(-6480);
    files.get_mut(&format!("{PAYMENT}.yaml")).unwrap()["amount"] = json!(6480);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    for amount in [-1, 7201] {
        fails(
            &files,
            BILL,
            "/withholding_tax/amount",
            json!(amount),
            "withholding",
        );
    }
    fails(
        &files,
        BILL,
        "/withholding_tax/rate_pct",
        json!(-1),
        "withholding",
    );
    files.get_mut(&format!("{PAYMENT}.yaml")).unwrap()["amount"] = json!(7200);
    for amount in [-7200, 7200] {
        fails(&files, BILL, "/payments/0/amount", json!(amount), "credit");
    }
}
