use assert_cmd::{Command, cargo::cargo_bin};
use predicates::str::contains;
use serde_json::Value;
use std::path::Path;

fn studio() -> Command {
    let mut command = Command::new(cargo_bin!("corpospec"));
    command
        .args(["consistency", "--corpospec-dir"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/studio"));
    command
}

#[test]
fn expiration_is_inclusive_and_warnings_alone_do_not_close_the_gate() {
    let review = studio()
        .args(["--as-of", "2026-06-30", "--format", "json", "--deny-errors"])
        .assert()
        .success();
    let report: Value = serde_json::from_slice(&review.get_output().stdout).unwrap();
    assert_eq!(report["as_of"], "2026-06-30");
    assert_eq!(report["errors"], 0);
    assert!(report["warnings"].as_u64().unwrap() > 0);

    let args = ["--as-of", "2026-07-01", "--format", "json"];
    let normal = studio().args(args).assert().success();
    let gated = studio().args(args).arg("--deny-errors").assert().code(1);
    assert_eq!(normal.get_output().stdout, gated.get_output().stdout);
    let report: Value = serde_json::from_slice(&gated.get_output().stdout).unwrap();
    assert_eq!(report["as_of"], "2026-07-01");
    assert_eq!(report["errors"], 2);
    assert_eq!(
        report["violations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["check"] == "contract_expiration")
            .count(),
        2
    );
}

#[test]
fn gated_reports_include_the_review_date_in_all_formats() {
    studio()
        .args(["--as-of", "2026-12-30", "--deny-errors"])
        .assert()
        .code(1)
        .stdout(contains("As of 2026-12-30 UTC"))
        .stdout(contains("legal/contracts/mill-house"));
    let review = studio()
        .args(["--as-of", "2026-12-30", "--deny-errors", "--format", "yaml"])
        .assert()
        .code(1);
    let report: Value = serde_yaml::from_slice(&review.get_output().stdout).unwrap();
    assert_eq!(report["as_of"], "2026-12-30");
    assert_eq!(report["errors"], 2);
}

#[test]
fn invalid_calendar_dates_never_produce_a_partial_report() {
    for day in ["2026-02-29", "2026-7-01", "0000-12-31", "2026-07-01T10:00Z"] {
        studio()
            .args(["--as-of", day, "--format", "json"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("YYYY-MM-DD"));
    }
}
