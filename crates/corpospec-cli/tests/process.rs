use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};

const GUIDE: &str = include_str!("../../corpospec-bridge/PROCESS.md");

fn example(marker: &str) -> &'static str {
    let (_, block) = GUIDE.split_once(marker).expect("documented example");
    block.split_once("```").expect("end of example").0.trim()
}

fn map() -> &'static str {
    example("```yaml")
}

fn history() -> Value {
    serde_json::from_str(example("```json")).expect("documented history")
}

fn invoke(map: &str, events: &str, options: &[&str]) -> assert_cmd::assert::Assert {
    let dir = tempfile::tempdir().expect("fixture directory");
    let source = dir.path().join("map.yaml");
    let log = dir.path().join("events.json");
    fs::write(&source, map).expect("fixture map");
    fs::write(&log, events).expect("fixture history");
    let result = Command::cargo_bin("corpospec")
        .expect("CorpoSpec command")
        .arg("process")
        .arg(source)
        .arg(log)
        .args(options)
        .assert();
    assert_eq!(fs::read_dir(dir.path()).expect("read fixtures").count(), 2);
    result
}

#[test]
fn branches_replay_to_different_terminal_nodes() {
    let mut log = history();
    for (flow, end) in [("pass", "release"), ("fail", "hold")] {
        log["events"][1]["flow"] = json!(flow);
        let output = invoke(
            map(),
            &log.to_string(),
            &["--format", "json", "--require-complete"],
        )
        .success();
        let data: Value = serde_json::from_slice(&output.get_output().stdout).expect("JSON replay");
        assert_eq!(data["status"], "complete");
        assert_eq!(data["end"], end);
        assert!(data["next"].is_null());
        assert_eq!(data["trace"][0]["flow"], "submit");
        assert_eq!(data["trace"][1]["flow"], flow);
        assert_eq!(data["trace"][1]["evidence"], "knowledge/artefacts/review-1");
        let yaml = invoke(map(), &log.to_string(), &["--format", "yaml"]).success();
        assert_eq!(
            serde_yaml::from_slice::<Value>(&yaml.get_output().stdout).expect("YAML replay"),
            data
        );
    }
}

#[test]
fn valid_prefix_exposes_next_owner_and_can_fail_a_check() {
    let mut log = history();
    log["events"] = json!([]);
    invoke(map(), &log.to_string(), &[])
        .success()
        .stdout(predicate::str::contains("pending"))
        .stdout(predicate::str::contains("people/roles/operator"));
    log["events"] = json!([history()["events"][0]]);
    let output = invoke(
        map(),
        &log.to_string(),
        &["--format", "json", "--require-complete"],
    )
    .failure();
    let data: Value = serde_json::from_slice(&output.get_output().stdout).expect("pending replay");
    assert_eq!(data["status"], "pending");
    assert_eq!(data["next"]["node"], "route");
    assert_eq!(data["next"]["role"], "people/roles/inspector");
    assert_eq!(data["next"]["flows"], json!(["fail", "pass"]));
    assert!(data["end"].is_null());
}

#[test]
fn rejects_malformed_records_before_output() {
    let valid = history().to_string();
    let mut missing = history();
    missing["events"][1]
        .as_object_mut()
        .expect("decision")
        .remove("evidence");
    let mut positional = history();
    positional["events"][1] = json!([
        "route",
        "people/roles/inspector",
        "knowledge/artefacts/review-1",
        "pass"
    ]);
    for invalid in [
        missing.to_string(),
        positional.to_string(),
        valid.replace("\"version\":1", "\"version\":4"),
        valid.replace("\"version\":1", "\"version\":2,\"version\":1"),
        valid.replace("\"version\":1", "\"version\":1,\"extra\":true"),
        valid.replace("\"flow\":\"pass\"", "\"flow\":\"pass\",\"approved\":true"),
        valid.replace("\"flow\":\"pass\"", "\"flow\":null"),
    ] {
        invoke(map(), &invalid, &["--format", "json"])
            .failure()
            .stdout("");
    }
    for invalid in [
        map().replace("status: approved", "status: draft\nstatus: approved"),
        map().replace("status: approved", "status: approved\nextra: true"),
        map().replace("kind: manual_task", "kind: manual_task, guards: [secret]"),
        map().replace("1.0.0", "latest"),
    ] {
        invoke(&invalid, &valid, &["--format", "json"])
            .failure()
            .stdout("");
    }
}

#[test]
fn rejects_missing_and_foreign_choices_and_invalid_unseen_branches() {
    let source = history().to_string();
    let mut missing = history();
    missing["events"][1]
        .as_object_mut()
        .expect("decision")
        .remove("flow");
    for invalid in [
        missing.to_string(),
        source.replace("\"flow\":\"pass\"", "\"flow\":\"submit\""),
        source.replace("\"flow\":\"pass\"", "\"flow\":\"private-value\""),
        source.replace(
            "\"role\":\"people/roles/operator\"",
            "\"role\":\"people/roles/operator\",\"flow\":null",
        ),
    ] {
        invoke(map(), &invalid, &[])
            .failure()
            .stdout("")
            .stderr(predicate::str::contains("private-value").not());
    }
    for bad in [
        map().replace("to: hold", "to: inspect"),
        map().replace("to: hold", "to: release"),
        map().replace("id: fail", "id: pass"),
        map().replace(
            "id: hold, label: Rework, kind: end_event",
            "id: hold, label: Rework, kind: script_task",
        ),
        map().replace("from: inspect", "condition: blocked, from: inspect"),
        map().replace("from: route, to: hold", "from: inspect, to: hold"),
    ] {
        invoke(&bad, &source, &[]).failure().stdout("");
    }
}

#[test]
fn requiring_a_particular_outcome_distinguishes_release_from_rework() {
    let mut log = history();
    let options = ["--require-end", "release", "--format", "json"];
    invoke(map(), &log.to_string(), &options).success();
    log["events"][1]["flow"] = json!("fail");
    let held = invoke(map(), &log.to_string(), &options).failure().code(1);
    let result: Value = serde_json::from_slice(&held.get_output().stdout).expect("held result");
    assert_eq!(result["end"], "hold");
    log["events"] = json!([]);
    invoke(map(), &log.to_string(), &options).failure().code(1);
}
