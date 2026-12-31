//! The synthetic exit is an overlay. Keep the eight source companies intact.
use assert_cmd::Command;
use corpospec_validate::{integrity::content_hash, yaml::Budget};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

#[path = "transition/operational.rs"]
mod operational;

const EXIT: &str = "entity/lifecycle/studio-exit.yaml";
const CORRECTION: &str = "entity/lifecycle/studio-correction.yaml";

fn workspace_examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn company(name: &str) -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(workspace_examples, PathBuf::from)
        .join(name)
}

fn copy(source: &Path, dest: &Path) {
    fs::create_dir_all(dest).unwrap();
    for item in fs::read_dir(source).unwrap() {
        let item = item.unwrap();
        let target = dest.join(item.file_name());
        if item.file_type().unwrap().is_dir() {
            copy(&item.path(), &target);
        } else {
            fs::copy(item.path(), target).unwrap();
        }
    }
}

fn studio() -> TempDir {
    overlay("studio")
}

fn overlay(name: &str) -> TempDir {
    let temp = tempdir().unwrap();
    copy(&company(name), temp.path());
    // The overlay is a test scenario kept separate from exported company records.
    let scenario = workspace_examples().join("flows/transition").join(name);
    copy(&scenario, temp.path());
    temp
}

fn edit(file: PathBuf, mutate: impl FnOnce(&mut Value)) {
    let mut v = Budget::default().parse(&fs::read(&file).unwrap()).unwrap();
    mutate(&mut v);
    if v.get("content_hash").is_some() {
        v["content_hash"] = json!(content_hash(&v).unwrap());
    }
    fs::write(file, serde_json::to_string(&v).unwrap()).unwrap();
}

fn command(dir: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "transition", "--as-of", day, "--corpospec-dir"])
        .arg(dir);
    cmd
}
fn checked(cmd: &mut Command, passed: bool) -> Value {
    let result = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!passed));
    let v: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(v["passed"], passed);
    v
}

