//! Before 0.20 a tool's server was an opaque pointer. A local descriptor
//! cannot supply a registered type or its fields in a newer reader.
use assert_cmd::Command;
use serde_json::{Value, json};
use std::fs;
use tempfile::TempDir;

const FILE: &str = "mcp/servers/warehouse.yaml";

fn manifest() -> Value {
    json!({"corpospec_version":"0.19.0","schema_version":"0.19.0","company_id":"warehouse",
           "created":"2025-01-01","pillars":["integrations"]})
}

fn local() -> Value {
    json!({"kind":"mcp_server","id":"mcp/servers/sorter","name":"Private test description",
           "tools":["mcp/tools/not-imported"],"status":"production",
           "rate_limits":{"engineering_rpm":500},"observability":{"sentry_dsn_env":"EXAMPLE_DSN"}})
}

fn write(dir: &TempDir, path: &str, v: Value) {
    let path = dir.path().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_string(&v).unwrap()).unwrap();
}

fn fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(&dir, "manifest.yaml", manifest());
    write(&dir, FILE, local());
    dir
}

fn cli(dir: &TempDir, args: &[&str]) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(args).arg("--corpospec-dir").arg(dir.path());
    cmd
}

fn report(dir: &TempDir, args: &[&str]) -> Value {
    let output = cli(dir, args).args(["--format", "json"]).assert().success();
    serde_json::from_slice(&output.get_output().stdout).unwrap()
}

#[test]
fn old_local_descriptors_are_visible_only_as_unmapped_sources() {
    let dir = fixture();
    cli(&dir, &["validate"])
        .assert()
        .success()
        .stderr(predicates::str::contains("unregistered local MCP server"));
    for layer in ["2", "3", "4"] {
        cli(&dir, &["validate", "--layer", layer])
            .assert()
            .success();
    }
    let tree = report(&dir, &["tree"]);
    assert_eq!(tree["unknown_files"], json!([FILE]));
    let fields = report(&dir, &["report", "fields"]);
    assert_eq!(fields["roots"]["mcp-server"]["records"], 0);
    assert_eq!(fields["roots"]["mcp-server"]["invalid"], 0);
    assert_eq!(fields["unmapped"], 1);
    let sources = report(&dir, &["report", "fields", "--sources"]);
    let source = sources
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["file"] == FILE)
        .unwrap();
    assert_eq!(source["status"], "unmapped");
    assert_eq!(source["schema"], Value::Null);
    let register = report(&dir, &["report", "register", "--schema", "mcp-server"]);
    assert_eq!(register["records"], 0);
    cli(
        &dir,
        &["report", "register", "--schema", "mcp-server", "--check"],
    )
    .assert()
    .failure();
    let pillars = report(&dir, &["report", "pillars"]);
    assert_eq!(pillars["local_records"], 1);
    assert_eq!(pillars["pillars"]["integrations"]["records"], 0);
    let links = report(&dir, &["report", "links"]);
    assert_eq!(links["links"], json!([]));
    assert_eq!(links["broken"], 0);
    for alias in ["mcp/servers/sorter", "mcp/servers/warehouse"] {
        cli(&dir, &["report", "links", "--from", alias])
            .assert()
            .failure();
    }
}

