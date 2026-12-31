//! Settlement evidence is optional outside a trade order. Exercise real applications
//! plus incomplete, third-party and grouped imports without changing the fixtures.
use super::{examples, fails, issues, json};

const AR: &str = "financials/subledger/invoices-issued/mill-survey";
const RECEIPT: &str = "financials/subledger/bank-transactions/mill-survey";
const AP: &str = "financials/subledger/invoices-received/sightline";
const PAYMENT: &str = "financials/subledger/bank-transactions/sightline";

const NOTE: &str = "financials/subledger/invoices-issued/refund";
const ROW: &str = "financials/subledger/bank-transactions/second";
const DESIGN: &str = "financials/subledger/invoices-issued/mill-design";

fn refund() -> super::BTreeMap<String, super::Value> {
    let mut files = examples("studio");
    let mut note = files[&format!("{AR}.yaml")].clone();
    note["id"] = json!(NOTE);
    note["invoice_number"] = json!("LC-1024");
    note["lines"][0]["total_net"] = json!(-100);
    note["lines"][0]["quantity"] = json!(-1);
    note["lines"][0]["unit_price"] = json!(100);
    note["total_net"] = json!(-100);
    note["total_gross"] = json!(-100);
    note["payments"] = json!([{"bank_transaction":ROW,"amount":-100}]);
    files.insert(format!("{NOTE}.yaml"), note);
    let mut refund = files[&format!("{RECEIPT}.yaml")].clone();
    refund["id"] = json!(ROW);
    refund["reconciled_to"] = json!([NOTE]);
    refund["amount"] = json!(-100);
    files.insert(format!("{ROW}.yaml"), refund);
    files
}

#[test]
fn signed_refunds_validate_dedicated_and_combined_statement_rows() {
    let mut files = refund();
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    for n in [100, -1000, -99] {
        fails(&files, ROW, "/amount", json!(n), "invoice allocations");
    }
    fails(&files, NOTE, "/entity", json!("entity/other"), "entity");
    fails(
        &files,
        ROW,
        "/reconciled_to",
        json!([]),
        "reconciliation target",
    );
    files.remove(&format!("{ROW}.yaml"));
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"][0]["bank_transaction"] =
        json!(RECEIPT);
    assert!(
        issues(&files)
            .iter()
            .any(|e| e.contains("reconciliation target"))
    );

    // A partial import can have just the invoice side of a netting instruction.
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["reconciliation_status"] = json!("partially_reconciled");
    row["amount"] = json!(23900);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, NOTE, "/entity", json!("entity/other"), "entity");
}

#[test]
fn duplicate_signed_refunds_cannot_disable_the_bank_amount_check() {
    let mut files = refund();
    files.remove(&format!("{ROW}.yaml"));
    let receipt = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    receipt["reconciled_to"] = json!([AR, NOTE]);
    receipt["id"] = json!("bank/first");
    receipt["amount"] = json!(11);
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"] = json!([
        {"bank_transaction":RECEIPT, "amount":-50},
        {"bank_transaction":"bank/first", "amount":-50}
    ]);
    assert!(issues(&files).iter().any(|e| e.contains("duplicate")));
    // An original payment and its refund may both be present in a net settlement.
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"] = json!([
        {"bank_transaction":RECEIPT, "amount":100},
        {"bank_transaction":"bank/first", "amount":-100}
    ]);
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(24000);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    // The signed leg still belongs to this row when the original charge
    // was smaller than the refund.
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"][0]["amount"] = json!(80);
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(23980);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(23899),
        "invoice allocations",
    );
}

#[test]
fn unsigned_split_refunds_share_the_credit_but_respect_each_row_limit() {
    let mut files = refund();
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"] = json!([
        {"bank_transaction":ROW,"amount":25},
        {"bank_transaction":RECEIPT,"amount":75}
    ]);
    files.get_mut(&format!("{ROW}.yaml")).unwrap()["amount"] = json!(-25);
    let receipt = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    receipt["reconciled_to"] = json!([AR, NOTE]);
    receipt["amount"] = json!(23925);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, ROW, "/amount", json!(-26), "invoice allocations");
}

#[test]
fn an_external_refund_may_describe_the_same_statement_row_imported_locally() {
    let mut files = refund();
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"][0]["bank_transaction"] =
        json!("treasury:financials/subledger/bank-transactions/refund");
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        NOTE,
        "/payments/0/amount",
        json!(-101),
        "exceed the credit",
    );
}

