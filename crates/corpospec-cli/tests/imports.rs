//! Public example only. The command should never echo the expected rows.
use assert_cmd::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
fn manifest() -> Value {
    serde_json::from_slice(&fs::read(examples().join("flows/imports/creator-acme.json")).unwrap())
        .unwrap()
}
fn cli() -> Command {
    let source = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(examples, PathBuf::from);
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "imports", ".", "--corpospec-dir"])
        .arg(source.join("creator-acme"))
        .args(["--format", "json"]);
    cmd
}
fn evaluate(input: &Value, check: bool, pass: bool) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("input.json");
    fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
    let mut cmd = cli();
    cmd.arg("--manifest").arg(path);
    if check {
        cmd.arg("--check");
    }
    let output = cmd.assert().code(if pass { 0 } else { 1 });
    for bytes in [&output.get_output().stdout, &output.get_output().stderr] {
        let s = String::from_utf8_lossy(bytes);
        for private in [
            "PRIVATE_MARKER",
            "UCcreatorAcme",
            "integrations/",
            "creator-acme",
            "sha256:",
            "metrics/observations/",
        ] {
            assert!(!s.contains(private));
        }
    }
    let bytes = &output.get_output().stdout;
    if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(bytes).unwrap()
    }
}

#[test]
fn the_schema_needs_no_company_and_the_report_does_not_repeat_source_keys() {
    let out = cli().arg("--schema").assert().success();
    let schema: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["expected"]["maxItems"], 10000);
    let report = evaluate(&manifest(), true, true);
    assert_eq!(report["expected"], 1);
    assert_eq!(report["accepted"], 1);
    assert_eq!(report["issues"], json!([]));
}

#[test]
fn historical_window_must_account_for_every_expected_row_and_attempt() {
    let mut input = manifest();
    input["from"] = json!("2026-10-01");
    input["as_of"] = json!("2026-10-30");
    input["attempts"] = json!([]);
    let report = evaluate(&input, true, false);
    assert_eq!(report["missing"], 1);
    assert_eq!(report["attempts"], json!([]));
    assert_eq!(report, evaluate(&input, false, true));
    input["as_of"] = json!("2026-10-31");
    let missing = evaluate(&input, true, false);
    assert_eq!(missing["attempts"][0]["accepted"], 1);
    assert_eq!(missing["accepted"], 0);
    assert_eq!(missing["issues"][0]["attempt"], 1);
}

#[test]
fn bad_source_keys_versions_and_ambiguous_mappings_fail_before_export() {
    for (field, v) in [
        ("/version", json!(0)),
        ("/version", json!(2)),
        ("/expected", json!([])),
        ("/from", json!("2026-02-29")),
        ("/from", json!("0000-01-01")),
        ("/from", json!("2026-11-01")),
        ("/expected/0/key/0", json!(" PRIVATE_MARKER")),
        ("/expected/0/key/0", json!("PRIVATE\u{200b}_MARKER")),
        ("/expected/0/key", json!([])),
        ("/attempts/0/accepted", json!([["PRIVATE_MARKER"]])),
        ("/attempts/0/run_key", json!(" ")),
        ("/expected/0/content_hash", json!("PRIVATE_MARKER")),
        ("/binding_hash", json!("sha256:PRIVATE_MARKER")),
    ] {
        let mut input = manifest();
        *input.pointer_mut(field).unwrap() = v;
        assert!(evaluate(&input, true, false).is_null());
    }
    let mut input = manifest();
    input["expected"][0]["PRIVATE_MARKER"] = json!(true);
    assert!(evaluate(&input, true, false).is_null());
    let mut duplicate = manifest();
    duplicate["attempts"][0]["rejected"] = duplicate["attempts"][0]["accepted"].clone();
    assert!(evaluate(&duplicate, true, false).is_null());
    let mut repeated = manifest();
    let mut extra = repeated["expected"][0].clone();
    extra["key"] = json!(["PRIVATE_MARKER"]);
    repeated["expected"].as_array_mut().unwrap().push(extra);
    assert!(evaluate(&repeated, true, false).is_null());
}

#[test]
fn reject_duplicate_json_keys_and_preserve_existing_output() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("draft.json");
    let html = tmp.path().join("report.html");
    let original = manifest().to_string();
    fs::write(&path, original.replacen('{', r#"{"version":1,"#, 1)).unwrap();
    let run = || {
        cli()
            .arg("--manifest")
            .arg(&path)
            .arg("--html")
            .arg(&html)
            .assert()
            .failure();
    };
    run();
    assert!(!html.exists());
    fs::write(&path, original).unwrap();
    fs::write(&html, "keep").unwrap();
    run();
    assert_eq!(fs::read_to_string(html).unwrap(), "keep");
}
