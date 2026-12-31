//! Payment signals are advisory evidence. An exact bank total alone cannot resolve them.
use assert_cmd::Command;
use corpospec_validate::yaml::Budget;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const SALES: &str = "financials/subledger/invoices-issued/mill-survey";
const RECEIPT: &str = "financials/subledger/bank-transactions/mill-survey";
const SECOND: &str = "financials/subledger/bank-transactions/second";
const BILL: &str = "financials/subledger/invoices-received/sightline";
const PAYOUT: &str = "financials/subledger/bank-transactions/sightline";

struct CopyOf(TempDir);

impl CopyOf {
    fn new(name: &str) -> Self {
        fn copy(src: &Path, dst: &Path) {
            fs::create_dir_all(dst).unwrap();
            for entry in fs::read_dir(src).unwrap() {
                let entry = entry.unwrap();
                let target = dst.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy(&entry.path(), &target);
                } else {
                    fs::copy(entry.path(), target).unwrap();
                }
            }
        }
        let examples = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        );
        let root = tempdir().unwrap();
        copy(&examples.join(name), root.path());
        Self(root)
    }
    fn get(&self, key: &str) -> Value {
        Budget::default()
            .parse(&fs::read(self.0.path().join(format!("{key}.yaml"))).unwrap())
            .unwrap()
    }
    fn set(&self, key: &str, v: &Value) {
        fs::write(
            self.0.path().join(format!("{key}.yaml")),
            serde_json::to_vec(v).unwrap(),
        )
        .unwrap();
    }
    fn check(&self, date: &str, pass: bool) -> Value {
        let run = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
            .args([
                "report",
                "collections",
                "--as-of",
                date,
                "--check",
                "--format",
                "json",
                "--corpospec-dir",
            ])
            .arg(self.0.path())
            .assert()
            .code(i32::from(!pass));
        let out = &run.get_output().stdout;
        let parsed: Value = serde_json::from_slice(out).unwrap();
        assert_eq!(parsed["passed"], pass);
        for marker in [
            "private-marker",
            "TS-2026-SP",
            "SS-115",
            "LS-2601",
            "financials/subledger/",
        ] {
            assert!(!String::from_utf8_lossy(out).contains(marker));
        }
        parsed["books"][0].clone()
    }
}

#[test]
fn an_exact_reference_to_another_visible_invoice_requires_review() {
    let dir = CopyOf::new("swim");
    let bank = "financials/subledger/bank-transactions/spring-learning-club";
    let mut row = dir.get(bank);
    row["reference"] = json!(" TS-2026-SP-03 ");
    dir.set(bank, &row);
    let book = dir.check("2026-03-15", false);
    assert!(book.to_string().contains("ambiguous_reference"));
    assert_eq!(book["receivables"]["applied"], "1320");
    assert_eq!(book["receivables"]["outstanding"], "600");
    assert_eq!(book["inflows"]["unresolved"], "600");
    row["reference"] = json!("private-marker TS-2026-SP-03");
    dir.set(bank, &row);
    dir.check("2026-03-15", true);
}

#[test]
fn supplier_numbers_are_scoped_to_the_vendor_and_cutoff() {
    let dir = CopyOf::new("studio");
    let mut bank = dir.get(PAYOUT);
    bank["reference"] = json!("SS-116");
    dir.set(PAYOUT, &bank);
    let mut other = dir.get(BILL);
    let second = "financials/subledger/invoices-received/follow-up";
    other["id"] = json!(second);
    other["received_at"] = json!("2026-03-10");
    other["due_at"] = json!("2026-04-09");
    other["supplier_invoice_number"] = json!("SS-116");
    other["payments"] = json!([]);
    other["status"] = json!("issued");
    dir.set(second, &other);
    dir.check("2026-03-09", true);
    let book = dir.check("2026-03-10", false);
    assert_eq!(book["payables"]["supported"], "0");
    assert!(book.to_string().contains("ambiguous_reference"));
    let mut vendor = dir.get("vendors/sightline");
    vendor["id"] = json!("vendors/another");
    vendor["display_name"] = json!("Different supplier");
    vendor["legal_name"] = json!("Different supplier");
    vendor
        .as_object_mut()
        .unwrap()
        .remove("last_risk_assessment");
    vendor.as_object_mut().unwrap().remove("master_agreement");
    dir.set("vendors/another", &vendor);
    other["vendor"] = vendor["id"].clone();
    dir.set(second, &other);
    let book = dir.check("2026-03-10", false);
    assert_eq!(book["payables"]["supported"], "7200");
    assert!(!book.to_string().contains("ambiguous_reference"));
}

