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

const DESIGN: &str = "financials/subledger/invoices-issued/mill-design";

#[test]
fn reverse_only_foreign_zero_cannot_expand_a_deposit() {
    let mut files = examples("studio");
    let inv = files.get_mut(&format!("{DESIGN}.yaml")).unwrap();
    inv["currency"] = json!("EUR");
    inv["lines"][0]["unit_price"] = json!(0);
    inv["lines"][0]["total_net"] = json!(0);
    inv["total_net"] = json!(0);
    inv["total_gross"] = json!(0);
    let deposit = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    deposit["reconciled_to"] = json!([INVOICE, DESIGN]);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(1_000_000_000),
        "invoice allocations",
    );
}

#[test]
fn sale_terms_cannot_precede_issue_and_declared_rates_are_positive() {
    let mut files = examples("studio");
    fails(
        &files,
        INVOICE,
        "/due_at",
        json!("2025-03-01"),
        "due before issue",
    );
    fails(
        &files,
        INVOICE,
        "/status",
        json!("overdue"),
        "payable amount",
    );
    fails(&files, INVOICE, "/lines/0/vat_rate", json!(-0.2), "VAT");
    // Delivery of a supplier invoice to us may be late.
    files.get_mut(&format!("{BILL}.yaml")).unwrap()["due_at"] = json!("2025-03-01");
    assert!(issues(&files).is_empty());
    let sale = files.get_mut(&format!("{INVOICE}.yaml")).unwrap();
    sale["payments"][0]["fx_rate"] = json!(1);
    assert!(issues(&files).is_empty());
    fails(
        &files,
        INVOICE,
        "/payments/0/fx_rate",
        json!(-7),
        "exchange rate",
    );
}

#[test]
fn an_unsigned_credit_must_fit_as_a_whole_next_to_an_open_invoice() {
    // At scale 100, a reverse-only ordinary invoice provides between zero
    // and 76.8. The credit can contribute either -100 or +100.
    let mut files = credit(&[(100, 148)]);
    let design = files.get_mut(&format!("{DESIGN}.yaml")).unwrap();
    design["lines"][0]["unit_price"] = json!(76.8);
    design["lines"][0]["total_net"] = json!(76.8);
    design["total_net"] = json!(76.8);
    design["total_gross"] = json!(76.8);
    let deposit = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    deposit["reconciled_to"] = json!([INVOICE, DESIGN]);
    for amount in [-100., -52., -23.2, 100., 148., 176.8] {
        files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(amount);
        assert!(issues(&files).is_empty(), "{amount} {:?}", issues(&files));
    }
    for amount in [-100.01, -23.19, 0., 48., 99.99, 176.81] {
        assert!(
            !{
                files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(amount);
                issues(&files)
            }
            .is_empty(),
            "{amount}"
        );
    }
}

#[test]
fn two_rows_cannot_both_claim_the_same_unsigned_directions() {
    let mut files = credit(&[(100, 60), (100, -60)]);
    let mut other = files[&format!("{INVOICE}.yaml")].clone();
    other["id"] = json!(DESIGN);
    other["invoice_number"] = json!("LS-2602");
    other["lines"][0]["unit_price"] = json!(40);
    other["lines"][0]["total_net"] = json!(-40);
    other["total_net"] = json!(-40);
    other["total_gross"] = json!(-40);
    for p in other["payments"].as_array_mut().unwrap() {
        p["amount"] = json!(40);
    }
    files.insert(format!("{DESIGN}.yaml"), other);
    for id in [RECEIPT, SECOND] {
        files.get_mut(&format!("{id}.yaml")).unwrap()["reconciled_to"] = json!([INVOICE, DESIGN]);
    }
    for first in [-140, -60, 60, 140] {
        files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(first);
        for second in [-140, -60, 60, 140] {
            files.get_mut(&format!("{SECOND}.yaml")).unwrap()["amount"] = json!(second);
            assert_eq!(
                issues(&files).is_empty(),
                first == -second,
                "{first}, {second}"
            );
        }
    }
}

#[test]
fn one_issued_number_does_not_create_two_open_receivables() {
    let mut files = examples("studio");
    let mut copy = files[&format!("{INVOICE}.yaml")].clone();
    copy["payments"] = json!([]);
    copy["id"] = json!(DESIGN);
    files.insert(format!("{DESIGN}.yaml"), copy);
    let deposit = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    deposit["reconciled_to"] = json!([INVOICE, DESIGN]);
    deposit["amount"] = json!(48000);
    assert!(issues(&files).iter().any(|e| e.contains("invoice number")));
    files.get_mut(&format!("{DESIGN}.yaml")).unwrap()["invoice_number"] = json!("LS-2602");
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    files.get_mut(&format!("{BILL}.yaml")).unwrap()["withholding_tax"] =
        json!({"kind":"illustrative","rate_pct":0,"amount":1});
    assert!(!issues(&files).is_empty());
}

