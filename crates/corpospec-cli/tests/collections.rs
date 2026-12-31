//! Public synthetic invoices and temporary statement edits only.
use assert_cmd::Command;
use corpospec_validate::yaml::Budget;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const DESIGN: &str = "financials/subledger/invoices-issued/mill-design";
const SURVEY: &str = "financials/subledger/invoices-issued/mill-survey";
const RECEIPT: &str = "financials/subledger/bank-transactions/mill-survey";
const BILL: &str = "financials/subledger/invoices-received/sightline";

fn example(name: &str) -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join(name)
}

fn copy(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for file in fs::read_dir(src).unwrap() {
        let file = file.unwrap();
        let target = dst.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            copy(&file.path(), &target);
        } else {
            fs::copy(file.path(), target).unwrap();
        }
    }
}

fn checkout(company: &str) -> TempDir {
    let dir = tempdir().unwrap();
    copy(&example(company), dir.path());
    dir
}

fn read(root: &Path, id: &str) -> Value {
    Budget::default()
        .parse(&fs::read(root.join(format!("{id}.yaml"))).unwrap())
        .unwrap()
}

fn put(root: &Path, id: &str, v: &Value) {
    let path = root.join(format!("{id}.yaml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_string(v).unwrap()).unwrap();
}

fn command(root: &Path, cutoff: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args([
        "report",
        "collections",
        "--as-of",
        cutoff,
        "--corpospec-dir",
    ])
    .arg(root);
    cmd
}
fn checked(cmd: &mut Command, pass: bool) -> Value {
    let output = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!pass));
    let report: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert_eq!(report["passed"], pass, "{report}");
    report
}

#[test]
fn studio_separates_earned_receivables_from_paid_supplier_invoices_and_ages_by_day() {
    let root = example("studio");
    let r = checked(
        command(&root, "2026-04-23").args(["--entity", "entity/company"]),
        false,
    );
    let b = &r["books"][0];
    assert_eq!(b["currency"], "USD");
    assert_eq!(b["receivables"]["gross"], "62400");
    assert_eq!(b["receivables"]["supported"], "24000");
    assert_eq!(b["receivables"]["due_today"], "38400");
    assert_eq!(b["receivables"]["overdue"], "0");
    assert_eq!(b["payables"]["supported"], "7200");
    assert_eq!(b["payables"]["outstanding"], "0");
    let r = checked(&mut command(&root, "2026-04-24"), false);
    assert_eq!(r["books"][0]["receivables"]["overdue"], "38400");
    let r = checked(&mut command(&root, "2026-02-28"), true);
    assert_eq!(r["books"][0]["receivables"]["gross"], "24000");
}

#[test]
fn the_later_bank_date_controls_evidence_without_rewriting_the_value_date() {
    let root = example("acme");
    let early = checked(&mut command(&root, "2026-02-27"), false);
    assert_eq!(early["books"][0]["receivables"]["outstanding"], "3000");
    assert!(!early.to_string().contains("2026-03-02"));
    let seen = checked(&mut command(&root, "2026-03-02"), true);
    let sales = &seen["books"][0]["receivables"];
    assert_eq!(sales["supported"], "3000");
    assert_eq!(sales["booked_after_due"], "3000");
    assert_eq!(sales["valued_after_due"], "0");
    assert!(
        seen["books"][0]["invoices"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["plan"] == "aligned")
    );
}

fn invalid(cmd: &mut Command) {
    let output = cmd.args(["--format", "json"]).assert().failure();
    assert!(output.get_output().stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.get_output().stderr).contains("private-marker"));
}

#[test]
fn payments_payroll_and_awards_are_not_interchangeable() {
    let before = checked(&mut command(&example("creator-acme"), "2026-10-11"), false);
    assert_eq!(before["books"][0]["receivables"]["upcoming"], "18500");
    assert_eq!(before["books"][0]["inflows"]["total"], "0");
    let after = checked(&mut command(&example("creator-acme"), "2026-10-12"), true);
    assert_eq!(after["books"][0]["inflows"]["supported"], "18500");
    let fieldwork = checked(&mut command(&example("fieldwork"), "2026-03-31"), true);
    let b = &fieldwork["books"][0];
    assert_eq!(b["inflows"]["outside"], "120000");
    assert_eq!(b["outflows"]["outside"], "9000");
    assert_eq!(b["payables"]["supported"], "54000");
    assert_eq!(b["receivables"]["supported"], "0");
}

