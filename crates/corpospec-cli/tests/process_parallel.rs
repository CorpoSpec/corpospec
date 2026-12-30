use std::fs;

use assert_cmd::Command;
use serde_json::{Value, json};

const MAP: &str = include_str!("../../../examples/flows/parallel-release.yaml");
const LOG: &str = include_str!("../../../examples/flows/parallel-release.json");

fn history(order: &[usize]) -> Value {
    let mut log: Value = serde_json::from_str(LOG).expect("sample history");
    log["events"] = Value::Array(order.iter().map(|&i| log["events"][i].clone()).collect());
    log
}

fn run(map: &str, log: &Value, options: &[&str]) -> assert_cmd::assert::Assert {
    let dir = tempfile::tempdir().expect("local fixture");
    let source = dir.path().join("map.yaml");
    let events = dir.path().join("events.json");
    fs::write(&source, map).expect("map");
    fs::write(&events, log.to_string()).expect("log");
    Command::cargo_bin("corpospec")
        .expect("CLI")
        .arg("process")
        .arg(source)
        .arg(events)
        .args(["--format", "json"])
        .args(options)
        .assert()
}

fn parse(output: assert_cmd::assert::Assert) -> Value {
    serde_json::from_slice(&output.get_output().stdout).expect("replay report")
}

#[test]
fn independent_steps_can_interleave_and_join_only_when_all_siblings_arrive() {
    for order in [[0, 1, 2, 3, 4], [2, 0, 3, 1, 4], [1, 0, 2, 3, 4]] {
        let log = history(&order);
        let result = parse(run(MAP, &log, &["--require-end", "released"]).success());
        assert_eq!(result["version"], 2);
        assert_eq!(result["end"], "released");
        assert_eq!(result["next"], json!([]));
        assert_eq!(result["trace"][0]["node"], log["events"][0]["node"]);
        assert_eq!(result["trace"][4]["flow"], "dispatch");
    }
    let mut held = history(&[0, 1, 2, 3, 4]);
    held["events"][4]["flow"] = json!("rework");
    let result = parse(run(MAP, &held, &["--require-end", "released"]).failure());
    assert_eq!(result["end"], "held");
}

#[test]
fn pending_prefix_reports_exactly_the_enabled_nodes_in_id_order() {
    for (order, expected) in [
        (vec![], vec!["papers", "seal", "weigh"]),
        (vec![0, 1], vec!["seal"]),
        (vec![0, 2], vec!["papers", "record"]),
        (vec![2, 0, 3], vec!["papers"]),
        (vec![1, 0, 2, 3], vec!["route"]),
    ] {
        let report = parse(run(MAP, &history(&order), &["--require-complete"]).failure());
        assert_eq!(report["status"], "pending");
        let next = report["next"].as_array().expect("enabled nodes");
        let nodes: Vec<_> = next
            .iter()
            .map(|task| task["node"].as_str().expect("node"))
            .collect();
        assert_eq!(nodes, expected);
        if expected == ["route"] {
            assert_eq!(next[0]["flows"], json!(["dispatch", "rework"]));
            assert_eq!(next[0]["role"], "people/roles/dispatcher");
        }
    }
}

#[test]
fn invalid_topology_fails_before_accepting_any_history() {
    for malformed in [
        MAP.replace("entity/store", "entity/.."),
        MAP.replace("from: weigh, to: checked", "from: weigh, to: prepared")
            .replace("from: papers, to: prepared", "from: papers, to: checked"),
        MAP.replace("from: seal, to: checked", "from: seal, to: held"),
        MAP.replace("from: papers, to: prepared", "from: papers, to: record"),
        MAP.replace("from: prepare, to: papers", "from: prepare, to: prepared"),
        MAP.replace("from: inspect, to: weigh", "from: inspect, to: seal"),
        MAP.replace(
            "from: inspect, to: seal",
            "from: inspect, to: seal, condition: skip",
        ),
        MAP.replace("from: checked, to: record", "from: checked, to: inspect"),
    ] {
        run(&malformed, &history(&[]), &[]).failure().stdout("");
    }
}

#[test]
fn recorded_events_cannot_skip_a_join_or_claim_another_lane() {
    for order in [
        vec![0, 3],
        vec![0, 2, 3, 4],
        vec![0, 0],
        vec![0, 1, 2, 3, 4, 0],
    ] {
        run(MAP, &history(&order), &[]).failure().stdout("");
    }
    for (key, bad) in [
        ("role", "people/roles/inspector"),
        ("evidence", "../not-local"),
        ("node", "inspect"),
        ("flow", "measured"),
    ] {
        let mut log = history(&[0]);
        log["events"][0][key] = json!(bad);
        run(MAP, &log, &[]).failure().stdout("");
    }
    for version in [1, 3] {
        let mut log = history(&[]);
        log["version"] = json!(version);
        run(MAP, &log, &[]).failure().stdout("");
    }
}

#[test]
fn exclusive_detour_inside_a_branch_cannot_bypass_the_enclosing_join() {
    // Turn the seal check into an explicit choice with an optional second
    // inspection. Both alternatives rejoin at the original seal task.
    let mut map: Value = serde_yaml::from_str(MAP).expect("sample map");
    map["nodes"].as_array_mut().expect("nodes").extend([
        json!({"id":"choose", "label":"Seal condition", "kind":"exclusive_gateway", "lane":"quality"}),
        json!({"id":"recheck", "label":"Second inspection", "kind":"user_task", "lane":"quality"}),
    ]);
    let edges = map["flows"].as_array_mut().expect("flows");
    edges
        .iter_mut()
        .find(|f| f["id"] == "visual")
        .expect("seal input")["to"] = json!("choose");
    edges.extend([
        json!({"id":"clear","from":"choose","to":"seal","is_message_flow":false}),
        json!({"id":"repeat","from":"choose","to":"recheck","is_message_flow":false}),
        json!({"id":"checked-again","from":"recheck","to":"seal","is_message_flow":false}),
    ]);
    let mut log = history(&[0, 1, 2, 3, 4]);
    log["events"].as_array_mut().expect("history").insert(1, json!({
        "node":"choose","flow":"clear","role":"people/roles/inspector","evidence":"knowledge/artefacts/seal-check"
    }));
    run(&map.to_string(), &log, &["--require-end", "released"]).success();
    // An unselected route that terminates one sibling early invalidates the map.
    let mut escaped = map.clone();
    escaped["flows"]
        .as_array_mut()
        .expect("flows")
        .last_mut()
        .expect("last flow")["to"] = json!("held");
    run(&escaped.to_string(), &log, &[]).failure().stdout("");
    log["events"][1]["flow"] = json!("repeat");
    run(&map.to_string(), &log, &[]).failure().stdout("");
    log["events"].as_array_mut().expect("history").insert(3,json!({
        "node":"recheck","role":"people/roles/inspector","evidence":"knowledge/artefacts/second-inspection"
    }));
    run(&map.to_string(), &log, &["--require-end", "released"]).success();
}

#[test]
fn bounded_lane_roles_prevent_large_expansions_in_pending_reports() {
    // A single lane can own many enabled tasks, each repeating its role.
    let prefix = "people/roles/";
    let role = format!("{prefix}{}", "a".repeat(256 - prefix.len()));
    let map = MAP.replace("people/roles/inspector", &role);
    run(&map, &history(&[]), &[]).success();
    let oversized = map.replace(&role, &format!("{role}b"));
    run(&oversized, &history(&[]), &[]).failure().stdout("");
}
