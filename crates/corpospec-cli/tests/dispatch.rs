#![cfg(unix)]
use assert_cmd::Command;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::{fs::PermissionsExt, net::UnixListener};
use std::thread;
use tempfile::TempDir;

#[test]
fn exposes_the_four_adapter_contracts() {
    let report = Command::cargo_bin("corpospec")
        .expect("cli")
        .args(["dispatch", "--schema"])
        .assert()
        .success();
    let parsed: Value = serde_json::from_slice(&report.get_output().stdout).expect("json");
    for kind in ["action", "grant", "request", "receipt"] {
        assert_eq!(parsed[kind]["additionalProperties"], false);
        let schema = if kind == "action" {
            &parsed[kind]
        } else {
            &parsed[kind]["$defs"]["Action"]
        };
        assert!(schema["properties"]["settlement"]["$ref"].is_string());
        assert!(
            !schema["required"]
                .as_array()
                .expect("required fields")
                .iter()
                .any(|name| name == "settlement")
        );
    }
}

fn fixture() -> TempDir {
    let dir = tempfile::tempdir().expect("private control directory");
    let base = dir.path();
    for path in ["", "grants", "grants/pick-42", "journal", "adapters"] {
        let p = base.join(path);
        fs::create_dir_all(&p).expect("mkdir");
        fs::set_permissions(&p, fs::Permissions::from_mode(0o700)).expect("chmod");
    }
    let grant = base.join("grants/pick-42");
    fs::write(
        grant.join("map.yaml"),
        include_bytes!("../../../examples/flows/parallel-release.yaml"),
    )
    .expect("map");
    fs::write(
        grant.join("history.json"),
        include_bytes!("../../../examples/flows/parallel-release.json"),
    )
    .expect("history");
    fs::write(
        grant.join("group.json"),
        include_bytes!("../../../examples/flows/group-distribution.json"),
    )
    .expect("group");
    fs::write(
        grant.join("ledger.json"),
        include_bytes!("../../../examples/flows/group-store-ledger.json"),
    )
    .expect("ledger");
    let action = include_str!("../../../examples/flows/pick-ticket.json");
    fs::write(base.join("request.json"), action).expect("action");
    let approval = json!({"action":serde_json::from_str::<Value>(action).expect("json"),"approved_by":"people/team/operator","valid_from":1,"expires_at":4102444800u64});
    fs::write(grant.join("grant.json"), approval.to_string()).expect("grant");
    dir
}

fn cli(dir: &TempDir) -> Command {
    let mut c = Command::cargo_bin("corpospec").expect("cli");
    c.arg("dispatch")
        .arg(dir.path().join("request.json"))
        .arg("--control")
        .arg(dir.path())
        .args(["--format", "json"]);
    c
}

#[test]
fn mismatched_payment_and_wrong_settlement_line_block_dispatch() {
    let dir = fixture();
    let grant = dir.path().join("grants/pick-42");
    let ledger = grant.join("ledger.json");
    let original = fs::read(&ledger).expect("ledger");
    let mut records: Value = serde_json::from_slice(&original).expect("json");
    // Two changes leave the same net movement.
    records["recorded"][1]["amount"] = json!(9);
    records["recorded"][2]["amount"] = json!(-7);
    fs::write(&ledger, records.to_string()).expect("tamper");
    cli(&dir).assert().failure().stdout("");
    fs::write(&ledger, original).expect("restore");
    let p = grant.join("grant.json");
    let mut g: Value = serde_json::from_slice(&fs::read(&p).expect("grant")).expect("json");
    g["action"]["settlement"]["line"] = json!("sales-3");
    fs::write(&p, g.to_string()).expect("alter");
    fs::write(dir.path().join("request.json"), g["action"].to_string()).expect("action");
    cli(&dir).assert().failure().stdout("");
}

#[test]
fn preview_has_no_effect_and_rejects_mismatches_before_journaling() {
    let dir = fixture();
    cli(&dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("verified"));
    let p = dir.path().join("grants/pick-42/grant.json");
    let original: Value = serde_json::from_slice(&fs::read(&p).expect("read")).expect("grant");
    for (field, v) in [
        ("/action/quantity", json!(2)),
        ("/approved_by", json!("people/roles/operator")),
        ("/expires_at", json!(2)),
        ("/valid_from", json!(4102444700u64)),
        ("/action/adapter", json!("../other")),
        ("/action/entity", json!("entity/other")),
    ] {
        let mut grant = original.clone();
        *grant.pointer_mut(field).expect("field") = v;
        fs::write(&p, grant.to_string()).expect("write");
        cli(&dir).arg("--execute").assert().failure().stdout("");
    }
    fs::write(&p, original.to_string()).expect("restore");
    let hist = dir.path().join("grants/pick-42/history.json");
    let mut history: Value =
        serde_json::from_slice(&fs::read(&hist).expect("read")).expect("history");
    history["events"][4]["evidence"] = json!("knowledge/artefacts/wrong");
    fs::write(&hist, history.to_string()).expect("write");
    cli(&dir).arg("--execute").assert().failure().stdout("");
    history["events"].as_array_mut().expect("events").pop();
    fs::write(hist, history.to_string()).expect("write");
    cli(&dir).arg("--execute").assert().failure().stdout("");
    assert_eq!(
        fs::read_dir(dir.path().join("journal"))
            .expect("journal")
            .count(),
        0
    );
}

