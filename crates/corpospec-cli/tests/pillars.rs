use assert_cmd::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

fn fixtures() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
}
fn duplicate(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let entry = e.unwrap();
        let dst = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            duplicate(&entry.path(), &dst);
        } else {
            fs::copy(entry.path(), dst).unwrap();
        }
    }
}
fn sample() -> TempDir {
    let tmp = tempdir().unwrap();
    duplicate(&fixtures().join("forge"), &tmp.path().join(".corpospec"));
    tmp
}
fn change(dir: &TempDir, file: &str, from: &str, to: &str) {
    let path = dir.path().join(".corpospec").join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{file} missing {from}");
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}
fn cli(dir: &TempDir) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "pillars"])
        .arg(dir.path())
        .args(["--format", "json"]);
    cmd
}
fn check(dir: &TempDir, pass: bool) -> Value {
    let response = cli(dir)
        .arg("--check")
        .assert()
        .code(if pass { 0 } else { 1 });
    let output = response.get_output();
    for bytes in [&output.stdout, &output.stderr] {
        let s = String::from_utf8_lossy(bytes);
        assert!(
            !s.contains("PRIVATE_VALUE")
                && !s.contains("Fallow Forge")
                && !s.contains("general-manager")
        );
    }
    serde_json::from_slice(&output.stdout).unwrap()
}
const MODEL: &str = "governance/model.yaml";

#[test]
fn checks_local_scope_and_writes_a_value_free_review_once() {
    let d = sample();
    let html = d.path().join("review.html");
    change(
        &d,
        MODEL,
        "Identify the contracting company",
        "PRIVATE_VALUE",
    );
    let ok = check(&d, true);
    assert_eq!(ok["requirements_met"], true);
    assert_eq!(ok["pillars"].as_object().unwrap().len(), 15);
    assert_eq!(ok["pillars"]["creator"]["mode"], "not_applicable");
    assert_eq!(ok["pillars"]["privacy"]["gaps"], json!(["planned"]));
    assert_eq!(ok["pillars"]["governance"]["records"], 4);
    cli(&d).arg("--html").arg(&html).assert().success();
    let body = fs::read_to_string(&html).unwrap();
    assert!(body.contains("19 of 19") && body.contains("lines.quantity.unit"));
    assert!(!body.contains("PRIVATE_VALUE") && !body.contains("general-manager"));
    cli(&d).arg("--html").arg(&html).assert().failure();
    assert_eq!(body, fs::read_to_string(html).unwrap());
    fs::remove_file(d.path().join(".corpospec").join(MODEL)).unwrap();
    assert_eq!(check(&d, false)["requirements_met"], Value::Null);
    cli(&d).assert().success();
}

#[test]
fn individually_valid_records_do_not_imply_complete_scope() {
    let d = sample();
    change(
        &d,
        MODEL,
        "minimum: 4, fields: [title, responsibilities]",
        "minimum: 1, fields: [abbreviation, reports_to]",
    );
    change(
        &d,
        "people/roles/general-manager.yaml",
        "unit: management",
        "abbreviation: GM\nunit: management",
    );
    let hold = check(&d, false);
    assert_eq!(hold["validation_errors"], 0);
    assert_eq!(hold["pillars"]["people"]["checks"][0]["qualifying"], 0);
    change(&d, MODEL, "[abbreviation, reports_to]", "[headcount]");
    change(
        &d,
        MODEL,
        "minimum: 1, fields: [headcount]",
        "minimum: 4, fields: [headcount]",
    );
    change(
        &d,
        "people/roles/general-manager.yaml",
        "headcount: 1",
        "headcount: 0",
    );
    assert_eq!(
        check(&d, true)["pillars"]["people"]["checks"][0]["qualifying"],
        4
    );
    change(
        &d,
        MODEL,
        "objectives.title",
        "objectives.key_results.confidence",
    );
    change(
        &d,
        "governance/strategy/okrs/2026-q2.yaml",
        "        confidence: 0.65",
        "",
    );
    let held = check(&d, false);
    assert_eq!(held["validation_errors"], 0);
    assert_eq!(held["pillars"]["governance"]["checks"][0]["qualifying"], 0);
}

#[test]
fn reject_unverifiable_scope_and_never_echo_unregistered_vocabulary() {
    let d = sample();
    let path = d.path().join(".corpospec").join(MODEL);
    let original = fs::read_to_string(&path).unwrap();
    for (from, to) in [
        ("2026-06-01", "2026-02-30"),
        ("2026-06-01", "1900-01-01"),
        ("pillar: entity", "pillar: governance"),
        ("schema: entity", "schema: role"),
        ("schema: entity", "schema: PRIVATE_VALUE"),
        ("legal_name", "PRIVATE_VALUE"),
        ("schema: okr", "schema: company-model"),
        ("legal_name", "custom"),
        (
            "owner: people/roles/general-manager",
            "owner: external:people/roles/general-manager",
        ),
        (
            "owner: people/roles/general-manager",
            "owner: people/team/missing",
        ),
        (
            "owner: people/roles/general-manager",
            "owner: vendors/sable-billet",
        ),
        ("mode: maintained", "mode: outsourced"),
        ("minimum: 1", "minimum: 1.0"),
    ] {
        fs::write(&path, &original).unwrap();
        change(&d, MODEL, from, to);
        assert_ne!(check(&d, false)["requirements_met"], true, "{to}");
    }
    fs::write(&path,"id: governance/model\nas_of: '2026-06-01'\npillars:\n  - { pillar: brand, mode: planned, rationale: Later }\n").unwrap();
    assert_eq!(check(&d, false)["requirements_met"], false);
}

#[test]
fn local_extensions_cannot_stand_in_for_people_or_providers() {
    let d = sample();
    let local = d.path().join(".corpospec/local");
    fs::create_dir(&local).unwrap();
    fs::write(local.join("role.yaml"), "id: local/role\n").unwrap();
    change(
        &d,
        MODEL,
        "mode: maintained",
        "mode: outsourced\n    provider: vendors/sable-billet",
    );
    assert_eq!(check(&d, true)["local_records"], 1);
    change(
        &d,
        MODEL,
        "provider: vendors/sable-billet",
        "provider: local/role",
    );
    assert_eq!(check(&d, false)["validation_errors"], 1);
    change(
        &d,
        MODEL,
        "provider: local/role",
        "provider: vendors/sable-billet",
    );
    change(
        &d,
        MODEL,
        "owner: people/roles/general-manager",
        "owner: local/role",
    );
    assert_eq!(check(&d, false)["validation_errors"], 1);
}

#[test]
fn group_evidence_is_not_interchangeable_between_entities() {
    let d = tempdir().unwrap();
    duplicate(&fixtures().join("acme"), &d.path().join(".corpospec"));
    assert_eq!(check(&d, true)["requirements_met"], true);
    change(
        &d,
        MODEL,
        "schema: ownership-link, entity: entity/acme-eu-gmbh",
        "schema: ownership-link, entity: entity/acme-corp",
    );
    let held = check(&d, false);
    assert_eq!(held["validation_errors"], 0);
    let rule = held["pillars"]["entity"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["schema"] == "ownership-link")
        .unwrap();
    assert_eq!(rule["qualifying"], 0);
    assert_eq!(rule["entity_scoped"], true);
    assert!(!held.to_string().contains("acme-corp"));
}