#[test]
fn a_reconciled_bank_row_cannot_reuse_a_fully_paid_invoice_even_without_forward_applications() {
    let mut files = examples("studio");
    let mut extra = files[&format!("{RECEIPT}.yaml")].clone();
    extra["id"] = json!(ROW);
    extra["booking_date"] = json!("2026-03-01");
    extra["value_date"] = json!("2026-03-01");
    extra["reconciliation_status"] = json!("partially_reconciled");
    files.insert(format!("{ROW}.yaml"), extra);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    for n in [24000, -4000] {
        files.get_mut(&format!("{ROW}.yaml")).unwrap()["amount"] = json!(n);
        fails(
            &files,
            ROW,
            "/reconciliation_status",
            json!("reconciled"),
            "paid invoice",
        );
    }
}

#[test]
fn the_unallocated_balance_of_a_grouped_receipt_must_fit_the_open_invoices() {
    let mut files = examples("studio");
    let mut other_bank = files[&format!("{RECEIPT}.yaml")].clone();
    other_bank["id"] = json!(ROW);
    other_bank["amount"] = json!(38399);
    other_bank["reconciled_to"] = json!([DESIGN]);
    files.insert(format!("{ROW}.yaml"), other_bank);
    let other = files.get_mut(&format!("{DESIGN}.yaml")).unwrap();
    other["status"] = json!("partially_paid");
    other["payments"] = json!([{"bank_transaction":ROW, "amount":38399}]);
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["reconciled_to"] = json!([AR, DESIGN]);
    row["amount"] = json!(24001);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(25000),
        "invoice allocations",
    );
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(24001.01),
        "invoice allocations",
    );
    files.get_mut(&format!("{DESIGN}.yaml")).unwrap()["payments"] = json!([]);
    fails(&files, DESIGN, "/entity", json!("entity/other"), "entity");
    // Deposit imports can leave amounts unassigned. Unconverted balances
    // and journal targets do not establish an exact invoice-only ceiling.
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["amount"] = json!(25000);
    row["reconciliation_status"] = json!("partially_reconciled");
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
}

#[test]
fn a_refund_consumed_elsewhere_cannot_also_reduce_or_reverse_a_sale() {
    let mut files = refund();
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["reconciled_to"] = json!([AR, NOTE]);
    for n in [23900, -7200] {
        files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(n);
        assert!(
            issues(&files)
                .iter()
                .any(|e| e.contains("credit") || e.contains("invoice allocations"))
        );
    }

    // Only the unallocated portion of a credit can still offset this receipt.
    files.get_mut(&format!("{ROW}.yaml")).unwrap()["amount"] = json!(-60);
    files.get_mut(&format!("{NOTE}.yaml")).unwrap()["payments"][0]["amount"] = json!(-60);
    files.get_mut(&format!("{RECEIPT}.yaml")).unwrap()["amount"] = json!(23960);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(23959.99),
        "invoice allocations",
    );
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(-7200),
        "invoice allocations",
    );
}

#[test]
fn reverse_only_receipts_cannot_consume_the_same_unallocated_amount_twice() {
    let mut files = examples("studio");
    // Neither receipt has a forward application on the second invoice.
    // The survey receipt applies USD 24,000 and leaves USD 1,000 for design.
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["reconciled_to"] = json!([AR, DESIGN]);
    row["amount"] = json!(25000);
    let mut second = row.clone();
    second["id"] = json!(ROW);
    second["reconciled_to"] = json!([DESIGN]);
    second["amount"] = json!(37400);
    files.insert(format!("{ROW}.yaml"), second);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        ROW,
        "/amount",
        json!(37400.01),
        "invoice allocations",
    );
    fails(&files, ROW, "/amount", json!(-37400), "payment direction");
    // An unallocated foreign target cannot be measured in the receipt's currency.
    files.get_mut(&format!("{DESIGN}.yaml")).unwrap()["currency"] = json!("EUR");
    files.get_mut(&format!("{ROW}.yaml")).unwrap()["amount"] = json!(40000);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
}

#[test]
fn credit_amounts_need_consistent_tax_and_foreign_refunds_still_have_a_direction() {
    let mut files = refund();
    fails(&files, NOTE, "/total_vat", json!(1000), "VAT");
    let note = files.get_mut(&format!("{NOTE}.yaml")).unwrap();
    note["currency"] = json!("EUR");
    note["payments"][0]["fx_rate"] = json!(1.07);
    files.get_mut(&format!("{ROW}.yaml")).unwrap()["amount"] = json!(-107);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, ROW, "/amount", json!(107), "payment direction");
    fails(
        &files,
        NOTE,
        "/payments/0/fx_rate",
        json!(0),
        "exchange rate",
    );
}