#[test]
fn split_payments_preserve_partial_and_late_balances_at_each_cutoff() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, SURVEY);
    let mut b = read(root, RECEIPT);
    let second = "financials/subledger/bank-transactions/late";
    i["payments"] = json!([{"bank_transaction":RECEIPT,"amount":10000.25},{"bank_transaction":second,"amount":13999.75}]);
    put(root, SURVEY, &i);
    b["amount"] = json!(10000.25);
    put(root, RECEIPT, &b);
    b["id"] = json!("financials/subledger/bank-transactions/alias");
    b["amount"] = json!(13999.75);
    b["value_date"] = json!("2026-03-05");
    put(root, second, &b);
    let early = checked(&mut command(root, "2026-03-04"), false);
    assert!(!early.to_string().contains("2026-03-05"));
    assert_eq!(early["books"][0]["receivables"]["supported"], "10000.25");
    assert_eq!(early["books"][0]["receivables"]["overdue"], "13999.75");
    let seen = checked(&mut command(root, "2026-03-05"), true);
    assert_eq!(
        seen["books"][0]["receivables"]["valued_after_due"],
        "13999.75"
    );
    assert_eq!(seen["books"][0]["receivables"]["booked_after_due"], "0");
}

#[test]
fn an_exact_shared_deposit_can_be_used_once_and_only_with_reciprocal_applications() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, DESIGN);
    i["status"] = json!("paid");
    i["payments"] = json!([{"bank_transaction":RECEIPT,"amount":38400}]);
    put(root, DESIGN, &i);
    let mut b = read(root, RECEIPT);
    b["reconciled_to"] = json!([SURVEY, DESIGN]);
    b["booking_date"] = json!("2026-03-24");
    b["value_date"] = json!("2026-03-24");
    b["amount"] = json!(62400);
    put(root, RECEIPT, &b);
    let run = || command(root, "2026-04-30");
    let report = checked(&mut run(), true);
    assert_eq!(report["books"][0]["inflows"]["supported"], "62400");
    assert_eq!(report["books"][0]["receivables"]["supported"], "62400");
    for amount in [62399.99, 62400.01, -62400.0] {
        b["amount"] = json!(amount);
        put(root, RECEIPT, &b);
        invalid(&mut run());
    }
    b["amount"] = json!(62400);
    put(root, RECEIPT, &b);
    i["payments"] = json!([]);
    put(root, DESIGN, &i);
    let last = checked(&mut run(), false);
    assert_eq!(last["books"][0]["inflows"]["unresolved"], "62400");
    assert_eq!(last["books"][0]["receivables"]["supported"], "0");
}

#[test]
fn an_invoice_application_or_different_counterparty_does_not_establish_a_fully_matched_receipt() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut b = read(root, RECEIPT);
    b["reconciliation_status"] = json!("partially_reconciled");
    put(root, RECEIPT, &b);
    let run = || command(root, "2026-03-15");
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["receivables"]["applied"], "24000");
    assert_eq!(r["books"][0]["receivables"]["supported"], "0");
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "24000");
    b["reconciliation_status"] = json!("reconciled");
    b["counterparty"] = json!("vendors/sightline");
    put(root, RECEIPT, &b);
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["receivables"]["supported"], "24000");
    assert!(r.to_string().contains("counterparty_review"));
    b.as_object_mut().unwrap().remove("counterparty");
    put(root, RECEIPT, &b);
    checked(&mut run(), false);
}

#[test]
fn foreign_banks_cannot_settle_native_balances_by_guessing_an_fx_quote() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, SURVEY);
    i["currency"] = json!("EUR");
    put(root, SURVEY, &i);
    let run = || command(root, "2026-03-15");
    invalid(&mut run());
    i["payments"][0]["fx_rate"] = json!(1.2);
    put(root, SURVEY, &i);
    let r = checked(&mut run(), false);
    assert_eq!(r["books"].as_array().unwrap().len(), 2);
    assert_eq!(r["books"][0]["currency"], "EUR");
    assert_eq!(r["books"][0]["receivables"]["outstanding"], "24000");
    assert_eq!(r["books"][0]["invoices"][0]["plan"], "different_currency");
    assert_eq!(r["books"][1]["currency"], "USD");
    assert_eq!(r["books"][1]["inflows"]["unresolved"], "24000");
    assert_eq!(r["books"][1]["payables"]["supported"], "7200");
    assert!(r.to_string().contains("foreign_exchange"));
}

