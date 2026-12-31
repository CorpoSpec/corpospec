//! The synthetic exit is an overlay. Keep the eight source companies intact.
use assert_cmd::Command;
use corpospec_validate::{integrity::content_hash, yaml::Budget};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const EXIT: &str = "entity/lifecycle/studio-exit.yaml";
const CORRECTION: &str = "entity/lifecycle/studio-correction.yaml";

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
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
    let temp = tempdir().unwrap();
    copy(&examples().join("studio"), temp.path());
    copy(&examples().join("flows/transition/studio"), temp.path());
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
    let company = examples().join("acme");
    let berlin = |day| {
        let mut cmd = command(&company, day);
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
        command(&company, "2026-01-01").args(["--entity", "entity/company"]),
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
