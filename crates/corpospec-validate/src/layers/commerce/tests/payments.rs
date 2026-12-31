//! Settlement evidence is optional outside a trade order. Exercise real applications
//! plus incomplete, third-party and grouped imports without changing the fixtures.
use super::{examples, fails, issues, json};

const AR: &str = "financials/subledger/invoices-issued/mill-survey";
const RECEIPT: &str = "financials/subledger/bank-transactions/mill-survey";
const AP: &str = "financials/subledger/invoices-received/sightline";
const PAYMENT: &str = "financials/subledger/bank-transactions/sightline";

#[test]
fn every_public_applied_invoice_constrains_its_local_bank_amount() {
    for company in [
        "acme",
        "creator-acme",
        "fieldwork",
        "forge",
        "relay",
        "roastery",
        "studio",
        "swim",
    ] {
        let files = examples(company);
        let mut exercised = false;
        for (path, inv) in &files {
            if !path.starts_with("financials/subledger/invoices-") {
                continue;
            }
            for app in inv["payments"].as_array().into_iter().flatten() {
                let key = app["bank_transaction"].as_str().unwrap();
                let amount = files[&format!("{key}.yaml")]["amount"].as_f64().unwrap();
                fails(
                    &files,
                    key,
                    "/amount",
                    json!(amount - 0.01 * amount.signum()),
                    "invoice allocations",
                );
                exercised = true;
            }
        }
        // ACME supplies a monthly cash movement, not individual invoice receipts.
        assert_eq!(exercised, company != "acme", "{company}");
    }
}

#[test]
fn filed_applications_reconcile_to_invoice_lines_status_and_withholding() {
    let mut files = examples("studio");
    fails(
        &files,
        AR,
        "/lines/0/total_net",
        json!(23999.999999999),
        "line net",
    );
    fails(&files, AR, "/total_vat", json!(1), "VAT");
    fails(
        &files,
        AR,
        "/status",
        json!("partially_paid"),
        "payable amount",
    );
    fails(
        &files,
        AR,
        "/payments/0/amount",
        json!(23999.99),
        "payable amount",
    );
    fails(
        &files,
        AP,
        "/payments/0/amount",
        json!(-7200),
        "positive amount",
    );
    fails(&files, PAYMENT, "/amount", json!(7200), "payment direction");
    fails(
        &files,
        AP,
        "/payments/0/bank_transaction",
        json!(RECEIPT),
        "payment direction",
    );

    let inv = files.get_mut(&format!("{AP}.yaml")).unwrap();
    inv["withholding_tax"] = json!({"kind":"illustrative","rate_pct":10,"amount":720});
    inv["payments"][0]["amount"] = json!(6480);
    files.get_mut(&format!("{PAYMENT}.yaml")).unwrap()["amount"] = json!(-6480);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        AP,
        "/withholding_tax/amount",
        json!(720.01),
        "payable amount",
    );
}

#[test]
fn equal_receipts_are_not_interchangeable_but_can_have_a_third_party_payer() {
    let mut files = examples("swim");
    let quay = "financials/subledger/invoices-issued/spring-quay-trust.yaml";
    let club = "financials/subledger/invoices-issued/spring-learning-club.yaml";
    let club_row = "financials/subledger/bank-transactions/spring-learning-club.yaml";
    files.get_mut(club_row).unwrap()["counterparty"] = files[quay]["customer"].clone();
    assert!(issues(&files).is_empty());
    let a = files[quay]["payments"].clone();
    files.get_mut(quay).unwrap()["payments"] = files[club]["payments"].clone();
    files.get_mut(club).unwrap()["payments"] = a;
    assert!(
        issues(&files)
            .iter()
            .filter(|s| s.contains("reconciliation target"))
            .count()
            >= 2
    );
}

#[test]
fn applications_are_unique_across_aliases_and_scoped_to_the_registry_owner() {
    let mut files = examples("studio");
    let bank = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    bank["id"] = json!("bank/first");
    bank["reconciled_to"] = json!(["invoice/survey"]);
    files.get_mut(&format!("{AR}.yaml")).unwrap()["id"] = json!("invoice/survey");

    let mut registry = files["financials/bank-accounts.yaml"].clone();
    registry["id"] = json!("financials/bank-accounts/other");
    registry["entity"] = json!("entity/other");
    files.insert("financials/bank-accounts/other.yaml".into(), registry);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/bank_account",
        json!("financials/bank-accounts/other"),
        "entity",
    );
    fails(
        &files,
        AR,
        "/payments",
        json!([
            {"bank_transaction": RECEIPT, "amount": 12000},
            {"bank_transaction": "bank/first", "amount": 12000}
        ]),
        "duplicate payment application",
    );
}

#[test]
fn incomplete_imports_can_contain_deposits_unallocated_cash_and_foreign_receipts() {
    let mut files = examples("studio");
    let inv = files.get_mut(&format!("{AR}.yaml")).unwrap();
    inv["status"] = json!("partially_paid");
    inv["payments"][0]["amount"] = json!(6000);
    let bank = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    bank["booking_date"] = json!("2026-01-02");
    bank["value_date"] = json!("2026-01-02");
    bank["reconciliation_status"] = json!("partially_reconciled");
    bank["reconciled_to"] = json!([]);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(5999.99),
        "invoice allocations",
    );
    fails(&files, RECEIPT, "/currency", json!("EUR"), "exchange rate");

    // Payment amounts are in the invoice currency. Do not equate 6,000 EUR
    // with an unallocated USD statement, or assume a rate convention.
    let inv = files.get_mut(&format!("{AR}.yaml")).unwrap();
    inv["currency"] = json!("EUR");
    inv["payments"][0]["fx_rate"] = json!(0.9);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, AR, "/payments/0/fx_rate", json!(0), "exchange rate");
}

