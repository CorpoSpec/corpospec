//! Exercise the private aggregate against the public examples. Alter only
//! disposable copies. The API itself must never echo personal evidence.
use assert_cmd::Command;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn example(name: &str) -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join(name)
}

fn training(root: &Path, date: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "training", "--as-of", date, "--corpospec-dir"])
        .arg(root);
    cmd
}

fn private(content: &[u8]) {
    let text = String::from_utf8_lossy(content);
    for marker in [
        "people/",
        "evidence/",
        "entity/",
        "private-marker",
        "admission-rehearsal",
        "Mara",
        "dev-lark",
        "junior-coach",
        "plot-leaders",
        "certificate_ref",
        "score_pct",
    ] {
        assert!(!text.contains(marker), "private training detail disclosed");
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

fn copy(from: &Path, into: &Path) {
    fs::create_dir_all(into).unwrap();
    for file in fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        let kind = file.file_type().unwrap();
        let path = into.join(file.file_name());
        if kind.is_dir() {
            copy(&file.path(), &path);
        } else {
            assert!(kind.is_file());
            fs::copy(file.path(), path).unwrap();
        }
    }
}

#[test]
fn current_roles_and_delivered_operator_days_are_independent_checks() {
    let root = example("swim");
    let swim = gated(&mut training(&root, "2026-06-01"), 0);
    assert_eq!(swim["basis"], "recorded_training_coverage");
    assert_eq!(swim["receipts_verified"], false);
    assert_eq!(swim["current"]["completed"], 4);
    assert_eq!(swim["delivered_sessions"], 12);
    assert_eq!(swim["delivered"]["completed"], 12);
    assert_eq!(swim["days"].as_object().unwrap().len(), 7);
    assert_eq!(swim["days"]["2026-04-18"]["required"], 1);
    assert_eq!(swim["days"]["2026-05-16"]["completed"], 1);
    let expired = gated(&mut training(&root, "2026-09-13"), 1);
    assert_eq!(expired["current"]["expired"], 2);
    assert_eq!(expired["days"], swim["days"]);
    let text = training(&root, "2026-09-13").assert().success();
    private(&text.get_output().stdout);
    let text = String::from_utf8_lossy(&text.get_output().stdout);
    for label in [
        "Review required",
        "2 expired",
        "Operator session-days",
        "2026-05-16",
        "Receipts are unverified",
    ] {
        assert!(text.contains(label), "{label}");
    }
}

#[test]
fn fieldwork_does_not_infer_attendance_and_a_module_alone_cannot_pass() {
    let root = example("fieldwork");
    let record = gated(
        training(&root, "2026-04-30").args(["--entity", "entity/company"]),
        0,
    );
    assert_eq!(record["current"]["subjects"], 4);
    assert_eq!(record["current"]["completed"], 2);
    assert_eq!(record["current"]["outside_scope"], 2);
    assert_eq!(record["delivered_sessions"], 0);
    let yaml = training(&root, "2026-04-30")
        .args(["--entity", "entity/fieldwork", "--format", "yaml"])
        .assert()
        .success();
    private(&yaml.get_output().stdout);
    assert_eq!(
        record,
        serde_yaml::from_slice::<Value>(&yaml.get_output().stdout).unwrap()
    );
    let acme = gated(&mut training(&example("acme"), "2026-06-01"), 1);
    assert!(acme["current"]["missing"].as_u64().unwrap() > 0);
    assert_eq!(acme["current"]["completed"], 0);
    reject(&mut training(&root, "2026-02-29"));
    reject(training(&root, "2026-06-01").args(["--entity", "entity/private-marker"]));
}

#[test]
fn later_or_absent_outcomes_do_not_cover_historical_work() {
    let copy_dir = tempfile::tempdir().unwrap();
    let root = copy_dir.path();
    copy(&example("swim"), root);
    let path = root.join("people/training-completions/admission-rehearsal-junior.yaml");
    let original = fs::read_to_string(&path).unwrap();
    let late = original
        .replace("2026-03-12", "2026-04-05")
        .replace("line-1", "private-marker");
    fs::write(&path, late).unwrap();
    let late = gated(&mut training(root, "2026-06-01"), 1);
    assert_eq!(late["current"]["completed"], 4);
    assert_eq!(late["days"]["2026-04-04"]["overdue"], 1);
    assert_eq!(late["delivered"]["completed"], 11);
    for (old, new) in [
        ("line-1", "line-2"),
        ("line-1", "../private-marker"),
        ("status: completed", "status: started"),
        ("2026-03-12", "2026-03-01"),
    ] {
        assert!(original.contains(old));
        fs::write(&path, original.replace(old, new)).unwrap();
        reject(&mut training(root, "2025-11-01"));
    }
    fs::write(&path, &original).unwrap();
    let hidden = path.with_extension("yml");
    fs::rename(&path, &hidden).unwrap();
    reject(&mut training(root, "2026-06-01"));
    fs::remove_file(&hidden).unwrap();
    let missing = gated(&mut training(root, "2026-06-01"), 1);
    assert_eq!(missing["current"]["missing"], 1);
    assert_eq!(missing["delivered"]["missing"], 6);
}