#[test]
fn net_of_withholding_is_payable_even_if_a_supplier_bill_arrived_after_its_deadline() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, BILL);
    i["due_at"] = json!("2026-01-21");
    i["withholding_tax"] = json!({"amount":720,"rate_pct":10,"kind":"example"});
    put(root, BILL, &i);
    let bank = "financials/subledger/bank-transactions/sightline";
    let mut b = read(root, bank);
    b["amount"] = json!(-6480);
    put(root, bank, &b);
    i["payments"][0]["amount"] = json!(6480);
    put(root, BILL, &i);
    let result = checked(&mut command(root, "2026-03-10"), true);
    let side = &result["books"][0]["payables"];
    assert_eq!(side["gross"], "7200");
    assert_eq!(side["withheld"], "720");
    assert_eq!(side["payable"], "6480");
    assert_eq!(side["valued_after_due"], "6480");
}

#[test]
fn a_second_legal_owner_never_contributes_cash_to_the_first_owners_invoices() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut other = read(root, "entity/company");
    other["id"] = json!("entity/another");
    other["legal_name"] = json!("Another Company");
    put(root, "entity/company-another", &other);
    let mut secondary = read(root, "financials/bank-accounts");
    let account = "financials/bank-accounts/another";
    secondary["id"] = json!(account);
    secondary["entity"] = json!("entity/another");
    put(root, account, &secondary);
    let mut b = read(root, RECEIPT);
    b["bank_account"] = json!(account);
    put(root, RECEIPT, &b);
    invalid(&mut command(root, "2026-03-10"));
    let mut i = read(root, SURVEY);
    i["entity"] = json!("entity/company-another");
    put(root, SURVEY, &i);
    let all = checked(&mut command(root, "2026-03-10"), true);
    assert_eq!(all["books"].as_array().unwrap().len(), 2);
    let own = checked(
        command(root, "2026-03-10").args(["--entity", "entity/studio"]),
        true,
    );
    assert_eq!(own["books"].as_array().unwrap().len(), 1);
    assert_eq!(own["books"][0]["inflows"]["total"], "0");
    let other = checked(
        command(root, "2026-03-10").args(["--entity", "entity/another"]),
        true,
    );
    assert_eq!(other["books"][0]["invoices"][0]["plan"], "different_owner");
    assert_eq!(other["books"][0]["outflows"]["total"], "0");
}

#[test]
fn legacy_paid_claims_without_details_and_unassigned_receipts_cannot_clear_an_invoice() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, SURVEY);
    i["payments"] = json!([]);
    put(root, SURVEY, &i);
    let mut b = read(root, RECEIPT);
    b["reconciled_to"] = json!([]);
    put(root, RECEIPT, &b);
    let run = || command(root, "2026-03-10");
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["receivables"]["overdue"], "24000");
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "24000");
    assert!(r.to_string().contains("unassigned"));
    i["total_gross"] = json!(24000.01);
    put(root, SURVEY, &i);
    invalid(&mut run());
}

#[test]
fn preserve_drafts_and_exclude_write_offs_and_credit_histories_from_ordinary_cash() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, DESIGN);
    for (status, field, passes) in [
        ("draft", "drafts", true),
        ("written_off", "written_off", false),
        ("credit_noted", "credits", false),
    ] {
        i["status"] = json!(status);
        put(root, DESIGN, &i);
        let r = checked(&mut command(root, "2026-04-30"), passes);
        assert_eq!(r["books"][0][field], 1);
        assert_eq!(r["books"][0]["receivables"]["gross"], "24000");
    }
}