#[test]
fn late_corrections_and_independent_entities_have_separate_timelines() {
    let dir = studio();
    let run = || command(dir.path(), "2026-03-31");
    let html = dir.path().join("private.html");
    let original = checked(run().arg("--html").arg(&html), false);
    assert_eq!(original["known_on"], "2026-03-31");
    assert_eq!(original["entities"][0]["entity"], "entity/studio");
    assert_eq!(original["entities"][0]["status"], "dissolved");
    assert_eq!(original["entities"][0]["terminal_on"], "2026-03-26");
    assert_eq!(original["entities"][1]["status"], "active");
    let items = original["work"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["id"], "legal/contracts/mill-house");
    assert_eq!(items[0]["entity"], "entity/studio");
    assert_eq!(items[1]["id"], "legal/contracts/sightline");
    assert!(items[1]["entity"].is_null());
    assert_eq!(
        items[2]["id"],
        "financials/subledger/invoices-issued/mill-design"
    );
    assert_eq!(items[3]["schema"], "agreement-obligation");
    let page = fs::read_to_string(&html).unwrap();
    let data = page
        .split_once(r#"<script id="data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(serde_json::from_str::<Value>(data).unwrap(), original);
    for hidden in [
        "studio-correction",
        "workshop-pause",
        "Synthetic mistaken",
        "Granite Loom",
        "content_hash",
    ] {
        assert!(!page.contains(hidden), "{hidden}");
    }
    run().arg("--html").arg(&html).assert().failure();
    assert_eq!(fs::read_to_string(&html).unwrap(), page);
    let corrected = checked(run().args(["--known-on", "2026-04-04"]), true);
    assert_eq!(corrected["entities"][0]["status"], "active");
    assert_eq!(corrected["entities"][1]["status"], "active");
    assert!(corrected["work"].as_array().unwrap().is_empty());
    assert!(
        corrected["entities"][0]["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "entity/lifecycle/studio-exit" && e["disposition"] == "superseded")
    );
    let later = checked(run().args(["--known-on", "2026-04-05"]), true);
    assert_eq!(later["entities"][0], corrected["entities"][0]);
    assert_eq!(later["entities"][1]["status"], "inactive");
    let workshop = checked(run().args(["--entity", "entity/company-workshop"]), true);
    assert_eq!(workshop["entities"], json!([original["entities"][1]]));
    assert!(workshop["work"].as_array().unwrap().is_empty());
}

#[test]
fn never_guess_status_before_an_entry_or_without_a_recording_day() {
    let acme = company("acme");
    let berlin = |day| {
        let mut cmd = command(&acme, day);
        cmd.args(["--entity", "entity/company-eu-gmbh"]);
        cmd
    };
    let original = checked(&mut berlin("2025-09-18"), false);
    assert_eq!(original["entities"][0]["history"], "unobserved");
    assert!(original["entities"][0]["status"].is_null());
    let later = checked(
        berlin("2025-09-18").args(["--known-on", "2025-09-19"]),
        true,
    );
    assert_eq!(later["entities"][0]["status"], "active");
    let parent = checked(
        command(&acme, "2026-01-01").args(["--entity", "entity/company"]),
        false,
    );
    assert!(parent["entities"][0]["status"].is_null());
    let dir = studio();
    let entry = dir.path().join("entity/lifecycle/studio-entry.yaml");
    edit(entry.clone(), |v| {
        v.as_object_mut().unwrap().remove("recorded_date");
    });
    let review = checked(&mut command(dir.path(), "2026-03-31"), false);
    assert_eq!(review["entities"][0]["history"], "unsupported");
    assert_eq!(review["entities"][1]["status"], "active");
    fs::remove_file(entry).unwrap();
    let partial = checked(&mut command(dir.path(), "2026-03-31"), false);
    assert_eq!(partial["entities"][0]["history"], "partial");
    assert_eq!(partial["entities"][0]["status"], "dissolved");
    assert_eq!(partial["work"].as_array().unwrap().len(), 4);
}

#[test]
fn paid_in_the_checkout_does_not_establish_a_payment_by_the_cutoff() {
    let dir = studio();
    edit(dir.path().join(EXIT), |v| {
        v["effective_date"] = json!("2026-02-15");
        v["recorded_date"] = json!("2026-02-15");
    });
    let run = |day| {
        checked(
            command(dir.path(), day).args(["--entity", "entity/studio"]),
            false,
        )
    };
    let pending = run("2026-02-19");
    let row = &pending["work"][2];
    assert_eq!(
        row["id"],
        "financials/subledger/invoices-issued/mill-survey"
    );
    assert!(
        row["reason"]
            .as_str()
            .unwrap()
            .contains("timing unconfirmed")
    );
    assert_eq!(run("2026-02-20")["work"].as_array().unwrap().len(), 2);
    let payable = run("2026-02-16");
    assert!(
        payable["work"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["schema"] == "invoice-received")
    );
}

#[test]
fn invalid_cutoffs_broken_history_and_tampered_content_fail_closed() {
    let dir = studio();
    let run = || command(dir.path(), "2026-03-31");
    command(dir.path(), "2026-02-29").assert().failure();
    run().args(["--known-on", "2026-2-01"]).assert().failure();
    run().args(["--entity", "entity/absent"]).assert().failure();
    let correction = dir.path().join(CORRECTION);
    let original = fs::read(&correction).unwrap();
    for (field, val) in [
        ("entity", "entity/workshop"),
        ("corrects", "entity/lifecycle/studio-correction"),
        ("recorded_date", "2026-03-27"),
        ("event", "registry_entry"),
        ("counterparty", "entity/company"),
    ] {
        fs::write(&correction, &original).unwrap();
        edit(correction.clone(), |v| v[field] = json!(val));
        let failure = run().args(["--format", "json"]).assert().failure();
        assert!(failure.get_output().stdout.is_empty());
    }
    fs::write(&correction, original).unwrap();
    fs::write(
        dir.path().join(EXIT),
        fs::read_to_string(dir.path().join(EXIT))
            .unwrap()
            .replace("deregistration", "merger_into"),
    )
    .unwrap();
    run().assert().failure();
}

#[test]
fn current_contract_status_cannot_hide_work_at_an_earlier_close() {
    let dir = studio();
    let root = dir.path();
    edit(
        root.join("financials/subledger/invoices-issued/mill-design.yaml"),
        |v| v["status"] = json!("draft"),
    );
    edit(
        root.join("legal/agreements/obligations/tender-set.yaml"),
        |v| {
            v["closed_on"] = json!("2026-03-26");
            v["status"] = json!("satisfied");
            v["evidence"] = json!(["governance/decisions/0001-fixed-fee"]);
        },
    );
    let paths =
        ["mill-house", "sightline"].map(|file| root.join(format!("legal/contracts/{file}.yaml")));
    edit(paths[0].clone(), |v| v["status"] = json!("expired"));
    edit(paths[1].clone(), |v| {
        v["status"] = json!("terminated");
        v.as_object_mut().unwrap().remove("expiration_date");
    });
    let earlier = checked(&mut command(root, "2026-03-31"), false);
    let work = earlier["work"].as_array().unwrap();
    assert_eq!(work.len(), 2);
    assert!(work.iter().all(
        |r| r["schema"] == "contract" && r["reason"].as_str().unwrap().contains("unconfirmed")
    ));
    // An expiration date covers the whole final day.
    for path in &paths {
        edit(path.clone(), |v| v["expiration_date"] = json!("2026-03-31"));
    }
    assert_eq!(
        checked(&mut command(root, "2026-03-31"), false)["work"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let later = checked(&mut command(root, "2026-04-01"), true);
    assert!(later["work"].as_array().unwrap().is_empty());
}

#[test]
fn an_unavailable_or_draft_document_cannot_clear_a_handoff() {
    let dir = studio();
    let root = dir.path();
    edit(
        root.join("legal/agreements/obligations/tender-set.yaml"),
        |v| {
            v["closed_on"] = json!("2026-03-26");
            v["status"] = json!("satisfied");
            v["evidence"] = json!(["financials/subledger/invoices-issued/mill-design"]);
        },
    );
    let bill = root.join("financials/subledger/invoices-issued/mill-design.yaml");
    for (status, when, flag) in [
        ("issued", "2026-04-02", true),
        ("draft", "2026-03-26", true),
        ("issued", "2026-03-26", false),
    ] {
        edit(bill.clone(), |v| {
            v["status"] = json!(status);
            v["issued_at"] = json!(when);
            v["due_at"] = json!("2026-04-30");
        });
        let result = checked(&mut command(root, "2026-03-31"), false);
        assert_eq!(
            result["work"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["reason"] == "Closure evidence unavailable at cutoff"),
            flag
        );
    }
}

// Remove unrelated review items to expose an erroneous green terminal check.
fn closed_studio() -> TempDir {
    let dir = studio();
    let root = dir.path();
    edit(
        root.join("financials/subledger/invoices-issued/mill-design.yaml"),
        |v| v["status"] = json!("draft"),
    );
    edit(
        root.join("legal/agreements/obligations/tender-set.yaml"),
        |v| {
            v["closed_on"] = json!("2026-03-26");
            v["status"] = json!("satisfied");
            v["evidence"] = json!(["governance/decisions/0001-fixed-fee"]);
        },
    );
    for name in ["mill-house", "sightline"] {
        edit(root.join(format!("legal/contracts/{name}.yaml")), |v| {
            v["status"] = json!("expired");
            v["expiration_date"] = json!("2026-03-30");
        });
    }
    dir
}

#[test]
fn terminal_review_needs_approved_resolution_evidence_for_the_obligation_agreement() {
    let dir = closed_studio();
    let root = dir.path();
    let resolution = "governance/resolutions/001-tender";
    let alias = "legal/contracts/mill-alias";
    let contract = "legal/contracts/mill-house";
    let other = "legal/contracts/sightline";
    let duty = "legal/agreements/obligations/tender-set";
    edit(root.join(format!("{contract}.yaml")), |v| {
        v["id"] = json!(alias)
    });
    edit(root.join(format!("{duty}.yaml")), |v| {
        v["evidence"] = json!([resolution])
    });
    fs::create_dir_all(root.join("governance/resolutions")).unwrap();
    let item = |n, outcome: &str, related: Option<&str>| json!({"number":n, "subject":"Tender set", "outcome":outcome,"related_contract":related});
    let approved = item(1, "approved", Some(alias));
    let rejected = item(2, "rejected", Some(contract));
    let other_approval = item(1, "approved", Some(other));
    let general = item(1, "approved", None);
    for (items, links, pass) in [
        (json!([approved]), json!([]), true),
        (json!([rejected]), json!([]), false),
        (json!([item(1, "deferred", Some(alias))]), json!([]), false),
        (json!([item(1, "withdrawn", Some(alias))]), json!([]), false),
        (json!([]), json!([contract]), false),
        (json!([approved, rejected]), json!([]), false),
        (json!([other_approval, rejected]), json!([contract]), false),
        (json!([other_approval]), json!([contract]), false),
        (json!([general]), json!([]), false),
        (json!([general]), json!([contract, other]), false),
        (json!([general]), json!([contract]), true),
        (
            json!([approved, item(2, "rejected", Some(other))]),
            json!([]),
            true,
        ),
    ] {
        let value = json!({
            "id":resolution, "entity":"entity/studio", "date":"2026-03-26",
            "procedure":"meeting", "decision_makers":["people/team/ellen"],
            "related_contracts":links, "items":items
        });
        fs::write(root.join(format!("{resolution}.yaml")), value.to_string()).unwrap();
        let result = checked(&mut command(root, "2026-03-31"), pass);
        assert_eq!(result["work"].as_array().unwrap().len(), usize::from(!pass));
        if !pass {
            assert_eq!(result["work"][0]["id"], duty);
        }
    }
    let path = root.join(format!("{resolution}.yaml"));
    edit(path.clone(), |v| v["decision_makers"] = json!([]));
    assert_eq!(
        checked(&mut command(root, "2026-03-31"), false)["work"][0]["id"],
        duty
    );
    edit(path, |v| {
        v["decision_makers"] = json!(["people/team/ellen"]);
        v["date"] = json!("2026-04-01");
    });
    assert_eq!(
        checked(&mut command(root, "2026-03-31"), false)["work"][0]["id"],
        duty
    );
    let known_at_close = checked(
        command(root, "2026-04-01").args(["--known-on", "2026-03-31"]),
        false,
    );
    assert_eq!(known_at_close["work"][0]["id"], duty);
    checked(&mut command(root, "2026-04-01"), true);
}

#[test]
fn terminal_review_leaves_signed_refunds_on_both_sides_in_the_queue() {
    let dir = closed_studio();
    let root = dir.path();
    let run = || command(root, "2026-03-31");
    let baseline = checked(&mut run(), true);
    assert_eq!(baseline["entities"][0]["status"], "dissolved");
    assert_eq!(baseline["work"], json!([]));
    for (side, name) in [("issued", "mill-survey"), ("received", "sightline")] {
        let id = format!("financials/subledger/invoices-{side}/{name}");
        let invoice = root.join(format!("{id}.yaml"));
        let bank = root.join(format!(
            "financials/subledger/bank-transactions/{name}.yaml"
        ));
        let normal_invoice = fs::read(&invoice).unwrap();
        let normal_bank = fs::read(&bank).unwrap();
        edit(invoice.clone(), |v| {
            for pointer in [
                "/lines/0/unit_price",
                "/lines/0/total_net",
                "/total_net",
                "/total_gross",
                "/payments/0/amount",
            ] {
                let n = v.pointer_mut(pointer).unwrap();
                *n = json!(-n.as_i64().unwrap());
            }
        });
        edit(bank.clone(), |v| {
            v["amount"] = json!(-v["amount"].as_i64().unwrap())
        });
        let result = checked(&mut run(), false);
        let work = result["work"].as_array().unwrap();
        assert_eq!(work.len(), 1);
        assert_eq!(work[0]["id"], id);
        assert!(work[0]["reason"].as_str().unwrap().contains("Credit"));
        fs::write(invoice, normal_invoice).unwrap();
        fs::write(bank, normal_bank).unwrap();
    }
}

#[test]
fn shared_deposits_and_other_customers_do_not_establish_a_dated_payment() {
    let dir = studio();
    let root = dir.path();
    let path = root.join("financials/subledger/bank-transactions/mill-survey.yaml");
    let original = fs::read(&path).unwrap();
    let pending = || {
        let result = checked(&mut command(root, "2026-03-31"), false);
        result["work"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "financials/subledger/invoices-issued/mill-survey")
    };
    assert!(!pending());
    edit(path.clone(), |v| {
        v["amount"] = json!(25000);
        v["booking_date"] = json!("2026-03-24");
        v["value_date"] = json!("2026-03-24");
        v["reconciled_to"]
            .as_array_mut()
            .unwrap()
            .push(json!("financials/subledger/invoices-issued/mill-design"));
    });
    assert!(pending());
    fs::write(&path, original).unwrap();
    edit(path, |v| {
        v["counterparty"] = json!("commercial/customers/drift-press")
    });
    assert!(pending());
}

const CASH: &str = "financials/subledger/bank-transactions/mill-survey";
const BILL: &str = "financials/subledger/invoices-issued/mill-survey";
const SUPPLIER: &str = "financials/subledger/invoices-received/sightline";

fn queued_bills(root: &Path, day: &str, known: &str, expected: &[&str]) {
    let report = checked(
        command(root, day).args(["--entity", "entity/company", "--known-on", known]),
        expected.is_empty(),
    );
    let mut bills: Vec<_> = report["work"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    bills.sort_unstable();
    assert_eq!(bills, expected);
    assert!(!report.to_string().contains("PRIVATE-STATEMENT"));
}

#[test]
fn terminal_payment_needs_statement_provenance_an_account_and_the_expected_party() {
    let dir = closed_studio();
    let root = dir.path();
    let check = |ids: &[&str]| queued_bills(root, "2026-03-31", "2026-03-31", ids);
    for (name, source, id) in [
        ("mill-survey", "hbci", BILL),
        ("sightline", "ebics", SUPPLIER),
    ] {
        let path = root.join(format!(
            "financials/subledger/bank-transactions/{name}.yaml"
        ));
        let original = fs::read(&path).unwrap();
        edit(path.clone(), |v| v["import_source"] = json!(source));
        check(&[id]);
        edit(path.clone(), |v| {
            v["bank_statement_id"] = json!("PRIVATE-STATEMENT")
        });
        check(&[]);
        edit(path.clone(), |v| {
            v.as_object_mut().unwrap().remove("counterparty");
        });
        check(&[id]);
        fs::write(path, original).unwrap();
    }
    // A legacy registry may omit account keys even with a single account.
    edit(root.join("financials/bank-accounts.yaml"), |v| {
        v["accounts"][0].as_object_mut().unwrap().remove("key");
    });
    for b in fs::read_dir(root.join("financials/subledger/bank-transactions")).unwrap() {
        edit(b.unwrap().path(), |v| {
            v.as_object_mut().unwrap().remove("account_key");
        });
    }
    check(&[BILL, SUPPLIER]);
}

#[test]
fn distinct_record_ids_do_not_establish_distinct_bank_movements() {
    let dir = closed_studio();
    let root = dir.path();
    let first = root.join(format!("{CASH}.yaml"));
    let second = root.join(format!("{CASH}-copy.yaml"));
    let alias = format!("{CASH}-alias");
    edit(first.clone(), |v| v["amount"] = json!(12000));
    fs::copy(first, &second).unwrap();
    edit(second.clone(), |v| v["id"] = json!(alias));
    edit(root.join(format!("{BILL}.yaml")), |v| {
        v["payments"] = json!([
            {"bank_transaction": CASH, "amount": 12000},
            {"bank_transaction": format!("{CASH}-copy"), "amount": 12000}
        ]);
    });
    let day = "2026-03-31";
    queued_bills(root, day, day, &[BILL]);
    edit(second, |v| v["booking_date"] = json!("2026-04-01"));
    queued_bills(root, "2026-04-01", day, &[BILL]);
    queued_bills(root, day, "2026-04-01", &[BILL]);
    queued_bills(root, "2026-04-01", "2026-04-01", &[]);
}

#[test]
fn only_visible_invoices_can_turn_an_opaque_bank_reference_into_a_conflict() {
    let dir = closed_studio();
    let root = dir.path();
    let design = "financials/subledger/invoices-issued/mill-design";
    let dest = "financials/subledger/bank-transactions/mill-design";
    let first = root.join(format!("{CASH}.yaml"));
    let next = root.join(format!("{dest}.yaml"));
    let last = "2026-03-31";
    let tomorrow = "2026-04-01";
    edit(first.clone(), |v| v["reference"] = json!("LS-2602"));
    fs::copy(&first, &next).unwrap();
    edit(next, |v| {
        v["id"] = json!(dest);
        v["amount"] = json!(38400);
        v["booking_date"] = json!(tomorrow);
        v["value_date"] = json!(tomorrow);
        v["reconciled_to"] = json!([design]);
    });
    edit(root.join(format!("{design}.yaml")), |v| {
        v["status"] = json!("paid");
        v["issued_at"] = json!(tomorrow);
        v["payments"] = json!([{"bank_transaction": dest, "amount": 38400}]);
    });
    queued_bills(root, last, tomorrow, &[]);
    queued_bills(root, tomorrow, last, &[]);
    queued_bills(root, tomorrow, tomorrow, &[BILL]);
    edit(first, |v| v["reference"] = json!("LS-2601"));
    queued_bills(root, tomorrow, tomorrow, &[]);
}

#[test]
fn later_duplicate_supplier_numbers_do_not_taint_prior_payment_evidence() {
    let dir = closed_studio();
    let root = dir.path();
    let bank = "financials/subledger/bank-transactions/sightline";
    let bill = format!("{SUPPLIER}-again");
    let later = format!("{bank}-again");
    let first = "2026-03-31";
    let next = "2026-04-01";
    let copy_as = |src: &str, dst: &str| {
        let new = root.join(format!("{dst}.yaml"));
        fs::copy(root.join(format!("{src}.yaml")), &new).unwrap();
        new
    };
    edit(copy_as(bank, &later), |v| {
        v["id"] = json!(later);
        v["booking_date"] = json!(next);
        v["value_date"] = json!(next);
        v["reconciled_to"] = json!([bill]);
    });
    let copy = copy_as(SUPPLIER, &bill);
    edit(copy.clone(), |v| {
        v["id"] = json!(bill);
        v["received_at"] = json!(next);
        v["due_at"] = json!("2026-04-30");
        v["payments"][0]["bank_transaction"] = json!(later);
    });
    queued_bills(root, first, next, &[]);
    queued_bills(root, next, first, &[]);
    let failed = command(root, next)
        .args(["--check", "--format", "json"])
        .assert()
        .failure();
    assert!(failed.get_output().stdout.is_empty());
    edit(copy, |v| v["supplier_invoice_number"] = json!("SS-116"));
    // The first payment's reference on the second payment is still ambiguous.
    queued_bills(root, next, next, &[&bill]);
    edit(root.join(format!("{later}.yaml")), |v| {
        v["reference"] = json!("SS-116")
    });
    queued_bills(root, next, next, &[]);
}

#[test]
fn fully_allocated_groups_and_net_settlements_still_need_handoff_review() {
    let dir = closed_studio();
    let root = dir.path();
    let design = "financials/subledger/invoices-issued/mill-design";
    let day = "2026-03-31";
    edit(root.join(format!("{design}.yaml")), |v| {
        v["status"] = json!("paid");
        v["payments"] = json!([{"bank_transaction": CASH, "amount": 38400}]);
    });
    edit(root.join(format!("{CASH}.yaml")), |v| {
        v["amount"] = json!(62400);
        v["reconciled_to"] = json!([BILL, design]);
        v["booking_date"] = json!("2026-03-24");
        v["value_date"] = json!("2026-03-24");
    });
    edit(root.join(format!("{SUPPLIER}.yaml")), |v| {
        v["withholding_tax"] = json!({"amount":720,"rate_pct":10,"kind":"example"});
        v["payments"][0]["amount"] = json!(6480);
    });
    edit(
        root.join("financials/subledger/bank-transactions/sightline.yaml"),
        |v| {
            v["amount"] = json!(-6480);
        },
    );
    let mut run = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    checked(
        run.args(["report", "collections", "--as-of", day, "--corpospec-dir"])
            .arg(root),
        true,
    );
    queued_bills(root, day, day, &[design, BILL, SUPPLIER]);
}
