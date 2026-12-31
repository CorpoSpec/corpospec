use assert_cmd::Command;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{TempDir, tempdir};

fn cli() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
}
fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
fn inspect(company: &str, plan: &str) -> Command {
    let mut cmd = cli();
    cmd.arg("lifecycle")
        .arg("--corpospec-dir")
        .arg(examples().join(company))
        .arg("--plan")
        .arg(examples().join(format!("flows/lifecycle/{plan}.json")))
        .args(["--format", "json"]);
    cmd
}
fn json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}
fn sample() -> TempDir {
    let dir = tempdir().unwrap();
    cli()
        .arg("init")
        .arg(dir.path())
        .args(["--company-id", "sample"])
        .assert()
        .success();
    dir
}

#[test]
fn discovery_indexes_every_schema_in_every_example_without_source_values() {
    for name in [
        "acme",
        "creator-acme",
        "fieldwork",
        "forge",
        "relay",
        "roastery",
        "studio",
        "swim",
    ] {
        let dir = examples().join(name);
        let snap = corpospec_report::inventory::Snapshot::load(&dir).unwrap();
        let data = snap.inventory();
        assert_eq!(data.invalid, 0, "{name}");
        assert_eq!(data.roots.len(), 196);
        assert_eq!(
            data.roots.values().map(|u| u.fields.len()).sum::<usize>(),
            4792
        );
        let report = corpospec_report::lifecycle::Assessment::explore(&snap);
        assert_eq!(report.stages.len(), 17);
        let html = snap.html(&report).unwrap();
        assert!(!html.contains("@relay.example"));
        assert!(!html.contains("payments.bank_transaction: financials"));
        assert!(!html.contains("REPORT_DATA"));
        assert!(html.contains("payments.bank_transaction"));
        let sources = corpospec_report::inventory::Snapshot::sources(&dir).unwrap();
        assert_eq!(sources.len(), data.records + data.unmapped);
        assert!(sources.iter().any(|s| s.schema == Some("bdr")));
        if name == "acme" {
            assert!(
                sources.iter().any(|s| s.schema == Some("metric-snapshot")
                    && s.file.starts_with("metrics/snapshots/"))
            );
        }
    }
}

#[test]
fn initialized_entity_is_validated_and_discoverable() {
    let root = sample();
    let tree = cli()
        .arg("tree")
        .arg(root.path())
        .args(["--format", "json"])
        .assert()
        .success();
    assert_eq!(json(&tree.get_output().stdout)["unknown_files"], json!([]));
    let report = cli()
        .args(["report", "fields"])
        .arg(root.path())
        .args(["--schema", "entity", "--format", "json"])
        .assert()
        .success();
    let usage = json(&report.get_output().stdout);
    assert_eq!(usage["fields"]["legal_name"], 1);
    assert_eq!(usage["fields"]["registration_number"], 0);
    let path = root.path().join(".corpospec/entity/company.yaml");
    fs::write(&path, "id: entity/company\n").unwrap();
    cli()
        .arg("validate")
        .arg(root.path())
        .args(["--layer", "2"])
        .assert()
        .failure();
    let report = cli()
        .args(["report", "fields"])
        .arg(root.path())
        .args(["--schema", "entity", "--format", "yaml"])
        .assert()
        .success();
    let bad: Value = serde_yaml::from_slice(&report.get_output().stdout).unwrap();
    assert_eq!(bad["records"], 0);
    assert_eq!(bad["invalid"], 1);
}

