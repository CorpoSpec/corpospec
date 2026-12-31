use assert_cmd::Command;
use predicates::prelude::*;

fn corpospec() -> Command {
    Command::cargo_bin("corpospec").unwrap()
}

fn workspace() -> &'static std::path::Path {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace/crates/corpospec-cli")
}

fn example(command: &str) -> Command {
    let dir = std::env::var_os("CORPOSPEC_DIR").unwrap_or_else(|| "examples/acme".into());
    let mut cli = corpospec();
    cli.arg(command)
        .arg(workspace())
        .arg("--corpospec-dir")
        .arg(dir);
    cli
}

#[test]
fn binary_version_matches_workspace() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_corpospec"))
        .arg("--version")
        .output()
        .expect("run installed command");
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("corpospec ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

#[test]
fn help_shows_all_subcommands() {
    corpospec()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("validate"))
        .stdout(predicate::str::contains("report"))
        .stdout(predicate::str::contains("simulate"))
        .stdout(predicate::str::contains("runway"))
        .stdout(predicate::str::contains("dilution"))
        .stdout(predicate::str::contains("compliance"))
        .stdout(predicate::str::contains("consistency"))
        .stdout(predicate::str::contains("divergence"))
        .stdout(predicate::str::contains("schema"))
        .stdout(predicate::str::contains("init"))
        .stdout(predicate::str::contains("tree"));
}

#[test]
fn tree_against_example_text() {
    example("tree")
        .assert()
        .success()
        .stdout(predicate::str::contains("tree"))
        .stdout(predicate::str::contains("entity"))
        .stdout(predicate::str::contains("governance"))
        .stdout(predicate::str::contains("files"));
}