#[test]
fn the_receipt_must_be_account_scoped_and_its_amount_can_only_be_allocated_once() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut accounts = read(root, "financials/bank-accounts");
    accounts["accounts"][0]
        .as_object_mut()
        .unwrap()
        .remove("key");
    put(root, "financials/bank-accounts", &accounts);
    for entry in fs::read_dir(root.join("financials/subledger/bank-transactions")).unwrap() {
        let key = format!(
            "financials/subledger/bank-transactions/{}",
            entry.unwrap().path().file_stem().unwrap().to_str().unwrap()
        );
        let mut v = read(root, &key);
        v.as_object_mut().unwrap().remove("account_key");
        put(root, &key, &v);
    }
    let r = checked(&mut command(root, "2026-03-15"), false);
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "24000");
    assert!(r.to_string().contains("unconfirmed_account"));
    let mut i = read(root, SURVEY);
    i["payments"] = json!([{"bank_transaction":RECEIPT,"amount":12000},{"bank_transaction":RECEIPT,"amount":12000}]);
    put(root, SURVEY, &i);
    invalid(&mut command(root, "2026-03-15"));
}

#[test]
fn a_sales_payment_cannot_reuse_a_supplier_statement_or_change_sign() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, DESIGN);
    i["status"] = json!("partially_paid");
    let payment = "financials/subledger/bank-transactions/sightline";
    i["payments"] = json!([{"bank_transaction":payment,"amount":7200}]);
    put(root, DESIGN, &i);
    let mut b = read(root, payment);
    b["reconciled_to"] = json!([BILL, DESIGN]);
    put(root, payment, &b);
    invalid(&mut command(root, "2026-04-30"));
}

#[test]
fn never_echo_people_or_bank_locators_in_text_json_yaml_html_or_failure_diagnostics() {
    let dir = checkout("swim");
    let root = dir.path();
    let key = "financials/subledger/bank-transactions/spring-guardian-17";
    let mut b = read(root, key);
    b["description"] = json!("private-marker </script><script>window.bad=true</script>");
    b["reference"] = json!("private-marker");
    put(root, key, &b);
    let page = root.join("review.html");
    let run = || command(root, "2026-03-16");
    let r = checked(run().arg("--html").arg(&page), true);
    let html = fs::read_to_string(&page).unwrap();
    let data = html
        .split_once(r#"<script type="application/json" id="data">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(serde_json::from_str::<Value>(data).unwrap(), r);
    let clean = |raw: &str| {
        for marker in [
            "private-marker",
            "guardian-17",
            "TS-2026-SP-01",
            "lessons",
            "people/",
            "bank-transactions",
            "commercial/",
            "entity/company",
            "window.bad",
        ] {
            assert!(!raw.contains(marker), "Report contains {marker}");
        }
    };
    clean(&html);
    for style in ["text", "yaml"] {
        let output = run().args(["--format", style]).assert().success();
        clean(std::str::from_utf8(&output.get_output().stdout).unwrap());
    }
    run().arg("--html").arg(&page).assert().failure();
    assert_eq!(fs::read_to_string(&page).unwrap(), html);
    b["amount"] = json!("private-marker");
    put(root, key, &b);
    invalid(&mut run());
}

#[test]
fn refuse_an_unscoped_or_invalid_checkout_and_never_treat_an_empty_portfolio_as_paid() {
    let dir = checkout("studio");
    let root = dir.path();
    let before = checked(&mut command(root, "2026-01-01"), false);
    assert!(before["books"].as_array().unwrap().is_empty());
    invalid(command(root, "2026-03-01").args(["--entity", "entity/private-marker"]));
    invalid(&mut command(root, "2026-02-29"));
    invalid(&mut command(root, "2026-1-01"));
    let extra = root.join("financials/subledger/invoices-issued/private-marker.yml");
    fs::write(&extra, "hidden: true").unwrap();
    invalid(&mut command(root, "2026-03-01"));
    fs::remove_file(extra).unwrap();
    fs::remove_file(root.join("manifest.yaml")).unwrap();
    invalid(&mut command(root, "2026-03-01"));
}

#[test]
fn an_explicit_partial_payment_is_supported_only_up_to_the_recorded_amount() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut i = read(root, SURVEY);
    i["status"] = json!("partially_paid");
    i["payments"][0]["amount"] = json!(23999.99);
    put(root, SURVEY, &i);
    let mut b = read(root, RECEIPT);
    b["amount"] = json!(23999.99);
    put(root, RECEIPT, &b);
    let run = || command(root, "2026-03-10");
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["receivables"]["supported"], "23999.99");
    assert_eq!(r["books"][0]["receivables"]["overdue"], "0.01");
    i["payments"][0]["fx_rate"] = json!(1.01);
    put(root, SURVEY, &i);
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["receivables"]["supported"], "0");
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "23999.99");
}

