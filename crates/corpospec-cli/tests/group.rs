use assert_cmd::Command;
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("../../../examples/flows/group-distribution.json");
fn group() -> Command {
    let mut cmd = Command::cargo_bin("corpospec").expect("CLI");
    cmd.arg("group");
    cmd
}
#[test]
fn schema_and_group_trace_are_machine_readable() {
    let schema = group().arg("schema").assert().success();
    let schema: Value = serde_json::from_slice(&schema.get_output().stdout).expect("schema");
    assert_eq!(schema["title"], "Group");
    let args = ["run", "-", "--format", "json"];
    let result = group().args(args).write_stdin(EXAMPLE).assert().success();
    let output = &result.get_output().stdout;
    let r: Value = serde_json::from_slice(output).expect("group trace");
    assert_eq!(
        r["runs"][0]["periods"][2]["consolidated"]["cash"]["USD"],
        29
    );
    assert_eq!(
        output,
        &group()
            .args(args)
            .write_stdin(EXAMPLE)
            .assert()
            .success()
            .get_output()
            .stdout
    );
    let mut v: Value = serde_json::from_str(EXAMPLE).expect("example");
    v["entities"][1]["scenarios"][0]["checks"][0]["min"] = json!(99);
    let failed = group()
        .args(args)
        .write_stdin(v.to_string())
        .assert()
        .failure();
    let report: Value =
        serde_json::from_slice(&failed.get_output().stdout).expect("failed checks produce report");
    assert_eq!(report["runs"][0]["checks"][0]["passed"], false);
}

#[test]
fn rejects_malformed_compositions_before_reporting() {
    for input in [
        EXAMPLE.replacen("\"limit\": 2", "\"limit\": 1, \"limit\": 2", 1),
        EXAMPLE.replace("corpospec.group/v1", "corpospec.group/v2"),
        EXAMPLE.replacen("\"USD\"", "\"EUR\"", 1),
        " ".repeat(1_048_577),
    ] {
        group()
            .args(["run", "-"])
            .write_stdin(input)
            .assert()
            .failure()
            .stdout("");
    }
}

#[test]
fn compiled_group_is_portable_to_the_single_flow_cli() {
    let output = group()
        .args(["compile", "-"])
        .write_stdin(EXAMPLE)
        .assert()
        .success();
    let replay = Command::cargo_bin("corpospec")
        .expect("CLI")
        .args(["flow", "compare", "-", "--format", "json"])
        .write_stdin(output.get_output().stdout.clone())
        .assert()
        .success();
    let report: Value = serde_json::from_slice(&replay.get_output().stdout).expect("flow report");
    assert_eq!(report["alternatives"][0]["delta"]["store--sold"], 1);
    assert_eq!(report["alternatives"][0]["delta"]["factory--cash"], 0);
    assert_eq!(report["alternatives"][0]["delta"]["store--cash"], 9);
}

#[test]
fn group_reconcile_binds_the_ledger_to_the_stock_owner() {
    let ledger = include_str!("../../../examples/flows/group-store-ledger.json");
    let run = |source: &str| {
        group()
            .current_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args([
                "reconcile",
                "examples/flows/group-distribution.json",
                "-",
                "--format",
                "json",
            ])
            .write_stdin(source.to_owned())
            .assert()
    };
    let report = run(ledger).success();
    let report: Value = serde_json::from_slice(&report.get_output().stdout).expect("owner");
    assert_eq!(report["passed"], true);
    assert_eq!(report["periods"][1]["projected"]["inflow"], 8);
    assert_eq!(report["periods"][1]["projected"]["outflow"], 6);
    run(&ledger.replace("entity/store", "entity/factory"))
        .failure()
        .stdout("");
    let mut v: Value = serde_json::from_str(ledger).expect("ledger");
    v["recorded"][0]["amount"] = json!(-2);
    let failed = run(&v.to_string()).failure();
    let report: Value = serde_json::from_slice(&failed.get_output().stdout).expect("mismatch");
    assert_eq!(report["passed"], false);
}
