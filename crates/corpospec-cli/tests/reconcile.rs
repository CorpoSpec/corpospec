use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};
use std::path::Path;

fn reconcile() -> Command {
    let mut cmd = Command::cargo_bin("corpospec").expect("CLI");
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["reconcile", "examples/flows/factory.json"]);
    cmd
}

#[test]
fn cli_reports_differences_before_exiting_nonzero() {
    let result = reconcile()
        .args(["examples/flows/reconcile-factory.json", "--format", "json"])
        .assert()
        .success();
    let json: Value = serde_json::from_slice(&result.get_output().stdout).expect("report");
    assert_eq!(json["passed"], true);
    let mut input: Value = serde_json::from_str(include_str!(
        "../../../examples/flows/reconcile-factory.json"
    ))
    .expect("input");
    input["recorded"][1]["period"] = json!(4);
    let result = reconcile()
        .args(["-", "--format", "yaml"])
        .write_stdin(input.to_string())
        .assert()
        .failure();
    let report: Value = serde_yaml::from_slice(&result.get_output().stdout).expect("report");
    assert_eq!(report["passed"], false);
    assert_eq!(report["lines"][0]["differences"][0], "timing");
    reconcile()
        .arg("-")
        .write_stdin(input.to_string())
        .assert()
        .failure()
        .stdout(predicate::str::contains("sale-a"));
}

#[test]
fn invalid_ledgers_produce_no_report_or_private_values() {
    let valid = include_str!("../../../examples/flows/reconcile-factory.json");
    for invalid in [
        valid.replacen('{', "{\"private-field\":true,", 1),
        valid.replacen('{', "{\"unit\":\"private-field\",", 1),
        valid.replacen("1200", "1200.0", 1),
        valid.replacen("reconcile/v1", "reconcile/v2", 1),
        " ".repeat(1_048_577),
    ] {
        reconcile()
            .arg("-")
            .write_stdin(invalid)
            .assert()
            .failure()
            .stdout("")
            .stderr(predicate::str::contains("private-field").not());
    }
}

#[test]
fn schema_is_strict_and_either_input_can_be_piped() {
    let schema = Command::cargo_bin("corpospec")
        .expect("CLI")
        .args(["reconcile", "--schema"])
        .assert()
        .success();
    let value: Value = serde_json::from_slice(&schema.get_output().stdout).expect("schema");
    assert_eq!(value["title"], "Ledger");
    assert_eq!(value["additionalProperties"], false);
    assert_eq!(value["$defs"]["Recorded"]["additionalProperties"], false);
    let mut cli = Command::cargo_bin("corpospec").expect("CLI");
    cli.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["reconcile", "-", "examples/flows/reconcile-factory.json"])
        .write_stdin(include_str!("../../../examples/flows/factory.json"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Matched 4 of 4"));
}

#[test]
fn positionally_encoded_structs_cannot_bypass_the_ledger_schema() {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../examples/flows/reconcile-factory.json"
    ))
    .expect("ledger");
    value["expected"][0] = json!(["sale-a", 2, 3200]);
    reconcile()
        .arg("-")
        .write_stdin(value.to_string())
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn portfolio_uses_the_same_command_and_reports_native_differences() {
    let schema = Command::cargo_bin("corpospec")
        .expect("CLI")
        .args(["reconcile", "--portfolio-schema"])
        .assert()
        .success();
    let schema: Value = serde_json::from_slice(&schema.get_output().stdout).expect("schema");
    assert_eq!(schema["title"], "Portfolio");
    assert_eq!(schema["$defs"]["Account"]["additionalProperties"], false);
    let sample = include_str!("../../../examples/flows/portfolio-factory.json");
    reconcile()
        .arg("-")
        .write_stdin(sample)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "financials/accounts/export (EUR-cent)  matched",
        ));
    let mut portfolio: Value = serde_json::from_str(sample).expect("portfolio");
    portfolio["accounts"][1]["recorded"][0]["amount"] = json!(1201);
    let failed = reconcile()
        .args(["-", "--format", "json"])
        .write_stdin(portfolio.to_string())
        .assert()
        .failure();
    let report: Value = serde_json::from_slice(&failed.get_output().stdout).expect("report");
    assert_eq!(report["passed"], false);
    assert_eq!(
        report["accounts"][1]["lines"][0]["differences"],
        json!(["amount"])
    );
    for bad in [
        sample.replacen('{', r#"{"version":"corpospec.reconcile/v1","#, 1),
        sample.replacen("1202", "1202.0", 1),
        sample.replacen("portfolio/v1", "portfolio/v4", 1),
        sample.replacen(r#""account":"#, r#""account":"secret","account":"#, 1),
        sample.replace(
            r#"{"id": "sale-a", "period": 2, "amount": 3200}"#,
            r#"["sale-a",2,3200]"#,
        ),
    ] {
        reconcile()
            .arg("-")
            .write_stdin(bad)
            .assert()
            .failure()
            .stdout("")
            .stderr(predicate::str::contains("secret").not());
    }
}

#[test]
fn group_portfolio_accepts_piped_program() {
    let mut cli = Command::cargo_bin("corpospec").expect("CLI");
    let output = cli
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "group",
            "reconcile",
            "-",
            "examples/flows/portfolio-store.json",
            "--format",
            "yaml",
        ])
        .write_stdin(include_str!(
            "../../../examples/flows/group-distribution.json"
        ))
        .assert()
        .success();
    let report: Value = serde_yaml::from_slice(&output.get_output().stdout).expect("report");
    assert_eq!(report["passed"], true);
    assert_eq!(
        report["periods"][1]["recorded"],
        json!({"inflow":8,"outflow":6})
    );
}