#[test]
fn neither_text_nor_a_journal_only_link_can_bypass_invoice_reconciliation() {
    let dir = checkout("acme");
    let root = dir.path();
    let src = "financials/subledger/bank-transactions/havel-druck-march";
    let name = "financials/subledger/bank-transactions/unallocated";
    let mut b = read(root, src);
    b["id"] = json!(name);
    b["description"] = json!("Grant for payroll");
    b["reference"] = json!("private-marker");
    b["reconciled_to"] = json!([]);
    put(root, name, &b);
    let run = || command(root, "2026-04-02");
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["inflows"]["supported"], "3000");
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "1000");
    b.as_object_mut().unwrap().remove("counterparty");
    b["reconciled_to"] = json!(["financials/journal/2026-03/02-receipts"]);
    put(root, name, &b);
    let r = checked(&mut run(), false);
    assert_eq!(r["books"][0]["inflows"]["outside"], "0");
    assert_eq!(r["books"][0]["inflows"]["unresolved"], "1000");
    assert!(!r.to_string().contains("private-marker"));
}

#[test]
fn invoice_numbers_must_be_visible_and_separate_supplier_claims() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut copy = read(root, BILL);
    let key = format!("{BILL}-copy");
    copy["id"] = json!(key);
    copy["payments"] = json!([]);
    copy["status"] = json!("issued");
    for number in [" SS-115 ", "SS-115\u{200b}", "\u{200b}", "   "] {
        copy["supplier_invoice_number"] = json!(number);
        put(root, &key, &copy);
        invalid(&mut command(root, "2026-03-10"));
    }
    copy["supplier_invoice_number"] = json!("SS-115");
    copy["received_at"] = json!("2027-01-23");
    copy["due_at"] = json!("2027-02-22");
    put(root, &key, &copy);
    checked(&mut command(root, "2026-03-10"), true);
    let result = checked(&mut command(root, "2027-01-23"), false);
    assert_eq!(result["books"][0]["payables"]["count"], 2);
    let mut issued = read(root, SURVEY);
    issued["invoice_number"] = json!("LS-2601\u{200b}");
    put(root, SURVEY, &issued);
    invalid(&mut command(root, "2026-03-10"));
}

#[test]
fn an_unlinked_receipt_claimed_by_a_draft_remains_in_review() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut invoice = read(root, SURVEY);
    invoice["status"] = json!("draft");
    put(root, SURVEY, &invoice);
    let mut bank = read(root, RECEIPT);
    bank["reconciled_to"] = json!([]);
    bank.as_object_mut().unwrap().remove("counterparty");
    put(root, RECEIPT, &bank);
    let result = checked(&mut command(root, "2026-03-10"), false);
    assert!(result.to_string().contains("draft_application"));
    assert_eq!(result["books"][0]["inflows"]["unresolved"], "24000");
    assert_eq!(result["books"][0]["receivables"]["payable"], "0");
    invoice["payments"] = json!([]);
    put(root, SURVEY, &invoice);
    checked(&mut command(root, "2026-03-10"), true);
}

#[test]
fn tax_must_not_erase_a_supplier_balance_without_support() {
    let dir = checkout("studio");
    let root = dir.path();
    let mut invoice = read(root, BILL);
    invoice["payments"] = json!([]);
    invoice["status"] = json!("issued");
    fs::remove_file(root.join("financials/subledger/bank-transactions/sightline.yaml")).unwrap();
    invoice["withholding_tax"] = json!({"kind":"example","amount":7200,"rate_pct":1});
    put(root, BILL, &invoice);
    invalid(&mut command(root, "2026-03-10"));
    invoice["withholding_tax"]["amount"] = json!(72);
    put(root, BILL, &invoice);
    let result = checked(&mut command(root, "2026-03-10"), false);
    assert_eq!(result["books"][0]["payables"]["outstanding"], "7128");
    invoice.as_object_mut().unwrap().remove("withholding_tax");
    for (rate, amount) in [(0.1, -7200), (0.0, 100), (-0.1, 100)] {
        invoice["lines"][0]["vat_rate"] = json!(rate);
        invoice["lines"][0]["vat_amount"] = json!(amount);
        invoice["total_vat"] = json!(amount);
        invoice["total_gross"] = json!(7200 + amount);
        put(root, BILL, &invoice);
        invalid(&mut command(root, "2026-03-10"));
    }
}
