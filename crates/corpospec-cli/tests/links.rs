//! Exercise record discovery, traversal and private output at the CLI boundary.
use assert_cmd::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
}

fn company() -> TempDir {
    let dir = tempdir().unwrap();
    fs::copy(
        examples().join("forge/manifest.yaml"),
        dir.path().join("manifest.yaml"),
    )
    .unwrap();
    // The sample manifest links to its scope review. Keep that pair separate
    // from the records under test, with no synthetic links to them.
    write(
        &dir,
        "governance/model.yaml",
        "id: governance/model\nas_of: '2026-05-01'\npillars:\n  - {pillar: creator, mode: planned, rationale: Review after launch.}\n",
    );
    dir
}

fn write(dir: &TempDir, file: &str, body: impl AsRef<[u8]>) {
    let path = dir.path().join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn role(dir: &TempDir, name: &str, id: &str, manager: Option<&str>) {
    write(
        dir,
        &format!("people/roles/{name}.yaml"),
        json!({
            "id":id, "title":"private-marker", "level":"lead", "unit":"work",
            "reports_to":manager, "responsibilities":["Do not infer a link from people/roles/a"]
        })
        .to_string(),
    );
}

fn cli(dir: &Path) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "links", "--corpospec-dir"]).arg(dir);
    cmd
}

fn report(dir: &Path, args: &[&str], status: i32) -> Value {
    let result = cli(dir)
        .args(["--format", "json"])
        .args(args)
        .assert()
        .code(status);
    let output = result.get_output();
    for stream in [&output.stdout, &output.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains("private-marker"));
    }
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn each_record_needs_one_distinct_neighbour_only_when_requested() {
    let dir = company();
    role(&dir, "manager", "org/chief", None);
    role(&dir, "lead", "org/team-lead", Some("org/chief"));
    // Two separate pairs are sufficient. There need not be a route from
    // governance/model to the manager, who has only an incoming edge.
    let valid = report(dir.path(), &["--require-connected"], 0);
    assert_eq!(valid["isolated"], json!([]));
    assert_eq!(valid["links"].as_array().unwrap().len(), 2);

    // A reference to the record's own alias does not create another record.
    role(&dir, "self", "org/self", Some("org/self"));
    role(
        &dir,
        "self-path",
        "org/self-two",
        Some("people/roles/self-path"),
    );
    role(&dir, "standalone", "org/standalone", None);
    role(&dir, "local", "org/local", Some("vendor/private-marker"));
    write(&dir, "local/extension.yaml", "id: vendor/private-marker\n");
    let normal = report(dir.path(), &["--check"], 0);
    assert_eq!(
        normal["isolated"],
        json!([
            "people/roles/local.yaml",
            "people/roles/self-path.yaml",
            "people/roles/self.yaml",
            "people/roles/standalone.yaml"
        ])
    );
    assert_eq!(normal["broken"], 0);
    assert_eq!(normal["boundaries"][0]["kind"], "local");
    for args in [
        vec!["--require-connected"],
        vec!["--check", "--require-connected"],
    ] {
        assert_eq!(report(dir.path(), &args, 1), normal);
    }

    // A reverse edge elsewhere in the company prevents a false positive
    // even when a direction filter hides it from this private export.
    let scoped = report(
        dir.path(),
        &["--from", "org/chief", "--direction", "outgoing"],
        0,
    );
    assert_eq!(scoped["links"], json!([]));
    assert_eq!(scoped["isolated"], json!([]));
    let single = report(dir.path(), &["--from", "org/self"], 0);
    assert_eq!(single["isolated"], json!(["people/roles/self.yaml"]));
    assert!(!single.to_string().contains("standalone"));
}

#[test]
fn requiring_every_record_also_rejects_broken_fields_and_scoped_checks() {
    let dir = company();
    role(&dir, "source", "org/source", Some("org/target"));
    role(&dir, "target", "org/target", Some("absent/private-marker"));
    let broken = report(dir.path(), &["--require-connected"], 1);
    assert_eq!(broken["isolated"], json!([]));
    assert_eq!(broken["broken"], 1);
    let output = dir.path().join("partial.html");
    cli(dir.path())
        .args([
            "--from",
            "org/source",
            "--to",
            "org/target",
            "--require-connected",
            "--html",
        ])
        .arg(&output)
        .assert()
        .code(2)
        .stdout("");
    assert!(!output.exists());
}