#[test]
fn status_alone_never_creates_applications_or_a_claim_of_settlement() {
    let mut files = examples("studio");
    for status in ["paid", "partially_paid", "draft", "issued", "credit_noted"] {
        let inv = files.get_mut(&format!("{AR}.yaml")).unwrap();
        inv["status"] = json!(status);
        inv.as_object_mut().unwrap().remove("payments");
        assert!(issues(&files).is_empty(), "{status}: {:?}", issues(&files));
    }

    // A credit may generate a refund instead of an ordinary incoming receipt.
    let inv = files.get_mut(&format!("{AR}.yaml")).unwrap();
    inv["payments"] = json!([{"bank_transaction": RECEIPT, "amount": -24000}]);
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(-24000);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
}

#[test]
fn a_second_settled_invoice_cannot_hide_a_difference_on_a_reconciled_receipt() {
    let mut files = examples("relay");
    let bank = "financials/subledger/bank-transactions/may-copper-yard";
    let first = "financials/subledger/invoices-issued/may-copper-yard";
    let second = "financials/subledger/invoices-issued/may-reed-quay";
    let other_row = "financials/subledger/bank-transactions/may-reed-quay";
    let receipt = files.get_mut(&format!("{bank}.yaml")).unwrap();
    receipt["amount"] = json!(1140.01);
    receipt["reconciled_to"] = json!([first, second]);

    // The second invoice already accounts for all USD 570 on its own row.
    assert!(issues(&files).iter().any(|e| e.contains("paid invoice")));
    // Splitting it across two receipts and recording the application works.
    files.get_mut(&format!("{second}.yaml")).unwrap()["payments"] = json!([
        {"bank_transaction": bank, "amount": 0.01},
        {"bank_transaction": other_row, "amount": 569.99}
    ]);
    files.get_mut(&format!("{other_row}.yaml")).unwrap()["amount"] = json!(569.99);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        bank,
        "/amount",
        json!(1140.02),
        "invoice allocations",
    );

    // A partial import does not claim that every target is accounted for.
    files.get_mut(&format!("{second}.yaml")).unwrap()["payments"] = json!([]);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
}

#[test]
fn standalone_external_payments_keep_invoice_checks_without_claiming_local_cash() {
    let mut files = examples("studio");
    let inv = files.get_mut(&format!("{AR}.yaml")).unwrap();
    inv["payments"][0]["bank_transaction"] =
        json!("treasury:financials/subledger/bank-transactions/survey");
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        AR,
        "/payments/0/amount",
        json!(25000),
        "payable amount",
    );
    fails(
        &files,
        AR,
        "/payments/0/bank_transaction",
        json!("financials/bank-accounts"),
        "local bank transaction",
    );
}

#[test]
fn signed_credits_reconcile_sales_and_supplier_payments_in_either_direction() {
    for (invoice, row, credit, net) in [
        (
            AR,
            RECEIPT,
            "financials/subledger/invoices-issued/refund",
            23900,
        ),
        (
            AP,
            PAYMENT,
            "financials/subledger/invoices-received/refund",
            -7100,
        ),
    ] {
        let mut files = examples("studio");
        let mut note = files[&format!("{invoice}.yaml")].clone();
        note["id"] = json!(credit);
        note["lines"][0]["total_net"] = json!(-100);
        note["lines"][0]["quantity"] = json!(-1);
        note["lines"][0]["unit_price"] = json!(100);
        note["total_net"] = json!(-100);
        note["total_gross"] = json!(-100);
        note["payments"][0]["amount"] = json!(-100);
        files.insert(format!("{credit}.yaml"), note);
        let bank = files.get_mut(&format!("{row}.yaml")).unwrap();
        bank["amount"] = json!(net);
        bank["reconciled_to"] = json!([invoice, credit]);
        assert!(issues(&files).is_empty(), "{:?}", issues(&files));
        fails(
            &files,
            row,
            "/amount",
            json!(net + 1),
            "invoice allocations",
        );
        fails(
            &files,
            credit,
            "/payments/0/amount",
            json!(-99.99),
            "invoice allocations",
        );
        fails(&files, credit, "/entity", json!("entity/other"), "entity");
        fails(
            &files,
            credit,
            "/payments/0/amount",
            json!(-100.01),
            "exceed the credit",
        );
        let mut pending = files.clone();
        let receipt = pending.get_mut(&format!("{row}.yaml")).unwrap();
        receipt["reconciliation_status"] = json!("partially_reconciled");
        receipt["reconciled_to"] = json!([invoice]);
        assert!(issues(&pending).is_empty(), "{:?}", issues(&pending));

        // A credit reference alone does not quantify the netting. Checks on
        // the ordinary application itself still apply.
        let note = files.get_mut(&format!("{credit}.yaml")).unwrap();
        note["status"] = json!("credit_noted");
        note["payments"] = json!([]);
        assert!(issues(&files).is_empty(), "{:?}", issues(&files));
        fails(
            &files,
            invoice,
            "/payments/0/amount",
            json!(10),
            "payable amount",
        );
        files.get_mut(&format!("{credit}.yaml")).unwrap()["payments"] =
            json!([{"bank_transaction":row, "amount":100}]);
        assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    }
}