#[test]
fn tree_json_output_is_parseable() {
    let assert = example("tree")
        .args(["--format", "json"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("tree --format json must emit valid JSON");
    assert!(parsed["files_total"].as_u64().unwrap() > 0);
    assert!(parsed["pillars"].is_array());
}

#[test]
fn tree_missing_corpospec_dir_fails_gracefully() {
    let dir = tempfile::tempdir().unwrap();
    corpospec()
        .args(["tree", dir.path().to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no .corpospec directory"));
}

#[test]
fn validate_against_example() {
    example("validate")
        .assert()
        .success()
        .stdout(predicate::str::contains("SUCCESS"));
}

#[test]
fn runway_json_output() {
    example("runway")
        .args(["--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("months_at_current_burn"))
        .stdout(predicate::str::contains("cash_in_3_months"))
        .stdout(predicate::str::contains("reaches_profitability"));
}

#[test]
fn compliance_soc2_json_output() {
    example("compliance")
        .args(["--framework", "soc2", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("framework"))
        .stdout(predicate::str::contains("controls"))
        .stdout(predicate::str::contains("readiness_score"));
}

#[test]
fn compliance_gdpr_json_output() {
    example("compliance")
        .args(["--framework", "gdpr", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"gdpr\""));
}

#[test]
fn consistency_json_output() {
    example("consistency")
        .args(["--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("checks_run"))
        .stdout(predicate::str::contains("violations"))
        .stdout(predicate::str::contains("status"));
}

#[test]
fn simulate_json_output() {
    example("simulate")
        .args(["--format", "json", "--horizon", "6"])
        .assert()
        .success()
        .stdout(predicate::str::contains("months"))
        .stdout(predicate::str::contains("zero_cash_month"))
        .stdout(predicate::str::contains("total_revenue"));
}

#[test]
fn simulate_text_output() {
    example("simulate")
        .args(["--horizon", "3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Financial Simulation"));
}

#[test]
fn schema_list_shows_all_slugs() {
    corpospec()
        .args(["schema", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("entity"))
        .stdout(predicate::str::contains("manifest"))
        .stdout(predicate::str::contains("financial-model"))
        .stdout(predicate::str::contains("stakeholder"));
}

#[test]
fn schema_list_json_output() {
    let response = corpospec()
        .args(["schema", "list", "--format", "json"])
        .assert()
        .success();
    let value: serde_json::Value = serde_json::from_slice(&response.get_output().stdout).unwrap();
    let mut expected = corpospec_validate::schemas::all_schemas()
        .into_keys()
        .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(value["schemas"], serde_json::json!(expected));
}

#[test]
fn schema_paths_json_matches_checked_file_and_registry_order() {
    let response = corpospec()
        .args(["schema", "paths", "--format", "json"])
        .assert()
        .success();
    let bytes = &response.get_output().stdout;
    let checked = std::fs::read(workspace().join("schema-paths.json")).unwrap();
    assert!(
        bytes == &checked,
        "Refresh schema-paths.json as described in CONTRIBUTING.md"
    );
    let index: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(index["format_version"], 1);
    assert_eq!(index["version"], concat!("v", env!("CARGO_PKG_VERSION")));
    let exported: Vec<_> = index["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["slug"].as_str().unwrap(), r["path"].as_str().unwrap()))
        .collect();
    let registered: Vec<_> = corpospec_types::published_roots()
        .flat_map(|root| root.paths.iter().map(|p| (root.slug, p.prefix())))
        .collect();
    assert_eq!(exported, registered);
}

#[test]
fn schema_paths_match_validator_dispatch() {
    #[derive(serde::Deserialize)]
    struct Rule {
        slug: String,
        kind: String,
        path: String,
    }

    // Reproduce the documented lookup as an external consumer of the JSON.
    fn resolve<'a>(rules: &'a [Rule], file: &str) -> Option<&'a str> {
        let stem = file
            .strip_suffix(".yaml")
            .or_else(|| file.strip_suffix(".md"))
            .unwrap_or(file);
        rules
            .iter()
            .filter(|rule| match rule.kind.as_str() {
                "singleton" => stem == rule.path,
                "collection" | "prefix" => file.starts_with(&rule.path),
                kind => panic!("unknown rule kind: {kind}"),
            })
            // min_by_key keeps the first rule on a tie.
            .min_by_key(|rule| std::cmp::Reverse(rule.path.len()))
            .map(|rule| rule.slug.as_str())
    }

    let checked = std::fs::read(workspace().join("schema-paths.json")).unwrap();
    let mut index: serde_json::Value = serde_json::from_slice(&checked).unwrap();
    let rules: Vec<Rule> = serde_json::from_value(index["rules"].take()).unwrap();
    for rule in &rules {
        for suffix in [
            "",
            ".yaml",
            ".md",
            ".yml",
            ".yaml.md",
            "-extra.yaml",
            "sample.yaml",
            "nested/review.md",
        ] {
            let file = format!("{}{suffix}", rule.path);
            assert_eq!(
                resolve(&rules, &file),
                corpospec_types::root_for_path(&file).map(|root| root.slug),
                "{file}"
            );
        }
    }
}

#[test]
fn runway_text_output() {
    example("runway")
        .assert()
        .success()
        .stdout(predicate::str::contains("Runway Projection"));
}

#[test]
fn divergence_json_output() {
    example("divergence")
        .args(["--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("periods"))
        .stdout(predicate::str::contains("total_divergences"));
}

#[test]
fn init_creates_corpospec_dir() {
    let dir = tempfile::tempdir().unwrap();
    corpospec()
        .args([
            "init",
            dir.path().to_str().unwrap(),
            "--company-id",
            "test-co",
            "--jurisdiction",
            "DE",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Initialized .corpospec/"));

    assert!(dir.path().join(".corpospec/manifest.yaml").exists());
    assert!(dir.path().join(".corpospec/entity/company.yaml").exists());

    // Pillar directories must be scaffolded so a freshly
    // initialized repo has a complete pillar coverage map.
    for pillar_dir in [
        ".corpospec/privacy/processing-records",
        ".corpospec/privacy/dpias",
        ".corpospec/operations/services",
        ".corpospec/operations/slas",
        ".corpospec/operations/runbooks",
        ".corpospec/knowledge/artefacts",
        ".corpospec/sustainability/emissions-inventories",
    ] {
        assert!(
            dir.path().join(pillar_dir).is_dir(),
            "expected pillar dir {} to be scaffolded by init",
            pillar_dir
        );
    }

    // Manifest must declare the new pillars.
    let manifest = std::fs::read_to_string(dir.path().join(".corpospec/manifest.yaml")).unwrap();
    for pillar in ["privacy", "operations", "knowledge", "sustainability"] {
        assert!(
            manifest.contains(&format!("- {}", pillar)),
            "expected manifest to declare pillar '{}': {}",
            pillar,
            manifest
        );
    }
}

#[test]
fn init_fails_if_already_exists() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".corpospec")).unwrap();

    corpospec()
        .args([
            "init",
            dir.path().to_str().unwrap(),
            "--company-id",
            "test-co",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn validate_json_includes_seven_layers_and_preserves_failure_status() {
    let output = example("validate")
        .args(["--format", "json"])
        .assert()
        .success();
    let report: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert_eq!(report["passed"], true);
    assert_eq!(report["layers"].as_array().unwrap().len(), 7);
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".corpospec")).unwrap();
    std::fs::write(dir.path().join(".corpospec/manifest.yaml"), "id: x\nid: y").unwrap();
    let invalid = corpospec()
        .arg("validate")
        .arg(dir.path())
        .args(["--format", "json", "--layer", "1"])
        .assert()
        .failure();
    let result: serde_json::Value = serde_json::from_slice(&invalid.get_output().stdout).unwrap();
    assert_eq!(result["passed"], false);
    assert_eq!(result["total_errors"], 1);
}

#[test]
fn roundtrip_requires_exact_extensions_and_minimum_typed_count() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let records = dir.path().join("records[1]");
    std::fs::create_dir(&records)?;
    std::fs::copy(
        workspace().join("examples/forge/manifest.yaml"),
        records.join("manifest.yaml"),
    )?;
    std::fs::write(records.join("extra.yaml"), "name: example\n")?;
    let allow = dir.path().join("extensions.txt");
    std::fs::write(&allow, "# Extension paths\n\nextra.yaml\n")?;
    let validate = || {
        let mut cmd = corpospec();
        cmd.arg("validate").arg(dir.path()).args([
            "--layer",
            "1",
            "--corpospec-dir",
            "records[1]",
            "--roundtrip",
        ]);
        cmd
    };

    validate()
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unclaimed"));
    validate()
        .arg("--unclaimed-file")
        .arg(&allow)
        .args(["--min-typed", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 typed"));
    validate()
        .arg("--unclaimed-file")
        .arg(&allow)
        .args(["--min-typed", "2"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("at least 2"));
    std::fs::write(&allow, "extra.yaml\nextra.yaml\n")?;
    validate()
        .arg("--unclaimed-file")
        .arg(&allow)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unclaimed"));
    std::fs::write(&allow, "extra.yaml\n")?;
    std::fs::remove_file(records.join("extra.yaml"))?;
    validate()
        .arg("--unclaimed-file")
        .arg(&allow)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unclaimed"));
    let result = validate().args(["--format", "json"]).assert().success();
    let report: serde_json::Value = serde_json::from_slice(&result.get_output().stdout)?;
    assert_eq!(report["passed"], true);
    std::fs::write(
        records.join("manifest.yaml"),
        "company_id: UNREADABLE_SENTINEL",
    )?;
    validate()
        .assert()
        .code(1)
        .stderr(predicate::str::contains("manifest.yaml"))
        .stderr(predicate::str::contains("UNREADABLE_SENTINEL").not());
    Ok(())
}

#[test]
fn roundtrip_policy_flags_require_roundtrip() {
    for flag in ["--min-typed", "--unclaimed-file"] {
        corpospec()
            .args(["validate", flag, "1"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--roundtrip"));
    }
}

#[test]
fn roundtrip_still_runs_all_validation_layers() -> std::io::Result<()> {
    let output = corpospec()
        .arg("validate")
        .arg(workspace())
        .args([
            "--corpospec-dir",
            "examples/forge",
            "--roundtrip",
            "--min-typed",
            "75",
            "--format",
            "json",
        ])
        .assert()
        .success();
    let report: serde_json::Value = serde_json::from_slice(&output.get_output().stdout)?;
    assert_eq!(report["passed"], true);
    assert_eq!(report["layers"].as_array().map(Vec::len), Some(7));
    Ok(())
}

#[cfg(unix)]
#[test]
fn roundtrip_does_not_follow_links() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let data = dir.path().join(".corpospec");
    std::fs::create_dir(&data)?;
    std::os::unix::fs::symlink(dir.path(), data.join("cycle"))?;
    corpospec()
        .arg("validate")
        .arg(dir.path())
        .arg("--roundtrip")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("symbolic links"));
    Ok(())
}