#[test]
fn an_unallocated_payable_cannot_be_used_to_net_an_incoming_receipt() {
    let mut files = examples("studio");
    files.get_mut(&format!("{AP}.yaml")).unwrap()["payments"] = json!([]);
    let row = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    row["reconciled_to"] = json!([AR, AP]);
    row["amount"] = json!(16800);
    assert!(
        issues(&files)
            .iter()
            .any(|e| e.contains("payment direction"))
    );
}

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

    // A paid, order-linked invoice cannot simply drop its applications.
    files.get_mut(&format!("{second}.yaml")).unwrap()["payments"] = json!([]);
    assert!(issues(&files).iter().any(|e| e.contains("payable amount")));
    // An independent statement import may omit the local trade-order
    // linkage and settlement details for a second invoice. It makes no
    // claim that every allocation in the batch has been brought across.
    files
        .get_mut("market/orders/may-reed-quay.yaml")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("invoice");
    files
        .get_mut("operations/executions/may-reed-quay.yaml")
        .unwrap()["evidence"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v != second);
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
        if invoice == AR {
            note["invoice_number"] = json!("LC-1024");
        }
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

#[test]
fn reconciliation_lists_cannot_count_an_invoice_by_both_name_and_filename() {
    let mut files = examples("studio");
    let alias = "financials/subledger/invoices-issued/mill-alias";
    files.get_mut(&format!("{AR}.yaml")).unwrap()["id"] = json!(alias);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(
        &files,
        RECEIPT,
        "/reconciled_to",
        json!([AR, alias]),
        "duplicate invoice reconciliation",
    );
}

#[test]
fn three_grouped_deposits_cannot_exceed_the_combined_open_balance() {
    let mut files = examples("studio");
    files.get_mut(&format!("{AR}.yaml")).unwrap()["payments"] = json!([]);
    let first = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    first["reconciled_to"] = json!([AR, DESIGN]);
    first["amount"] = json!(20800);
    let source = first.clone();
    for suffix in ["two", "three"] {
        let id = format!("{ROW}-{suffix}");
        let mut other = source.clone();
        other["id"] = json!(id);
        files.insert(format!("{id}.yaml"), other);
    }
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    // All three rows are individually smaller than either invoice.
    // 24,000 + 38,400 covers the rows exactly, but no additional cent.
    fails(
        &files,
        RECEIPT,
        "/amount",
        json!(20800.01),
        "invoice allocations",
    );
}

#[test]
fn the_bank_side_cannot_inflate_a_gross_or_bypass_invalid_withholding() {
    let mut files = examples("studio");
    for id in [AR, AP] {
        files.get_mut(&format!("{id}.yaml")).unwrap()["payments"] = json!([]);
    }
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, AR, "/total_gross", json!(2400000), "invoice VAT");
    fails(&files, AR, "/total_gross", json!(1e-10), "invoice VAT");
    fails(
        &files,
        AR,
        "/lines/0/unit_price",
        json!(1),
        "invoice line net",
    );
    fails(&files, RECEIPT, "/amount", json!(0), "cannot be zero");
    files.get_mut(&format!("{PAYMENT}.yaml")).unwrap()["amount"] = json!(-6480);
    files.get_mut(&format!("{AP}.yaml")).unwrap()["withholding_tax"] =
        json!({"kind":"illustrative","rate_pct":10,"amount":720});
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    for (field, n) in [
        ("amount", -1),
        ("rate_pct", -10),
        ("amount", 7201),
        ("rate_pct", 101),
    ] {
        fails(
            &files,
            AP,
            &format!("/withholding_tax/{field}"),
            json!(n),
            "payable amount",
        );
    }
}

#[test]
fn a_foreign_refund_needs_room_in_the_shared_balance() {
    let mut files = refund();
    files.get_mut(&format!("{AR}.yaml")).unwrap()["payments"] = json!([]);
    let note = files.get_mut(&format!("{NOTE}.yaml")).unwrap();
    note["currency"] = json!("EUR");
    note["payments"] = json!([{"bank_transaction":RECEIPT,"amount":-100,"fx_rate":1.1}]);
    let first = files.get_mut(&format!("{RECEIPT}.yaml")).unwrap();
    first["reconciled_to"] = json!([AR, NOTE]);
    first["amount"] = json!(12000);
    let second = files.get_mut(&format!("{ROW}.yaml")).unwrap();
    second["reconciled_to"] = json!([AR]);
    second["amount"] = json!(11890);
    assert!(issues(&files).is_empty(), "{:?}", issues(&files));
    fails(&files, ROW, "/amount", json!(12000), "invoice allocations");
}
