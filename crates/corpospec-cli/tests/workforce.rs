//! Public example dates and adversarial copies. No test writes to the source.
use assert_cmd::Command;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn acme() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join("acme")
}

fn workforce(company: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "workforce", "--as-of", day, "--corpospec-dir"])
        .arg(company);
    cmd
}

fn private(stream: &[u8]) {
    let text = String::from_utf8_lossy(stream);
    for marker in [
        "people/team/",
        "evidence/",
        "private-marker",
        "A second engineer",
        "13000",
        "9360",
    ] {
        assert!(!text.contains(marker), "unexpected private detail");
    }
}

fn gated(cmd: &mut Command, code: i32) -> Value {
    let result = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(code);
    private(&result.get_output().stdout);
    private(&result.get_output().stderr);
    serde_json::from_slice(&result.get_output().stdout).unwrap()
}

fn reject(cmd: &mut Command) {
    let result = cmd.args(["--format", "json"]).assert().failure();
    assert!(result.get_output().stdout.is_empty());
    private(&result.get_output().stderr);
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for file in fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        let kind = file.file_type().unwrap();
        let output = to.join(file.file_name());
        if kind.is_dir() {
            copy(&file.path(), &output);
        } else {
            assert!(kind.is_file());
            fs::copy(file.path(), output).unwrap();
        }
    }
}

#[test]
fn readiness_follows_service_and_calendar_deadlines_in_each_entity() {
    let root = acme();
    let due = gated(&mut workforce(&root, "2026-01-25"), 1);
    assert_eq!(due["due"], 1);
    assert_eq!(due["overdue"], 0);
    assert_eq!(due["entries"][0]["state"], "due");
    assert!(!due.to_string().contains("2026-01-27"));
    assert!(!due.to_string().contains("berlin-pilot"));
    let cmd = workforce(&root, "2026-01-26").assert().success();
    private(&cmd.get_output().stdout);
    let text = String::from_utf8_lossy(&cmd.get_output().stdout);
    for label in [
        "Review required",
        "Requisition  people/hiring/reqs/platform-operations · seat 1",
        "Mandatory tasks · 2 of 4 complete",
        "Due 2026-01-25  restore · overdue · 1 day late",
    ] {
        assert!(text.contains(label), "{label}");
    }
    let completed = gated(&mut workforce(&root, "2026-02-13"), 0);
    assert_eq!(completed["ready"], 1);
    let task = &completed["entries"][0]["tasks"][2];
    assert_eq!(task["timing"], "completed_late");
    assert_eq!(task["days_late"], 2);
    let berlin = gated(
        workforce(&root, "2026-04-02").args(["--entity", "entity/company-eu-gmbh"]),
        1,
    );
    assert_eq!(berlin["entity"], "entity/acme-eu-gmbh");
    assert_eq!(berlin["entries"][0]["route"], "direct");
    assert_eq!(berlin["entries"][0]["state"], "pending");
    assert!(berlin["entries"][0]["requisition"].is_null());
    let ready = gated(&mut workforce(&root, "2026-04-07"), 0);
    assert_eq!(ready["ready"], 2);
    let ended = gated(
        workforce(&root, "2026-10-01").args(["--entity", "entity/acme-eu-gmbh"]),
        1,
    );
    assert_eq!(ended["active"], 0);
    assert_eq!(ended["entries"][0]["state"], "ended");
    reject(&mut workforce(&root, "2026-02-30"));
    reject(workforce(&root, "2026-04-01").args(["--entity", "entity/private-marker"]));
}

#[test]
fn omissions_and_wrong_evidence_cannot_turn_a_paid_employee_into_a_ready_employee() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy(&acme(), root);
    let entry = root.join("people/hiring/entries/platform-operations.yaml");
    let original = fs::read_to_string(&entry).unwrap();
    // The payroll statement stays in place in all four cases.
    assert!(
        root.join("people/payroll/payslips/2026-03-platform.yaml")
            .is_file()
    );
    let (partial, _) = original.split_once("  - key: first-release").unwrap();
    fs::write(&entry, partial).unwrap();
    let body = gated(&mut workforce(root, "2026-04-15"), 1);
    assert_eq!(body["overdue"], 1);
    assert_eq!(body["entries"][0]["tasks"][3]["key"], "first-release");
    for (old, new) in [
        ("seat: 1", "seat: 2"),
        (
            "evidence/induction/platform-restore",
            "people/payroll/payslips/2026-03-platform",
        ),
        (
            "evidence/induction/platform-restore",
            "evidence/payroll/2026-03-platform.pdf",
        ),
        (
            "evidence/induction/platform-restore",
            "evidence/employment/platform-operations-2026.pdf",
        ),
        (
            "evidence/induction/platform-restore",
            "evidence/induction/platform-sandbox",
        ),
        (
            "evidence/headcount/us-platform-2025",
            "evidence/employment/berlin-pilot-2026.pdf",
        ),
        ("2026-01-25", "2026-03-25"),
        (
            "evidence/induction/platform-restore",
            "evidence/../private-marker",
        ),
    ] {
        assert!(original.contains(old));
        fs::write(&entry, original.replace(old, new)).unwrap();
        // Full validation must reject contradictions even before the hire.
        reject(&mut workforce(root, "2025-11-18"));
    }
    fs::write(&entry, &original).unwrap();
    let hidden = entry.with_extension("yml");
    fs::rename(&entry, &hidden).unwrap();
    reject(&mut workforce(root, "2026-04-15"));
    fs::remove_file(hidden).unwrap();
    let missing = gated(&mut workforce(root, "2026-04-15"), 1);
    assert_eq!(missing["unlinked_contracts"], 1);
    assert_eq!(missing["unmatched_seats"], 1);
    assert_eq!(missing["ready"], 1);
}
