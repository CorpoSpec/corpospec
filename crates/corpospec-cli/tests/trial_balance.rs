//! Exercise the public trial-balance command against the release fixtures.
use assert_cmd::Command;
use corpospec_validate::{integrity::content_hash, yaml::Budget};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const TRIAL: &str = "financials/trial-balances/2026-03.yaml";
const POSITION: &str = "financials/cash-positions/2026-03-31.yaml";
const OPENING: &str = "financials/journal/2026-03/01-opening.yaml";
const PAYMENTS: &str = "financials/journal/2026-03/04-payments.yaml";
const BERLIN: &str = "financials/journal/2026-03/03-berlin.yaml";

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        let kind = e.file_type().unwrap();
        if kind.is_dir() {
            copy(&e.path(), &dst);
        } else if kind.is_file() {
            fs::copy(e.path(), dst).unwrap();
        }
    }
}
fn sample() -> TempDir {
    let dir = tempdir().unwrap();
    copy(&examples().join("acme"), &dir.path().join(".corpospec"));
    dir
}

fn report(root: &Path) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "trial-balance"]).arg(root);
    cmd
}
fn checked(cmd: &mut Command, expected: i32) -> Value {
    let out = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(expected);
    let doc: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(doc["reconciled"], expected == 0);
    doc
}