#[test]
fn init_rejects_bad_identifiers_before_writing() {
    for (id, country) in [
        ("../other", "US"),
        ("name with spaces", "US"),
        ("a--b", "CA"),
        ("team", "CA1"),
    ] {
        let dir = tempdir().unwrap();
        cli()
            .arg("init")
            .arg(dir.path())
            .args(["--company-id", id, "--jurisdiction", country])
            .assert()
            .failure();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn marketplace_freshness_changes_only_at_the_boundary_and_propagates() {
    let prior = examples().join("relay");
    for (day, ok) in [("2026-07-05", true), ("2026-07-06", false)] {
        let mut cmd = inspect("relay", "marketplace");
        let result = cmd
            .arg("--baseline")
            .arg(&prior)
            .args([
                "--baseline-as-of",
                "2026-06-05",
                "--as-of",
                day,
                "--deny-regression",
                "--require",
                "renew",
            ])
            .output()
            .unwrap();
        assert_eq!(result.status.success(), ok);
        let data = json(&result.stdout);
        let stages = data["stages"].as_array().unwrap();
        assert_eq!(stages[8]["status"], if ok { "missing" } else { "blocked" });
        assert_eq!(stages[9]["blocked_by"], json!(["retire"]));
        if !ok {
            assert_eq!(
                data["regressions"],
                json!(["operate", "settle", "recover", "renew"])
            );
            assert_eq!(stages[4]["checks"][1]["failed_fields"], json!(["as_of"]));
        }
    }
    for day in ["2026-06-04", "2026-02-29", "0000-01-01", "+10000-01-01"] {
        inspect("relay", "marketplace")
            .args(["--as-of", day, "--require", "operate"])
            .assert()
            .failure();
    }
    inspect("relay", "marketplace").assert().failure();
    inspect("relay", "marketplace")
        .args(["--as-of", "2026-06-05", "--baseline"])
        .arg(examples().join("acme"))
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn release_with_caveats_stops_expansion_and_creator_links_resolve() {
    let result = inspect("acme", "release")
        .args(["--require", "expand"])
        .assert()
        .failure();
    assert_eq!(
        json(&result.get_output().stdout)["stages"][3]["blocked_by"],
        json!(["accept"])
    );
    inspect("creator-acme", "creator")
        .args(["--require", "review"])
        .assert()
        .success();
    inspect("creator-acme", "creator")
        .args(["--require", "unknown"])
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn schema_catalog_and_coverage_work_programmatically() {
    let desc = cli()
        .args(["schema", "show", "entity", "--format", "json"])
        .assert()
        .success();
    assert_eq!(
        json(&desc.get_output().stdout)["x-corpospec-pillar"],
        "entity"
    );
    let result = cli()
        .args(["report", "coverage"])
        .arg(examples().parent().unwrap())
        .args(["--format", "json"])
        .assert()
        .success();
    let body = json(&result.get_output().stdout);
    assert_eq!(body["total"], 4792);
    assert_eq!(body["total"], body["covered"]);
    assert_eq!(body["passed"], true);
    let schema = cli().args(["lifecycle", "--schema"]).assert().success();
    assert_eq!(
        json(&schema.get_output().stdout)["additionalProperties"],
        false
    );
}

#[test]
fn offline_html_escapes_plan_text_and_never_replaces_files() {
    let dir = tempdir().unwrap();
    let target = dir.path().join("output.html");
    let plan = dir.path().join("plan.json");
    let mut input = json(&fs::read(examples().join("flows/lifecycle/creator.json")).unwrap());
    input["stages"][0]["title"] = json!("</script><script>unexpected()</script>");
    fs::write(&plan, input.to_string()).unwrap();
    let mut cmd = cli();
    cmd.arg("lifecycle")
        .arg("--corpospec-dir")
        .arg(examples().join("creator-acme"))
        .arg("--plan")
        .arg(plan)
        .arg("--html")
        .arg(&target);
    cmd.assert().success();
    let html = fs::read_to_string(&target).unwrap();
    assert!(!html.contains("<script>unexpected()"));
    assert!(!html.contains("creator-partnerships@"));
    assert!(html.contains("Content-Security-Policy"));
    cmd.assert().failure();
    assert_eq!(fs::read_to_string(target).unwrap(), html);
}

#[test]
fn malformed_plans_and_unknown_fields_never_emit_partial_results() {
    let source = fs::read(examples().join("flows/lifecycle/release.json")).unwrap();
    let mut plan = json(&source);
    let dir = tempdir().unwrap();
    let path = dir.path().join("case.json");
    let reject = |body: String| {
        fs::write(&path, body).unwrap();
        cli()
            .arg("lifecycle")
            .arg("--corpospec-dir")
            .arg(examples().join("relay"))
            .arg("--plan")
            .arg(&path)
            .args(["--format", "json"])
            .assert()
            .failure()
            .stdout("");
    };
    reject(plan.to_string().replacen(
        "\"version\":",
        "\"version\":\"corpospec.lifecycle/v1\",\"version\":",
        1,
    ));
    reject(json!(["corpospec.lifecycle/v1", plan["stages"]]).to_string());
    plan["stages"][0]["after"] = json!(["build"]);
    reject(plan.to_string());
    plan["stages"][0]["after"] = json!([]);
    plan["stages"][0]["checks"][0]["tests"][0]["field"] = json!("made_up");
    reject(plan.to_string());
}

#[test]
fn malformed_duplicate_and_unmapped_inputs_cannot_provide_evidence() {
    let root = sample();
    let data = root.path().join(".corpospec");
    let member = data.join("people/team/other.yaml");
    fs::write(&member, "id: entity/company\n").unwrap();
    let load = || corpospec_report::inventory::Snapshot::load(&data);
    assert!(load().is_err());
    fs::write(&member, "id: a\nid: b").unwrap();
    assert!(load().is_err());
    #[cfg(unix)]
    {
        fs::remove_file(member).unwrap();
        let bad = data.join(r"people\team\fake.yaml");
        fs::write(&bad, "status: active\n").unwrap();
        assert!(load().is_err());
        fs::remove_file(bad).unwrap();
        std::os::unix::fs::symlink(&data, data.join("cycle")).unwrap();
        assert!(load().is_err());
    }
}

#[test]
fn evidence_must_share_a_record_and_all_requires_nonempty_selection() {
    use corpospec_report::{
        inventory::Snapshot,
        lifecycle::{Plan, Status},
    };
    let checkout = Snapshot::load(&examples().join("relay")).unwrap();
    let mut plan = json!({"version":"corpospec.lifecycle/v1", "stages":[{
        "id":"owner","title":"Assign a settlement owner","checks":[{
            "schema":"person","scope":"any","tests":[
                {"test":"equals","field":"id","value":"people/team/teo-rill"},
                {"test":"equals","field":"role","value":"people/roles/trust"}
            ]
        }]
    }]});
    let evaluate = |p: &Value| {
        Plan::decode(&serde_json::to_vec(p).unwrap())
            .unwrap()
            .evaluate(&checkout, None)
            .unwrap()
            .stages
            .remove(0)
    };
    let get = |p: &mut Value, k: &str, v: Value| p["stages"][0]["checks"][0][k] = v;
    assert_eq!(evaluate(&plan).status, Status::Missing);
    plan["stages"][0]["checks"][0]["tests"][1]["value"] = json!("people/roles/settlements");
    assert_eq!(evaluate(&plan).status, Status::Observed);
    get(&mut plan, "scope", json!("all"));
    assert_eq!(evaluate(&plan).status, Status::Missing);
    get(
        &mut plan,
        "select",
        json!([{"field":"id","value":"people/team/departed"}]),
    );
    let empty = evaluate(&plan);
    assert_eq!(empty.checks[0].selected, 0);
    assert_eq!(empty.status, Status::Missing);
}

#[test]
fn source_inventory_only_discloses_paths_on_request() {
    let dir = sample();
    fs::write(
        dir.path().join(".corpospec/local.yaml"),
        "private/key:\n  - token~name: payload-sentinel\n",
    )
    .unwrap();
    for sources in [false, true] {
        let mut cmd = cli();
        cmd.args(["report", "fields"])
            .arg(dir.path())
            .args(["--format", "json"]);
        if sources {
            cmd.arg("--sources");
        }
        let result = cmd.assert().success();
        let body = String::from_utf8_lossy(&result.get_output().stdout);
        assert!(!body.contains("payload-sentinel"));
        assert_eq!(body.contains("local.yaml"), sources);
        assert_eq!(body.contains("/private~1key/token~0name"), sources);
    }
}

#[test]
fn integer_cohorts_include_equivalent_yaml_spellings() {
    use corpospec_report::{
        inventory::Snapshot,
        lifecycle::{Plan, Status},
    };
    let checkout = sample();
    let data = checkout.path().join(".corpospec");
    let roles = data.join("people/roles");
    fs::create_dir_all(&roles).unwrap();
    let record =
        fs::read_to_string(examples().join("relay/people/roles/settlements.yaml")).unwrap();
    fs::write(roles.join("settlements.yaml"), &record).unwrap();
    let plan = Plan::decode(
        br#"{"version":"corpospec.lifecycle/v1","stages":[
      {"id":"review","title":"Review every single-seat role","checks":[
        {"schema":"role","scope":"all","select":[{"field":"headcount","value":1}],"tests":[
          {"test":"equals","field":"title","value":"Settlement lead"},
          {"test":"at_least","field":"headcount","value":1},
          {"test":"at_most","field":"headcount","value":1}
        ]}]}]}"#,
    )
    .unwrap();
    for n in ["1", "1.0", "1e0"] {
        let other = record
            .replace("/settlements", "/other")
            .replace("Settlement lead", "Other role")
            .replace("headcount: 1", &format!("headcount: {n}"));
        fs::write(roles.join("other.yaml"), other).unwrap();
        let result = plan
            .evaluate(&Snapshot::load(&data).unwrap(), None)
            .unwrap();
        let stage = &result.stages[0];
        let check = &stage.checks[0];
        assert_eq!((check.invalid, check.selected, check.matched), (0, 2, 1));
        assert_eq!(stage.status, Status::Missing);
        assert_eq!(check.failed_fields.iter().collect::<Vec<_>>(), ["title"]);
    }
}

#[test]
fn field_counts_across_directories_use_distinct_paths_and_never_join_records() {
    let output = tempdir().unwrap();
    let html = output.path().join("all.html");
    let root = examples();
    let mut cmd = cli();
    cmd.args(["report", "fields"])
        .arg(&root)
        .args(["--corpospec-dir", "acme", "--format", "json"]);
    for other in [
        "creator-acme",
        "fieldwork",
        "forge",
        "relay",
        "roastery",
        "studio",
        "swim",
    ] {
        cmd.args(["--also", other]);
    }
    let report = cmd.arg("--html").arg(&html).assert().success();
    let doc = json(&report.get_output().stdout);
    assert_eq!(doc["directories"], 8);
    assert_eq!(
        doc["usage"],
        json!({"schemas":196,"schemas_used":196,"fields":4792,"fields_used":3636})
    );
    assert_eq!(doc["records"], 975);
    assert_eq!(doc["roots"]["manifest"]["fields"]["company_id"], 8);
    let content = fs::read_to_string(&html).unwrap();
    assert!(content.contains("Unused fields"));
    assert!(!content.contains("teo@relay.example"));
    cmd.assert().failure();
    assert_eq!(fs::read_to_string(html).unwrap(), content);

    for other in ["acme/.", "acme/people", "missing"] {
        cli()
            .args(["report", "fields"])
            .arg(&root)
            .args([
                "--corpospec-dir",
                "acme",
                "--also",
                other,
                "--format",
                "json",
            ])
            .assert()
            .failure()
            .stdout("");
    }
    cli()
        .args(["report", "fields"])
        .arg(&root)
        .args(["--corpospec-dir", "acme", "--also", "relay", "--sources"])
        .assert()
        .failure()
        .stdout("");
}