#[test]
fn a_local_id_still_participates_in_duplicate_and_typed_reference_checks() {
    let dir = fixture();
    write(
        &dir,
        "custom/other.yaml",
        json!({"id":"mcp/servers/sorter"}),
    );
    cli(&dir, &["validate", "--layer", "3"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("duplicate id"));
    cli(&dir, &["report", "fields"]).assert().failure();
    write(&dir, "custom/other.yaml", json!({"id":"custom/other"}));
    for alias in ["mcp/servers/sorter", "mcp/servers/warehouse"] {
        write(
            &dir,
            "people/roles/picker.yaml",
            json!({"id":"people/roles/picker","title":"Picker",
           "level":"lead","unit":"operations","reports_to":alias,"responsibilities":["Sort orders"]}),
        );
        cli(&dir, &["validate", "--layer", "3"]).assert().failure();
    }
}

#[test]
fn invalid_or_new_manifests_and_mixed_records_cannot_disable_validation() {
    let dir = fixture();
    for field in ["corpospec_version", "schema_version"] {
        let mut m = manifest();
        m.as_object_mut().unwrap().remove(field);
        write(&dir, "manifest.yaml", m);
        cli(&dir, &["validate", "--layer", "3"]).assert().failure();
    }
    for (a, b) in [
        ("0.20.0", "0.20.0"),
        ("0.18.2", "0.19.0"),
        ("0.19.0", "0.20.0"),
        ("0.19.0-alpha", "0.19.0-alpha"),
        ("0.19.1", "0.19.1"),
        ("0.19.x", "0.19.x"),
    ] {
        let mut m = manifest();
        m["corpospec_version"] = json!(a);
        m["schema_version"] = json!(b);
        write(&dir, "manifest.yaml", m);
        cli(&dir, &["validate", "--layer", "2"]).assert().failure();
        cli(&dir, &["validate", "--layer", "3"]).assert().failure();
        assert_eq!(report(&dir, &["tree"])["unknown_files"], json!([]));
    }
    write(&dir, "manifest.yaml", manifest());
    for (key, value) in [
        ("kind", json!("mcp-server")),
        ("kind", json!(null)),
        ("$schema", json!("mcp-server.schema.json")),
        ("schema_version", json!("0.20.0")),
        ("corpospec_version", json!("0.20.0")),
        ("owner", json!(null)),
        ("entity", json!("entity/co")),
        ("rate_limits", json!({"scopes_rpm":{}})),
        ("observability", json!({"error_reporting_env":null})),
    ] {
        let mut record = local();
        record[key] = value;
        write(&dir, FILE, record);
        cli(&dir, &["validate", "--layer", "2"]).assert().failure();
        cli(&dir, &["validate", "--layer", "3"]).assert().failure();
        cli(&dir, &["report", "register"]).assert().failure();
    }
}

#[test]
fn genuine_registrations_still_require_valid_tools_even_in_an_older_checkout() {
    let dir = fixture();
    let mut server = json!({"id":"mcp/servers/warehouse","entity":"entity/company","owner":"people/team/operator",
         "name":"Sort","description":"Classify parcels","version":"1","status":"production",
         "deployment":{"protocol":"stdio"},"authentication":{"method":"token","scope_model":"per operator"},
         "audit_logging":{"all_tool_calls":true},"tools":["mcp/tools/missing"]});
    write(&dir, FILE, server.clone());
    cli(&dir, &["validate", "--layer", "2"]).assert().success();
    cli(&dir, &["validate", "--layer", "4"]).assert().failure();
    assert_eq!(
        report(&dir, &["report", "fields"])["roots"]["mcp-server"]["records"],
        1
    );
    server["kind"] = json!("mcp_server");
    write(&dir, FILE, server);
    cli(&dir, &["validate", "--layer", "2"]).assert().failure();
}

#[test]
fn old_tool_pointers_are_opaque_and_cannot_meet_a_server_requirement() {
    let dir = fixture();
    write(
        &dir,
        "people/team/operator.yaml",
        json!({
            "id":"people/team/operator","name":{"given":"Lee","family":"Rae","full":"Lee Rae"},
            "type":"Person","status":"active","email":"operator@example.org"
        }),
    );
    write(
        &dir,
        "mcp/tools/weigh.yaml",
        json!({
            "id":"mcp/tools/weigh","server":"mcp/servers/sorter","name":"read_weight",
            "description":"Read the latest weight.","side_effects":["read_only"],"risk_tier":"minimal",
            "status":"stable","required_permissions":["scale:read"],"human_in_loop":"autonomous",
            "audit_logged":true,"max_runtime_seconds":8,"owner":"people/team/operator","created_at":"2025-02-01"
        }),
    );
    cli(&dir, &["validate"]).assert().success();
    let graph = report(&dir, &["report", "links", "--from", "mcp/tools/weigh"]);
    assert_eq!(graph["links"].as_array().unwrap().len(), 1);
    assert_eq!(graph["links"][0]["fields"], json!(["owner"]));
    assert_eq!(graph["boundaries"][0]["field"], "server");
    assert_eq!(graph["boundaries"][0]["kind"], "artifact");
    write(
        &dir,
        "check.json",
        json!({
            "version":"corpospec.lifecycle/v1", "stages":[{
                "id":"registered","title":"Require a server registration","checks":[{
                    "schema":"mcp-tool","scope":"all","tests":[{
                        "test":"links_to","field":"server","target":"mcp-server"
                    }]
                }]
            }]
        }),
    );
    cli(&dir, &["lifecycle", "--require", "registered"])
        .arg("--plan")
        .arg(dir.path().join("check.json"))
        .assert()
        .code(1)
        .stdout(predicates::str::contains("Missing"));
    let mut m = manifest();
    m["operating_model"] = json!("governance/model");
    write(&dir, "manifest.yaml", m);
    write(
        &dir,
        "governance/model.yaml",
        json!({
            "id":"governance/model","as_of":"2025-02-12","pillars":[{
                "pillar":"integrations","mode":"maintained","owner":"people/team/operator","rationale":"Record each tool and its operator.",
                "requirements":[{"schema":"mcp-server","minimum":1,"fields":["name"]}]
            }]
        }),
    );
    let scope = report(&dir, &["report", "pillars"]);
    assert_eq!(
        scope["pillars"]["integrations"]["checks"][0]["qualifying"],
        0
    );
    assert_eq!(scope["requirements_met"], false);
    cli(&dir, &["report", "pillars", "--check"])
        .assert()
        .code(1);

    // Switching either pin invalidates the historical opaque-pointer allowance,
    // even when a caller runs only domain consistency.
    let mut m = manifest();
    m["schema_version"] = json!("0.20.0");
    write(&dir, "manifest.yaml", m);
    fs::remove_file(dir.path().join(FILE)).unwrap();
    fs::remove_file(dir.path().join("governance/model.yaml")).unwrap();
    cli(&dir, &["validate", "--layer", "4"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("link a registered MCP server"));
}

#[test]
fn only_a_real_root_manifest_can_select_the_old_layout() {
    let dir = fixture();
    write(&dir, "local/manifest.yaml", manifest());
    fs::remove_file(dir.path().join("manifest.yaml")).unwrap();
    cli(&dir, &["validate", "--layer", "2"]).assert().failure();
    cli(&dir, &["validate", "--layer", "3"]).assert().failure();
    assert!(
        report(&dir, &["tree"])["unknown_files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f != FILE)
    );
    let mut invalid = manifest();
    invalid["created"] = json!("2025-02-30");
    write(&dir, "manifest.yaml", invalid);
    cli(&dir, &["validate", "--layer", "3"]).assert().failure();

    for version in ["0.16.0", "0.17.0", "0.17.1", "0.18.1", "0.18.2", "0.19.0"] {
        let mut m = manifest();
        m["corpospec_version"] = json!(version);
        m["schema_version"] = json!(version);
        write(&dir, "manifest.yaml", m);
        cli(&dir, &["validate", "--layer", "2"]).assert().success();
    }
}