// Rehash domain mutations so they cannot fail solely on stale metadata.
fn change(dir: &TempDir, file: &str, mutate: impl FnOnce(&mut Value)) {
    let path = dir.path().join(".corpospec").join(file);
    let mut value = Budget::default().parse(&fs::read(&path).unwrap()).unwrap();
    mutate(&mut value);
    if value.get("content_hash").is_some() {
        value["content_hash"] = json!(content_hash(&value).unwrap());
    }
    fs::write(path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
}

#[test]
fn public_trial_filters_aliases_and_preserves_every_account_across_formats() {
    let root = examples();
    let mut cmd = report(&root);
    let baseline = checked(
        cmd.args([
            "--corpospec-dir",
            "acme",
            "--as-of",
            "2026-03-31",
            "--entity",
            "entity/company",
        ]),
        0,
    );
    assert_eq!(baseline["validation_errors"], 0);
    assert_eq!(baseline["trials"].as_array().unwrap().len(), 1);
    let t = &baseline["trials"][0];
    assert_eq!(t["status"], "reconciled");
    assert_eq!(t["entity"], "entity/acme-corp");
    assert_eq!(t["as_of"], "2026-03-31");
    assert_eq!(t["generated_at"], "2026-04-03");
    assert_eq!(t["period"], "financials/accounting-periods/2026-03");
    assert_eq!(t["chart"], "financials/chart-of-accounts");
    assert_eq!(t["currency"], "USD");
    assert_eq!(t["journals"], 5);
    assert_eq!(
        t["totals"],
        json!({"debit":"9765300.00","credit":"9765300.00","net":"0.00"})
    );
    let accounts = t["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 12);
    let cash = &accounts[0];
    assert_eq!(cash["code"], "1000");
    assert_eq!(cash["name"], "Operating cash");
    assert_eq!(cash["debit"], "7230000.00");
    assert_eq!(cash["credit"], "1030000.00");
    assert_eq!(cash["net"], "6200000.00");
    assert_eq!(cash["postings"].as_array().unwrap().len(), 3);
    assert_eq!(cash["postings"][0]["source"], "opening");
    assert_eq!(
        cash["postings"][2]["journal"],
        "financials/journal/2026-03/04-payments"
    );
    assert_eq!(cash["postings"][2]["credit"], "1030000.00");
    assert_eq!(cash["postings"][2]["effective_date"], "2026-03-31");
    assert_eq!(cash["postings"][2]["posted_at"], "2026-04-01");
    assert!(
        accounts
            .iter()
            .any(|a| a["code"] == "2100" && a["net"] == "-900000.00")
    );
    let yaml = report(&root)
        .args([
            "--corpospec-dir",
            "acme",
            "--entity",
            "entity/acme-corp",
            "--format",
            "yaml",
            "--check",
        ])
        .assert()
        .success();
    assert_eq!(
        serde_yaml::from_slice::<Value>(&yaml.get_output().stdout).unwrap(),
        baseline
    );
    let text = report(&root)
        .args(["--corpospec-dir", "acme"])
        .assert()
        .success();
    let text = String::from_utf8_lossy(&text.get_output().stdout);
    assert!(text.contains("Closing balances reconciled") && text.contains("9765300.00"));
    assert!(text.contains("Generated 2026-04-03"));
    assert!(text.contains("financials/accounting-periods/2026-03"));
    assert!(text.contains("financials/chart-of-accounts"));
}

#[test]
fn two_snapshots_of_one_close_show_their_distinct_cutoffs_in_every_layout() {
    let dir = sample();
    let data = dir.path().join(".corpospec");
    let working = "financials/trial-balances/march-working.yaml";
    fs::copy(data.join(TRIAL), data.join(working)).unwrap();
    change(&dir, working, |doc| {
        doc["id"] = json!("financials/trial-balances/march-working");
        doc["generated_at"] = json!("2026-04-01");
        doc["derived_from_journal_range"]["last_entry"] =
            json!("financials/journal/2026-03/04-payments");
        let rows = doc["lines"].as_array_mut().unwrap();
        rows.retain(|line| line["account_code"] != "2010");
        let expense = rows
            .iter_mut()
            .find(|line| line["account_code"] == "6300")
            .unwrap();
        expense["debit_total"] = json!(168000);
        expense["ending_balance"] = json!(168000);
    });
    let html = dir.path().join("march.html");
    let result = checked(report(dir.path()).arg("--html").arg(&html), 0);
    let trials = result["trials"].as_array().unwrap();
    assert_eq!(trials.len(), 2);
    let body = fs::read_to_string(html).unwrap();
    for (date, debit) in [("2026-04-01", "9763300.00"), ("2026-04-03", "9765300.00")] {
        let t = trials.iter().find(|t| t["generated_at"] == date).unwrap();
        assert_eq!(t["totals"]["debit"], debit);
        assert!(body.contains(&format!("Generated {date}")));
    }
    assert_eq!(body.matches("financials/chart-of-accounts").count(), 2);
    assert_eq!(
        body.matches("financials/accounting-periods/2026-03")
            .count(),
        2
    );
    assert!(body.contains("@media print") && body.contains("@media screen"));
    change(&dir, working, |doc| {
        doc["generated_at"] = json!("2026-04-03");
    });
    let invalid = checked(&mut report(dir.path()), 1);
    assert!(
        invalid["trials"]
            .as_array()
            .unwrap()
            .iter()
            .all(|trial| trial["chart"].is_null())
    );
}

#[test]
fn empty_selections_are_inspectable_but_never_confirmed() {
    let root = examples();
    for filter in [
        ["--entity", "entity/acme-eu-gmbh"],
        ["--as-of", "2026-03-30"],
    ] {
        let doc = checked(
            report(&root).args(["--corpospec-dir", "acme"]).args(filter),
            1,
        );
        assert_eq!(doc["trials"], json!([]));
        assert_eq!(doc["validation_errors"], 0);
    }
    report(&root)
        .args(["--corpospec-dir", "acme", "--entity", "entity/missing"])
        .assert()
        .success();
    for bad_date in ["2026-02-29", "2026-3-31"] {
        report(&root)
            .args(["--corpospec-dir", "acme", "--as-of", bad_date])
            .assert()
            .code(2);
    }
    report(&root)
        .args(["--corpospec-dir", "missing-company", "--check"])
        .assert()
        .failure();
}

#[test]
fn gross_mismatch_is_rejected_even_when_net_and_total_debits_equal_total_credits() {
    let dir = sample();
    change(&dir, TRIAL, |doc| {
        doc["lines"][0]["debit_total"] = json!(7230000.01);
        doc["lines"][0]["credit_total"] = json!(1030000.01);
    });
    let html = dir.path().join("failed.html");
    let doc = checked(report(dir.path()).arg("--html").arg(&html), 1);
    assert!(doc["validation_errors"].as_u64().unwrap() > 0);
    let t = &doc["trials"][0];
    assert_eq!(t["status"], "invalid");
    assert_eq!(t["accounts"], json!([]));
    assert!(t["totals"].is_null());
    let body = fs::read_to_string(html).unwrap();
    assert!(body.contains("Validation failed") && !body.contains("7,230,000.01"));
}

#[test]
fn a_later_receipt_invalidates_only_cash_snapshots_that_can_see_it() {
    let dir = sample();
    let data = dir.path().join(".corpospec");
    let late = "financials/journal/2026-03/06-late-receipts";
    let path = format!("{late}.yaml");
    fs::copy(
        data.join("financials/journal/2026-03/02-receipts.yaml"),
        data.join(&path),
    )
    .unwrap();
    change(&dir, &path, |doc| {
        doc["id"] = json!(late);
        doc["posted_at"] = json!("2026-04-03");
    });
    change(&dir, TRIAL, |doc| doc["generated_at"] = json!("2026-04-02"));
    change(&dir, POSITION, |doc| {
        doc["journal_entries"]
            .as_array_mut()
            .unwrap()
            .push(json!(late));
    });
    let invalid = checked(&mut report(dir.path()), 1);
    assert_eq!(invalid["trials"][0]["status"], "invalid");
    change(&dir, POSITION, |doc| {
        doc["generated_at"] = json!("2026-04-02");
        doc["journal_entries"].as_array_mut().unwrap().pop();
    });
    let historical = checked(&mut report(dir.path()), 0);
    assert_eq!(historical["trials"][0]["generated_at"], "2026-04-02");
    assert_eq!(historical["trials"][0]["journals"], 5);
}

#[test]
fn reclassification_of_one_cent_of_reserved_cash_invalidates_the_trial() {
    let dir = sample();
    change(&dir, POSITION, |doc| {
        for k in ["ledger_balance", "reporting_balance"] {
            doc["balances"][0][k] = json!(4199999.99);
            doc["balances"][1][k] = json!(1100000.01);
        }
        doc["restricted_cash_total"]["amount"] = json!(1100000.01);
    });
    let doc = checked(&mut report(dir.path()), 1);
    assert_eq!(doc["trials"][0]["status"], "invalid");
    assert!(doc["validation_errors"].as_u64().unwrap() > 0);
}

#[test]
fn no_opening_is_activity_only_and_unkeyed_legacy_books_are_incomplete() {
    let dir = sample();
    change(&dir, POSITION, |doc| {
        doc.as_object_mut().unwrap().remove("trial_balance");
    });
    change(&dir, OPENING, |doc| doc["source"] = json!("manual"));
    let partial = checked(&mut report(dir.path()), 1);
    assert_eq!(partial["validation_errors"], 0);
    assert_eq!(partial["trials"][0]["status"], "activity_only");
    assert_eq!(partial["trials"][0]["journals"], 5);
    change(&dir, TRIAL, |doc| {
        for line in doc["lines"].as_array_mut().unwrap() {
            line.as_object_mut().unwrap().remove("account_code");
        }
    });
    let legacy = checked(&mut report(dir.path()), 1);
    assert_eq!(legacy["validation_errors"], 0);
    assert_eq!(legacy["trials"][0]["status"], "incomplete");
    assert!(legacy["trials"][0]["totals"].is_null());
}

#[test]
fn escaped_private_output_is_create_only_and_preserves_decimal_precision() {
    let dir = sample();
    let code = "06200<&>";
    change(&dir, "financials/chart-of-accounts.yaml", |d| {
        let row = d["accounts"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["code"] == "6200")
            .unwrap();
        row["code"] = json!(code);
        row["name"] = json!("<x>Office expenses & fees");
    });
    for path in [PAYMENTS, TRIAL] {
        change(&dir, path, |d| {
            d["note"] = json!("PRIVATE_NOTE");
            for line in d["lines"].as_array_mut().unwrap() {
                let (new, amount) = match line["account_code"].as_str().unwrap() {
                    "6200" => (code, json!(290000.000_000_001)),
                    "6300" if path == TRIAL => ("6300", json!(169999.999_999_999)),
                    "6300" => ("6300", json!(167999.999_999_999)),
                    _ => continue,
                };
                line["account_code"] = json!(new);
                if path == TRIAL {
                    line["ending_balance"] = amount.clone();
                    line["debit_total"] = amount;
                } else {
                    line["debit"] = amount;
                }
            }
        });
    }
    let html = dir.path().join("balances.html");
    let doc = checked(report(dir.path()).arg("--html").arg(&html), 0);
    assert!(!doc.to_string().contains("PRIVATE_NOTE"));
    let rows = doc["trials"][0]["accounts"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["code"] == code && r["net"] == "290000.000000001")
    );
    let body = fs::read_to_string(&html).unwrap();
    assert!(body.contains("06200&lt;&amp;&gt;") && body.contains("290,000.000000001"));
    assert!(body.contains("Content-Security-Policy") && !body.contains("<script"));
    assert!(!body.contains("PRIVATE_NOTE") && !body.contains(code));
    assert!(body.contains("&lt;x&gt;Office expenses &amp; fees"));
    assert!(body.contains("<details>") && body.contains("financials/journal/2026-03/04-payments"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&html).unwrap().permissions().mode() & 0o077, 0);
    }
    report(dir.path())
        .arg("--html")
        .arg(&html)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(html).unwrap(), body);
}