#[test]
fn ambiguous_ids_and_folders_cannot_absorb_unexplained_cash() {
    let files = examples("studio");
    for key in [INVOICE, RECEIPT] {
        let mut f = files.clone();
        let other = format!("{key}-other");
        f.get_mut(&format!("{key}.yaml")).unwrap()["id"] = json!(other);
        f.insert(
            format!("{other}.yaml"),
            files[&format!("{key}.yaml")].clone(),
        );
        if key == INVOICE {
            f.get_mut(&format!("{key}.yaml")).unwrap()["invoice_number"] = json!("LS-2603");
            f.get_mut(&format!("{key}.yaml")).unwrap()["payments"] = json!([]);
        } else {
            f.get_mut(&format!("{key}.yaml")).unwrap()["reconciled_to"] = json!([]);
        }
        assert!(
            issues(&f)
                .iter()
                .any(|e| e.contains("unambiguous") || e.contains("identify a local bank")),
            "{:?}",
            issues(&f)
        );
    }
    fails(
        &files,
        RECEIPT,
        "/reconciled_to",
        json!([INVOICE, "financials/subledger"]),
        "unambiguous",
    );
}

#[test]
fn two_equal_credits_cannot_split_a_whole_refund_across_open_balances() {
    let source = credit(&[(100, 100)]);
    let a = "financials/subledger/invoices-issued/refund-a";
    let b = "financials/subledger/invoices-issued/refund-b";
    let mut files = examples("studio");
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["reconciled_to"] = json!([INVOICE, a, b]);
    for (id, statement) in [(a, SECOND), (b, THIRD)] {
        let mut note = source[&format!("{INVOICE}.yaml")].clone();
        note["id"] = json!(id);
        note["invoice_number"] = json!(id);
        files.insert(format!("{id}.yaml"), note);
        let mut payout = source[&format!("{RECEIPT}.yaml")].clone();
        payout["id"] = json!(statement);
        payout["amount"] = json!(-100);
        payout["reconciled_to"] = json!([id]);
        files.insert(format!("{statement}.yaml"), payout);
    }
    // Both signs of either credit fit the first row alone. Exactly one
    // must supply a whole 100 refund, and neither has enough remaining.
    assert!(!issues(&files).is_empty());
    files.get_mut(&format!("{SECOND}.yaml")).unwrap()["amount"] = json!(-75);
    files.get_mut(&format!("{THIRD}.yaml")).unwrap()["amount"] = json!(-25);
    assert!(!issues(&files).is_empty());
    for statement in [SECOND, THIRD] {
        let mut possible = files.clone();
        possible.remove(&format!("{statement}.yaml"));
        assert!(issues(&possible).is_empty(), "{:?}", issues(&possible));
    }
}

#[test]
fn large_unsigned_legacy_groups_keep_amount_bounds_without_enumeration() {
    // Includes more than a machine word of ambiguous directions.
    let mut files = examples("studio");
    let source = credit(&[(100, 100)]);
    for n in 0..70 {
        let id = format!("{DESIGN}-{n}");
        let mut note = source[&format!("{INVOICE}.yaml")].clone();
        note["id"] = json!(id);
        note["invoice_number"] = json!(id);
        files.insert(format!("{id}.yaml"), note);
        files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["reconciled_to"]
            .as_array_mut()
            .unwrap()
            .push(json!(id));
    }
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(24001),
        "invoice allocations",
    );
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(31000);
    assert!(issues(&files).is_empty());
}

#[test]
fn explicit_signed_refunds_constrain_status_and_a_zero_payment_is_no_refund() {
    let mut partial = credit(&[(-30, -30)]);
    assert!(issues(&partial).iter().any(|e| e.contains("credit status")));
    partial.get_mut(&format!("{INVOICE}.yaml")).unwrap()["status"] = json!("partially_paid");
    assert!(issues(&partial).is_empty());
    let mut full = credit(&[(-100, -100)]);
    fails(
        &full,
        INVOICE,
        "/status",
        json!("partially_paid"),
        "credit status",
    );
    full.get_mut(&format!("{INVOICE}.yaml")).unwrap()["payments"] = json!([]);
    fails(&full, RECEIPT, "/amount", json!(0), "dedicated credit");
}
