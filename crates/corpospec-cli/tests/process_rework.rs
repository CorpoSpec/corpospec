use std::fs;

use assert_cmd::Command;
use serde_json::{Value, json};

const MAP: &str = include_str!("../../../examples/flows/rework-release.yaml");
const LOG: &str = include_str!("../../../examples/flows/rework-release.json");

fn history(length: usize) -> Value {
    let mut log: Value = serde_json::from_str(LOG).expect("sample");
    log["events"]
        .as_array_mut()
        .expect("events")
        .truncate(length);
    log
}

fn replay(map: &str, log: &Value, args: &[&str]) -> assert_cmd::assert::Assert {
    let dir = tempfile::tempdir().expect("fixture");
    let source = dir.path().join("map.yaml");
    let events = dir.path().join("events.json");
    fs::write(&source, map).expect("map");
    fs::write(&events, log.to_string()).expect("log");
    Command::cargo_bin("corpospec")
        .expect("CLI")
        .arg("process")
        .arg(source)
        .arg(events)
        .args(args)
        .assert()
}

fn run(length: usize) -> Value {
    let report = replay(MAP, &history(length), &["--format", "json"]).success();
    serde_json::from_slice(&report.get_output().stdout).expect("replay report")
}

#[test]
fn branch_retry_keeps_the_other_result_but_restart_needs_both_controls_again() {
    let completed = replay(
        MAP,
        &history(12),
        &["--require-end", "released", "--format", "yaml"],
    )
    .success();
    let data: Value = serde_yaml::from_slice(&completed.get_output().stdout).expect("terminal");
    assert_eq!(data, run(12));
    assert_eq!(data["end"], "released");
    assert_eq!(data["trace"].as_array().expect("trace").len(), 12);
    assert_eq!(
        data["rework"],
        json!([
            {"flow":"remeasure","limit":1,"used":1},
            {"flow":"repack","limit":2,"used":1}
        ])
    );
    for (length, expected) in [
        (4, vec!["weigh"]),
        (6, vec!["review"]),
        (7, vec!["pack"]),
        (8, vec!["papers", "weigh"]),
        (10, vec!["papers"]),
    ] {
        let pending = run(length);
        assert!(pending["end"].is_null());
        let next: Vec<_> = pending["next"]
            .as_array()
            .expect("next")
            .iter()
            .map(|n| n["node"].as_str().expect("node"))
            .collect();
        assert_eq!(next, expected);
    }
    assert_eq!(run(3)["next"][0]["flows"], json!(["remeasure", "verified"]));
    assert_eq!(run(5)["next"][0]["flows"], json!(["verified"]));
    assert_eq!(run(9)["next"][0]["flows"], json!(["verified"]));
}

#[test]
fn rejects_stale_evidence_skipped_work_and_excess_visits_without_partial_trace() {
    let mut reused = history(12);
    reused["events"][4]["evidence"] = reused["events"][2]["evidence"].clone();
    let mut changed_role = history(12);
    changed_role["events"][7]["role"] = json!("people/roles/inspector");
    let mut repeated = history(12);
    repeated["events"][9]["flow"] = json!("remeasure");
    let mut bypass = history(12);
    bypass["events"].as_array_mut().expect("events").remove(10);
    let mut old = history(12);
    old["version"] = json!(2);
    for invalid in [reused, changed_role, repeated, bypass, old] {
        replay(MAP, &invalid, &["--format", "json"])
            .failure()
            .stdout("");
    }
}

#[test]
fn rejects_unbounded_or_unsafe_maps_before_the_first_observation() {
    for invalid in [
        MAP.replace("people/team/supervisor", "people/team/.."),
        MAP.replace("people/team/supervisor", "people/roles/manager"),
        MAP.replace("corpospec.rework/v1:2", "try again"),
        MAP.replace("corpospec.rework/v1:2", "corpospec.rework/v1:0"),
        MAP.replace("corpospec.rework/v1:2", "corpospec.rework/v1:17"),
        MAP.replace("corpospec.rework/v1:2", "corpospec.rework/v1:02"),
        MAP.replace("corpospec.rework/v1:2", "corpospec.rework/v2:2"),
        MAP.replace("from: inspect, to: weigh", "from: inspect, to: pack"),
        MAP.replace("from: inspect, to: weigh", "from: inspect, to: papers"),
        MAP.replace("from: review, to: pack", "from: review, to: weigh"),
        MAP.replace("from: review, to: pack", "from: review, to: review"),
        MAP.replace("from: review, to: pack", "from: review, to: checks"),
        MAP.replace("from: review, to: pack", "from: review, to: released"),
        MAP.replace("from: review, to: pack", "from: papers, to: pack"),
        MAP.replace(
            "from: inspect, to: checked",
            "from: inspect, to: checked, condition: \"corpospec.rework/v1:1\"",
        ),
        MAP.replace(
            "from: check",
            "condition: \"corpospec.rework/v1:1\", from: check",
        ),
    ] {
        replay(&invalid, &history(0), &[]).failure().stdout("");
    }
}