#[test]
fn reject_rounded_away_source_values_before_writing_a_report() {
    let dir = sample();
    let p = dir.path().join(".corpospec").join(BERLIN);
    let text = fs::read_to_string(&p).unwrap();
    let marker = "fx_rate: 1.1";
    assert!(text.contains(marker));
    let equivalent = text
        .replacen(marker, "fx_rate: &quote 1.10000", 1)
        .replacen(marker, "fx_rate: *quote", 1);
    fs::write(&p, &equivalent).unwrap();
    checked(&mut report(dir.path()), 0);
    let html = dir.path().join("unsafe.html");
    for invalid in ["1.100000000000000000001", "1e-450"] {
        let changed = equivalent.replace("1.10000", invalid);
        fs::write(&p, format!("{changed}\n# PRIVATE_MARKER\n")).unwrap();
        let bad = report(dir.path())
            .args(["--format", "json", "--check", "--html"])
            .arg(&html)
            .assert()
            .failure();
        assert!(!html.exists());
        for data in [&bad.get_output().stdout, &bad.get_output().stderr] {
            let text = String::from_utf8_lossy(data);
            assert!(!text.contains(invalid) && !text.contains("PRIVATE_MARKER"));
        }
    }
}

#[test]
fn metadata_drift_blocks_checked_output_and_the_hash_command_is_read_only() {
    let dir = sample();
    let file = dir.path().join(".corpospec").join(OPENING);
    let mut doc = Budget::default().parse(&fs::read(&file).unwrap()).unwrap();
    let digest = doc["content_hash"].clone();
    assert_eq!(json!(content_hash(&doc).unwrap()), digest);
    doc["description"] = json!("PRIVATE_DRIFT_MARKER");
    let edited = serde_json::to_string_pretty(&doc).unwrap();
    fs::write(&file, &edited).unwrap();
    let blocked = checked(&mut report(dir.path()), 1);
    assert!(!blocked.to_string().contains("PRIVATE_DRIFT_MARKER"));
    assert_eq!(blocked["trials"][0]["status"], "invalid");
    let cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
        .arg("content-hash")
        .arg(&file)
        .args(["--format", "json"])
        .assert()
        .success();
    let hash: Value = serde_json::from_slice(&cmd.get_output().stdout).unwrap();
    assert_eq!(hash, json!({"content_hash":content_hash(&doc).unwrap()}));
    assert_ne!(hash["content_hash"], digest);
    assert_eq!(fs::read_to_string(&file).unwrap(), edited);
}