#[test]
fn failing_gate_writes_the_same_private_list_in_html_json_and_text() {
    let dir = company();
    role(&dir, "missing-link", "org/private-marker", None);
    let path = dir.path().join("isolated.html");
    let out = cli(dir.path())
        .args(["--require-connected", "--html"])
        .arg(&path)
        .assert()
        .code(1);
    let text = String::from_utf8_lossy(&out.get_output().stdout);
    assert!(text.contains("1 isolated") && text.contains("people/roles/missing-link.yaml"));
    assert!(!text.contains("private-marker"));
    let body = fs::read_to_string(path).unwrap();
    let data = body
        .split_once(r#"<script type="application/json" id="data">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let embedded: Value = serde_json::from_str(data).unwrap();
    assert_eq!(embedded, report(dir.path(), &["--require-connected"], 1));
    assert!(body.contains(r#"id="isolated""#) && body.contains("Isolated records"));
    assert!(!body.contains("private-marker"));
}

#[test]
fn forge_traces_a_product_to_its_market_and_retains_source_fields_in_reverse() {
    let dir = examples().join("forge");
    let start = "operations/stock-movements/release.yaml";
    let market = "market/icp/shutdown-depot.yaml";
    let forward = report(&dir, &["--from", start, "--to", market, "--check"], 0);
    let route = [
        start,
        "product/revisions/m42.yaml",
        "product/m42-sleeve.yaml",
        market,
    ];
    assert_eq!(forward["scope"]["route"], json!(route));
    assert_eq!(forward["typed_fields"], 3);
    assert!(forward["links"].as_array().unwrap().iter().any(|link| {
        link["target"] == market && link["fields"] == json!(["target_customers[0].icp_reference"])
    }));

    let reverse = cli(&dir)
        .args(["--format", "yaml", "--direction", "incoming"])
        .args(["--from", market, "--to", start, "--check"])
        .assert()
        .success();
    let reverse: Value = serde_yaml::from_slice(&reverse.get_output().stdout).unwrap();
    assert_eq!(
        reverse["scope"]["route"],
        json!(route.into_iter().rev().collect::<Vec<_>>())
    );
    assert_eq!(reverse["links"], forward["links"]);

    let short = report(
        &dir,
        &["--from", start, "--to", market, "--depth", "2", "--check"],
        1,
    );
    assert_eq!(short["records"].as_array().unwrap().len(), 2);
    assert!(short["scope"]["route"].is_null());
    assert_eq!(short["links"], json!([]));
    assert_eq!(short["isolated"], json!([]));
}

#[test]
fn aliases_and_cycles_resolve_once_and_both_selects_the_shorter_direction() {
    let dir = company();
    role(&dir, "a", "org/one", Some("people/roles/b"));
    role(&dir, "b", "org/two", Some("org/three"));
    role(&dir, "c", "org/three", Some("org/one"));
    let (a, b, c) = (
        "people/roles/a.yaml",
        "people/roles/b.yaml",
        "people/roles/c.yaml",
    );
    let forward = report(
        dir.path(),
        &["--from", "org/one", "--to", "people/roles/c", "--check"],
        0,
    );
    assert_eq!(forward["scope"]["route"], json!([a, b, c]));
    let both = report(
        dir.path(),
        &["--from", a, "--to", c, "--direction", "both", "--check"],
        0,
    );
    assert_eq!(both["scope"]["route"], json!([a, c]));
    assert_eq!(
        both["links"],
        json!([{"source":c,"target":a,"fields":["reports_to"]}])
    );
    let all = report(
        dir.path(),
        &["--from", "org/one", "--depth", "32", "--check"],
        0,
    );
    assert_eq!(all["records"].as_array().unwrap().len(), 3);
    assert_eq!(all["typed_fields"], 3);
    cli(dir.path())
        .args(["--from", a, "--to", "org/one"])
        .assert()
        .failure();
}

#[test]
fn sibling_roles_cannot_zigzag_through_a_shared_manager() {
    let dir = company();
    role(&dir, "a", "org/one", Some("org/boss"));
    role(&dir, "b", "org/two", Some("org/boss"));
    role(&dir, "manager", "org/boss", None);
    let args = [
        "--from",
        "org/one",
        "--to",
        "org/two",
        "--direction",
        "both",
    ];
    let result = report(dir.path(), &args, 0);
    assert!(result["scope"]["route"].is_null());
    assert_eq!(result["links"], json!([]));
    let failed = cli(dir.path())
        .args(args)
        .args(["--check", "--format", "json"])
        .assert()
        .code(1);
    let held: Value = serde_json::from_slice(&failed.get_output().stdout).unwrap();
    assert_eq!(held, result);
    let neighbours = report(dir.path(), &["--from", "org/one", "--depth", "32"], 0);
    assert_eq!(neighbours["links"].as_array().unwrap().len(), 1);
    assert_eq!(neighbours["records"].as_array().unwrap().len(), 2);
}

#[test]
fn broken_references_are_counted_per_field_and_scoped_to_visible_sources() {
    let dir = company();
    role(&dir, "a", "org/one", Some("org/boss"));
    role(&dir, "boss", "org/boss", None);
    role(&dir, "bad", "org/bad", Some("people/roles/boss.yaml"));
    role(
        &dir,
        "missing",
        "org/missing",
        Some("absent/private-marker"),
    );
    role(&dir, "wrong", "org/wrong", Some("entity/company"));
    role(&dir, "legacy", "org/legacy", Some("other/private-marker"));
    write(&dir, "local/support.yaml", "id: other/private-marker\n");
    write(
        &dir,
        "entity/company.yaml",
        "id: entity/company\nlegal_name: Demo\ntype: llc\njurisdiction: US\nfunctional_currency: USD\nstatus: active\n",
    );
    write(
        &dir,
        "operations/locations/site.yaml",
        "id: operations/locations/site\nentity: entity/company\nowner: other/private-marker\nname: Workshop\nkind: site\n",
    );

    let out = report(dir.path(), &["--check"], 1);
    assert_eq!(out["broken"], 4);
    let kinds: Vec<_> = out["boundaries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "requires_local_type",
            "invalid_reference",
            "local",
            "missing",
            "wrong_type"
        ]
    );
    let good = report(
        dir.path(),
        &["--from", "org/one", "--direction", "outgoing", "--check"],
        0,
    );
    assert_eq!(good["boundaries"], json!([]));
    let local = report(dir.path(), &["--from", "org/legacy", "--check"], 1);
    assert_eq!(local["broken"], 0);
    assert_eq!(local["links"], json!([]));
    assert_eq!(local["boundaries"][0]["target"], "local/support.yaml");
    cli(dir.path())
        .args(["--from", "local/support"])
        .assert()
        .failure();
}

#[test]
fn mixed_changelog_references_share_a_typed_edge_but_artifacts_remain_opaque() {
    let dir = company();
    let decision = "governance/decisions/0001-heat-origin";
    let decision_file = format!("{decision}.md");
    write(
        &dir,
        &decision_file,
        fs::read(examples().join("forge").join(&decision_file)).unwrap(),
    );
    write(&dir, "local/hidden.yaml", "id: support/private-marker\n");
    role(&dir, "a", "org/one", None);
    let release = "operations/releases/server-1-8-0.yaml";
    let mut doc: Value =
        serde_yaml::from_slice(&fs::read(examples().join("acme").join(release)).unwrap()).unwrap();
    doc["artefact_ref"] = json!(decision);
    doc["bdr_refs"] = json!([decision]);
    doc["changelog"][0]["source_ref"] = json!(decision);
    doc["changelog"][1]["source_ref"] = json!("support/private-marker");
    doc["changelog"][2]["source_ref"] = json!("org/one");
    write(&dir, release, doc.to_string());
    let result = report(dir.path(), &["--from", release], 0);
    assert_eq!(
        result["links"],
        json!([{
            "source":release, "target":decision_file,
            "fields":["bdr_refs[0]","changelog[0].source_ref"]
        }])
    );
    let boundaries = result["boundaries"].as_array().unwrap();
    for field in ["artefact_ref", "changelog[1].source_ref"] {
        assert!(
            boundaries
                .iter()
                .any(|b| b["field"] == field && b["kind"] == "artifact" && b["target"].is_null())
        );
    }
    assert!(
        boundaries
            .iter()
            .any(|b| b["field"] == "changelog[2].source_ref" && b["kind"] == "wrong_type")
    );
    assert!(!result.to_string().contains("local/hidden"));
    // The artifact pointer remains opaque even when its value is the exact ID
    // of an otherwise isolated, registered role.
    role(&dir, "opaque", "org/opaque", None);
    doc["artefact_ref"] = json!("org/opaque");
    write(&dir, release, doc.to_string());
    let all = report(dir.path(), &[], 0);
    assert_eq!(
        all["isolated"],
        json!(["people/roles/a.yaml", "people/roles/opaque.yaml"])
    );
}

#[test]
fn ambiguous_ids_and_invalid_records_abort_even_outside_the_selected_path() {
    let dir = company();
    role(&dir, "a", "org/one", Some("org/boss"));
    role(&dir, "b", "org/boss", None);
    for (name, body) in [
        ("local/other.yaml", "id: org/one"),
        ("local/other.yaml", "id: people/roles/a"),
        ("people/roles/a.yml", "id: local/other"),
        ("people/roles/c.yaml", "id: org/private-marker"),
    ] {
        write(&dir, name, body);
        let html = dir.path().join("report.html");
        let run = cli(dir.path())
            .args(["--from", "org/one", "--html"])
            .arg(&html)
            .assert()
            .failure();
        assert!(run.get_output().stdout.is_empty());
        assert!(!String::from_utf8_lossy(&run.get_output().stderr).contains("private-marker"));
        assert!(!html.exists());
        fs::remove_file(dir.path().join(name)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn explorer_rejects_control_names_escapes_markup_and_never_replaces_files() {
    use std::os::unix::fs::PermissionsExt;
    let dir = company();
    role(&dir, "a", "org/one", Some("org/boss"));
    role(&dir, "<em>", "org/boss", None);
    for control in ['\u{1b}', '\u{202e}'] {
        let path = format!("local/{control}hidden.yaml");
        write(&dir, &path, "id: local/unknown");
        let run = cli(dir.path()).assert().failure();
        assert!(run.get_output().stdout.is_empty());
        assert!(!String::from_utf8_lossy(&run.get_output().stderr).contains(control));
        fs::remove_file(dir.path().join(path)).unwrap();
    }
    let html = dir.path().join("review.html");
    let run = cli(dir.path())
        .args(["--check", "--html"])
        .arg(&html)
        .assert()
        .success();
    let text = String::from_utf8_lossy(&run.get_output().stdout);
    assert!(text.contains("reports_to") && !text.contains("private-marker"));
    let body = fs::read_to_string(&html).unwrap();
    assert!(body.contains(r"people/roles/\u003cem>.yaml"));
    assert!(!body.contains("private-marker") && !body.contains("people/roles/<em>"));
    assert_eq!(fs::metadata(&html).unwrap().permissions().mode() & 0o077, 0);
    fs::write(&html, "keep me").unwrap();
    cli(dir.path()).arg("--html").arg(&html).assert().failure();
    assert_eq!(fs::read_to_string(html).unwrap(), "keep me");
}

#[test]
fn the_strict_audit_rejects_missing_historical_citations_without_guessing_by_number() {
    let dir = company();
    let file = "governance/decisions/0001-heat-origin.md";
    let doc = fs::read_to_string(examples().join("forge").join(file)).unwrap();
    let old_name = "governance/decisions/0001-previous-name";
    let doc = doc.replacen(
        "risk_level:",
        &format!("related: [{old_name}]\nrisk_level:"),
        1,
    );
    write(&dir, file, doc);
    let result = report(dir.path(), &["--check"], 1);
    assert!(
        result["boundaries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["field"] == "related[0]" && b["kind"] == "missing" && b["source"] == file),
        "{result}"
    );
}