#[test]
fn matching_the_statement_id_alone_does_not_make_two_rows_duplicates() {
    let dir = CopyOf::new("studio");
    let mut invoice = dir.get(SALES);
    invoice["payments"] = json!([
        {"bank_transaction":RECEIPT,"amount":12000},
        {"bank_transaction":SECOND,"amount":12000}
    ]);
    dir.set(SALES, &invoice);
    let registry = "financials/bank-accounts";
    let mut accounts = dir.get(registry);
    accounts["id"] = json!("financials/bank-accounts/private-marker");
    let mut backup = accounts["accounts"][0].clone();
    backup["key"] = json!("backup");
    accounts["accounts"].as_array_mut().unwrap().push(backup);
    dir.set(registry, &accounts);
    let mut one = dir.get(RECEIPT);
    one["amount"] = json!(12000);
    one["bank_statement_id"] = json!("private-marker-Feb");
    dir.set(RECEIPT, &one);
    let mut two = one.clone();
    two["id"] = json!(SECOND);
    two["bank_account"] = accounts["id"].clone();
    two["import_source"] = json!("hbci");
    two["description"] = json!("private-marker");
    dir.set(SECOND, &two);
    let book = dir.check("2026-03-15", false);
    assert_eq!(book.to_string().matches("possible_duplicate").count(), 2);
    assert_eq!(book["receivables"]["applied"], "24000");
    assert_eq!(book["receivables"]["supported"], "0");
    assert_eq!(book["inflows"]["unresolved"], "24000");
    for (field, distinct) in [
        ("reference", "another payment"),
        ("account_key", "backup"),
        ("bank_statement_id", "private-marker-Mar"),
        ("booking_date", "2026-02-21"),
        ("value_date", "2026-02-21"),
    ] {
        let mut separate = two.clone();
        separate[field] = json!(distinct);
        dir.set(SECOND, &separate);
        dir.check("2026-03-15", true);
    }
    for (key, row) in [(RECEIPT, &mut one), (SECOND, &mut two)] {
        row.as_object_mut().unwrap().remove("reference");
        dir.set(key, row);
    }
    dir.check("2026-03-15", true);
}

#[test]
fn require_an_identifiable_statement_for_hbci_and_ebics_invoice_cash() {
    let dir = CopyOf::new("studio");
    for source in ["hbci", "ebics"] {
        let mut row = dir.get(RECEIPT);
        row["import_source"] = json!(source);
        row.as_object_mut().unwrap().remove("bank_statement_id");
        dir.set(RECEIPT, &row);
        let b = dir.check("2026-03-15", false);
        assert!(b.to_string().contains("missing_statement"));
        assert_eq!(b["inflows"]["unresolved"], "24000");
        row["bank_statement_id"] = json!(" \u{200b}");
        dir.set(RECEIPT, &row);
        dir.check("2026-03-15", false);
        row["bank_statement_id"] = json!("private-marker");
        dir.set(RECEIPT, &row);
        dir.check("2026-03-15", true);
    }
}

#[test]
fn an_outside_transfer_does_not_become_invoice_cash_by_reference() {
    let dir = CopyOf::new("studio");
    let key = "financials/subledger/bank-transactions/overhead";
    let mut overhead = dir.get(key);
    overhead["reference"] = json!("SS-115");
    overhead["import_source"] = json!("ebics");
    dir.set(key, &overhead);
    let book = dir.check("2026-03-31", false);
    assert_eq!(book["outflows"]["outside"], "32800");
    assert_eq!(book["outflows"]["unresolved"], "0");
    assert!(!book.to_string().contains("missing_statement"));
}
