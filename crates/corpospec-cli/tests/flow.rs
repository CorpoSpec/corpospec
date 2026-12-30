use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};
use std::path::Path;

fn flow() -> Command {
    let mut cli = Command::cargo_bin("corpospec").expect("built CLI");
    cli.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("flow");
    cli
}

#[test]
fn simulation_emits_reproducible_reports_and_distinguishes_unmet_targets_from_input_errors() {
    let program = include_str!("../../../examples/flows/factory.json");
    let run = |source: &str| {
        flow()
            .args(["run", "-", "--format", "json"])
            .write_stdin(source.to_owned())
            .assert()
    };
    let report = run(program).success();
    let raw = &report.get_output().stdout;
    assert_eq!(&run(program).success().get_output().stdout, raw);
    let parsed: Value = serde_json::from_slice(raw).expect("json report");
    assert_eq!(parsed["runs"][0]["periods"][3]["balances"]["shipped"], 6);
    assert_eq!(parsed["runs"][1]["periods"][3]["balances"]["shipped"], 9);
    assert_eq!(parsed["units"]["shipped"], "kits");
    let yaml = flow()
        .args(["run", "examples/flows/factory.json", "--format", "yaml"])
        .assert()
        .success();
    assert_eq!(
        serde_yaml::from_slice::<Value>(&yaml.get_output().stdout).expect("yaml report"),
        parsed
    );

    let mut v: Value = serde_json::from_str(program).expect("flow");
    v["scenarios"][0]["checks"][0]["min"] = json!(7);
    v["scenarios"][0]["checks"][0]["max"] = json!(7);
    let fail = run(&v.to_string())
        .failure()
        .stderr(predicate::str::contains("check"));
    let result: Value = serde_json::from_slice(&fail.get_output().stdout).expect("failed report");
    assert_eq!(result["runs"][0]["checks"][0]["passed"], false);
    run("{}").failure().stdout("");
    run(&" ".repeat(1_048_577))
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("1 MiB"));
}

#[test]
fn comparison_subtracts_the_first_scenario_in_each_stock_unit() {
    let out = flow()
        .args(["compare", "examples/flows/factory.json", "--format", "json"])
        .assert()
        .success();
    let comparison: Value = serde_json::from_slice(&out.get_output().stdout).expect("comparison");
    assert_eq!(comparison["baseline"], "regular");
    assert_eq!(comparison["alternatives"][0]["delta"]["shipped"], 3);
    assert_eq!(comparison["alternatives"][0]["delta"]["orders"], -3);
}

#[test]
fn bound_inputs_are_explicit_and_never_treated_as_zero() {
    let args = ["run", "examples/flows/sponsorship.json", "--format", "json"];
    flow().args(args).assert().failure().stdout("");
    let out = flow()
        .args(args)
        .args(["--corpospec-dir", "examples/creator-acme"])
        .assert()
        .success();
    let result: Value = serde_json::from_slice(&out.get_output().stdout).expect("report");
    assert_eq!(result["runs"][0]["periods"][2]["balances"]["cash"], 24000);
    assert_eq!(result["facts"][0]["value"], 24000);
}

#[test]
fn help_and_schema_expose_the_versioned_contract() {
    flow()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("compare"));
    let out = flow().arg("schema").assert().success();
    let schema: Value = serde_json::from_slice(&out.get_output().stdout).expect("schema");
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["title"], "Flow");
}

#[test]
fn rejects_positional_records_duplicate_keys_and_unlike_horizons() {
    let program = include_str!("../../../examples/flows/factory.json");
    let mut v: Value = serde_json::from_str(program).expect("flow");
    v["scenarios"][0]["periods"] = json!(5);
    flow()
        .args(["compare", "-"])
        .write_stdin(v.to_string())
        .assert()
        .failure()
        .stdout("");
    v["stocks"][0] = json!(["orders", "kits", 12, false]);
    for invalid in [
        v.to_string(),
        program.replacen("\"opening\": 12", "\"opening\": 12, \"opening\": 12", 1),
    ] {
        flow()
            .args(["run", "-"])
            .write_stdin(invalid)
            .assert()
            .failure()
            .stdout("");
    }
}