#[test]
fn lost_ack_can_only_be_looked_up_and_never_resent() {
    let dir = fixture();
    let socket = UnixListener::bind(dir.path().join("adapters/warehouse.sock")).expect("socket");
    let receiver = thread::spawn(move || {
        for method in ["apply", "lookup"] {
            let (mut stream, _) = socket.accept().expect("accept");
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).expect("request");
            let request: Value = serde_json::from_slice(&buf).expect("json");
            assert_eq!(request["method"], method);
            let mut action = request["grant"]["action"].clone();
            if method == "apply" {
                action["quantity"] = json!(9);
            }
            let reply = json!({"action":action,"reference":"ticket-42","status":"applied"});
            stream
                .write_all(reply.to_string().as_bytes())
                .expect("reply");
        }
    });
    cli(&dir).arg("--recover").assert().failure().stdout("");
    cli(&dir).arg("--execute").assert().failure().stdout("");
    cli(&dir).arg("--execute").assert().failure().stdout("");
    // The operator may renew the grant to inspect an expired attempt.
    let path = dir.path().join("grants/pick-42/grant.json");
    let mut grant: Value = serde_json::from_slice(&fs::read(&path).expect("grant")).expect("json");
    grant["valid_from"] = json!(2);
    fs::write(&path, grant.to_string()).expect("renewal");
    cli(&dir).arg("--execute").assert().failure().stdout("");
    cli(&dir)
        .arg("--recover")
        .assert()
        .success()
        .stdout(predicates::str::contains("ticket-42"));
    receiver.join().expect("receiver");
    cli(&dir)
        .arg("--execute")
        .assert()
        .success()
        .stdout(predicates::str::contains("ticket-42"));
    assert_eq!(
        fs::read_dir(dir.path().join("journal"))
            .expect("journal")
            .count(),
        2
    );
}

#[test]
fn rejects_symlinks_changed_grants_and_permissive_controls() {
    let dir = fixture();
    let journal = dir.path().join("journal");
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o777)).expect("chmod");
    cli(&dir).arg("--execute").assert().failure();
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o700)).expect("chmod");
    let path = dir.path().join("grants/pick-42/grant.json");
    let saved = dir.path().join("other.json");
    fs::rename(&path, &saved).expect("move");
    std::os::unix::fs::symlink(&saved, &path).expect("symlink");
    cli(&dir).arg("--execute").assert().failure();
    assert_eq!(fs::read_dir(journal).expect("journal").count(), 0);
}

#[test]
fn release_after_rework_depends_on_every_native_posting() {
    let dir = fixture();
    let grant = dir.path().join("grants/pick-42");
    let file = grant.join("grant.json");
    let mut approval: Value =
        serde_json::from_slice(&fs::read(&file).expect("grant")).expect("json");
    approval["action"]["process"] = json!("operations/processes/rework-release");
    approval["action"]["evidence"] = json!("knowledge/artefacts/review-42-final");
    fs::write(&file, approval.to_string()).expect("approval");
    fs::write(
        dir.path().join("request.json"),
        approval["action"].to_string(),
    )
    .expect("action");
    fs::write(
        grant.join("map.yaml"),
        include_bytes!("../../../examples/flows/rework-release.yaml"),
    )
    .expect("map");
    fs::write(
        grant.join("history.json"),
        include_bytes!("../../../examples/flows/rework-release.json"),
    )
    .expect("events");
    let path = grant.join("ledger.json");
    let sample = include_str!("../../../examples/flows/portfolio-store.json");
    fs::write(&path, sample).expect("ledger");
    cli(&dir).assert().success();
    let mut portfolio: Value = serde_json::from_str(sample).expect("portfolio");
    // A one-cent discrepancy in a different account rounds away in the base unit.
    portfolio["accounts"][1]["recorded"][1]["amount"] = json!(-479);
    fs::write(&path, portfolio.to_string()).expect("ledger");
    cli(&dir).assert().failure().stdout("");
    fs::write(&path, sample).expect("restore");
    approval["action"]["settlement"]["unit"] = json!("EUR-cent");
    fs::write(&file, approval.to_string()).expect("grant");
    fs::write(
        dir.path().join("request.json"),
        approval["action"].to_string(),
    )
    .expect("action");
    cli(&dir).assert().failure().stdout("");
}

#[test]
fn provider_schema_excludes_local_authority_and_evidence() {
    let output = Command::cargo_bin("corpospec")
        .expect("cli")
        .args(["dispatch", "--provider-schema"])
        .assert()
        .success();
    let schema: Value = serde_json::from_slice(&output.get_output().stdout).expect("schema");
    let work = &schema["work"];
    assert_eq!(work["properties"].as_object().expect("fields").len(), 5);
    assert_eq!(work["additionalProperties"], false);
    assert_eq!(schema["confirmation"]["additionalProperties"], false);
    for field in ["approved_by", "entity", "settlement", "evidence", "control"] {
        assert!(work["properties"].get(field).is_none());
    }
}