#[test]
fn an_optional_earlier_task_cannot_be_a_return_target() {
    let optional = MAP.replace("nodes:", "nodes:\n  - {id: first, label: Skip packing, kind: exclusive_gateway, lane: shipping}\n  - {id: ready-pack, label: Confirm, kind: user_task, lane: warehouse}")
        .replace("from: start, to: pack", "from: start, to: first")
        .replace("from: pack, to: checks", "from: ready-pack, to: checks")
        .replace("flows:", "flows:\n  - {id: new, from: first, to: pack, is_message_flow: false}\n  - {id: direct, from: first, to: ready-pack, is_message_flow: false}\n  - {id: confirm, from: pack, to: ready-pack, is_message_flow: false}");
    replay(&optional, &history(0), &[]).failure().stdout("");
    let mandatory = optional.replace("from: review, to: pack", "from: review, to: ready-pack");
    replay(&mandatory, &history(0), &[]).success();
}

#[test]
fn repeating_a_nested_fork_preserves_its_outer_sibling_only() {
    // Wrap the original process in an outer fork with one new independent task.
    let mut map: Value = serde_yaml::from_str(MAP).expect("sample map");
    map["nodes"].as_array_mut().expect("nodes").extend([
        json!({"id":"outer", "label":"Start", "kind":"parallel_gateway", "lane":"shipping"}),
        json!({"id":"audit", "label":"Audit", "kind":"user_task", "lane":"shipping"}),
        json!({"id":"outer-join", "label":"Finish", "kind":"parallel_gateway", "lane":"shipping"}),
    ]);
    let flows = map["flows"].as_array_mut().expect("flows");
    for edge in flows.iter_mut() {
        match edge["id"].as_str() {
            Some("begin") => edge["to"] = json!("outer"),
            Some("dispatch") => edge["to"] = json!("outer-join"),
            _ => {}
        }
    }
    flows.retain(|f| f["id"] != "escalate");
    map["nodes"]
        .as_array_mut()
        .expect("nodes")
        .retain(|n| n["id"] != "held");
    map["flows"].as_array_mut().expect("flows").extend([
        json!({"id":"one","from":"outer","to":"pack","is_message_flow":false}),
        json!({"id":"two","from":"outer","to":"audit","is_message_flow":false}),
        json!({"id":"done","from":"audit","to":"outer-join","is_message_flow":false}),
        json!({"id":"all","from":"outer-join","to":"released","is_message_flow":false}),
    ]);
    let mut log = history(12);
    let source = map.to_string();
    let pending = replay(&source, &log, &["--format", "json", "--require-complete"]).failure();
    let report: Value = serde_json::from_slice(&pending.get_output().stdout).expect("partial");
    assert_eq!(report["next"][0]["node"], "audit");
    let events = log["events"].as_array_mut().expect("events");
    events.insert(0,json!({"node":"audit","role":"people/roles/dispatcher","evidence":"knowledge/artefacts/audit"}));
    replay(&source, &log, &["--require-end", "released"]).success();
    log["events"].as_array_mut().expect("events").remove(11);
    replay(&source, &log, &[]).failure().stdout("");
}

#[test]
fn exact_retry_limit_still_allows_a_recorded_escalation() {
    let mut log = history(12);
    log["events"][11]["flow"] = json!("repack");
    let mut third = log["events"].as_array().expect("events")[7..].to_vec();
    for (i, event) in third.iter_mut().enumerate() {
        event["evidence"] = json!(format!("knowledge/artefacts/third-{i}"));
    }
    log["events"].as_array_mut().expect("events").extend(third);
    replay(MAP, &log, &[]).failure().stdout("");
    log["events"][16]["flow"] = json!("escalate");
    let output = replay(
        MAP,
        &log,
        &["--require-end", "released", "--format", "json"],
    )
    .failure();
    let data: Value = serde_json::from_slice(&output.get_output().stdout).expect("held report");
    assert_eq!(data["end"], "held");
    assert_eq!(data["rework"][1]["used"], 2);
}

#[cfg(unix)]
#[test]
fn dispatch_checks_the_last_decision_after_rework() {
    use std::os::unix::fs::PermissionsExt;
    let base = tempfile::tempdir().expect("private control");
    let dir = base.path();
    for name in ["", "adapters", "grants", "grants/pick-42", "journal"] {
        let path = dir.join(name);
        fs::create_dir_all(&path).expect("directory");
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("permissions");
    }
    let grant = dir.join("grants/pick-42");
    let files = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/flows");
    for (source, target) in [
        ("rework-release.yaml", "map.yaml"),
        ("rework-release.json", "history.json"),
        ("group-distribution.json", "group.json"),
        ("group-store-ledger.json", "ledger.json"),
    ] {
        fs::copy(files.join(source), grant.join(target)).expect("control snapshot");
    }
    let mut action: Value =
        serde_json::from_slice(&fs::read(files.join("pick-ticket.json")).expect("action"))
            .expect("JSON");
    action["process"] = json!("operations/processes/rework-release");
    for (evidence, ok) in [
        ("knowledge/artefacts/review-42-1", false),
        ("knowledge/artefacts/review-42-final", true),
    ] {
        action["evidence"] = json!(evidence);
        let authority = json!({"action":action,"valid_from":1,"expires_at":4102444800u64,"approved_by":"people/team/operator"});
        fs::write(grant.join("grant.json"), authority.to_string()).expect("authority");
        fs::write(dir.join("action.json"), action.to_string()).expect("request");
        let preview = Command::cargo_bin("corpospec")
            .expect("CLI")
            .arg("dispatch")
            .arg(dir.join("action.json"))
            .arg("--control")
            .arg(dir)
            .assert();
        if ok {
            preview.success();
        } else {
            preview.failure().stdout("");
        }
    }
    assert_eq!(
        fs::read_dir(dir.join("journal")).expect("journal").count(),
        0
    );
}
