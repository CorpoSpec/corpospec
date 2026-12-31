use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Create a minimal valid repo with data inside .corpospec/.
/// Uses a path unmapped by schema_for_path so Layer 2 skips it.
fn create_valid_repo(dir: &TempDir) {
    let data_root = dir.path().join(".corpospec");
    let journal_dir = data_root.join("journal");
    fs::create_dir_all(&journal_dir).unwrap();
    fs::write(journal_dir.join("2026-01-01.yaml"), "title: test entry").unwrap();
}

/// Create a valid repo with a schema-conformant manifest for Layer 7 tests.
fn create_repo_with_manifest(dir: &TempDir) {
    create_valid_repo(dir);
    let data_root = dir.path().join(".corpospec");
    fs::write(
        data_root.join("manifest.yaml"),
        "corpospec_version: '0.1.0'\ncompany_id: test\ncreated: '2026-01-01'\nschema_version: '0.1.0'\npillars:\n  - entity",
    )
    .unwrap();
}

#[test]
fn binary_version_matches_workspace() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_corpospec-validate"))
        .arg("--version")
        .output()
        .expect("run installed command");
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        concat!("corpospec-validate ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

#[test]
fn cli_succeeds_on_valid_repo() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("SUCCESS"));
}

#[test]
fn cli_fails_on_missing_corpospec_dir() {
    let dir = TempDir::new().unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .assert()
        .code(2)
        .stderr(predicate::str::contains(".corpospec"));
}

#[test]
fn cli_fails_on_nonexistent_dir() {
    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(TempDir::new().unwrap().path().join("missing"))
        .assert()
        .code(2)
        .stderr(predicate::str::contains("Cannot resolve"));
}

#[test]
fn cli_fails_on_invalid_yaml() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    // Add a broken YAML file inside .corpospec/.
    let bad_dir = dir.path().join(".corpospec").join("bad");
    fs::create_dir_all(&bad_dir).unwrap();
    fs::write(bad_dir.join("broken.yaml"), "key: [invalid").unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("1")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("YAML parse error"));
}

#[test]
fn cli_rejects_empty_layer_selections() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);
    for args in [
        &["--layer", "0"][..],
        &["--layer", "8"][..],
        &["--layer", "7", "--insights", "none"][..],
    ] {
        cargo_bin_cmd!("corpospec-validate")
            .arg("validate")
            .arg(dir.path())
            .args(args)
            .assert()
            .code(2)
            .stderr(predicate::str::contains("layer"));
    }
}

#[test]
fn cli_schema_check_cannot_silently_drop_malformed_yaml() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);
    fs::write(dir.path().join(".corpospec/manifest.yaml"), "id: [").unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .args(["--layer", "2"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("YAML parse error"))
        .stdout(predicate::str::contains("Found 2 YAML files"));
}

#[test]
fn cli_layer_flag_runs_single_layer() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("1")
        .assert()
        .success()
        .stdout(predicate::str::contains("Layer 1"));
}

#[test]
fn cli_reports_schema_validation_error() {
    let dir = TempDir::new().unwrap();
    let data_root = dir.path().join(".corpospec");
    let entity_dir = data_root.join("entity");
    fs::create_dir_all(&entity_dir).unwrap();

    // Entity with only "id" — missing required fields (type, legal_name,
    // jurisdiction, status, custom) per the embedded schema.
    fs::write(entity_dir.join("company.yaml"), "id: entity/company").unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("2")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Layer 2"));
}

#[test]
fn cli_default_subcommand_uses_current_dir() {
    // Running without a subcommand should default to validate with root ".".
    // This will fail since the temp dir lacks .corpospec/.
    let dir = TempDir::new().unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .current_dir(dir.path())
        .assert()
        .code(2);
}

#[test]
fn cli_shows_help() {
    cargo_bin_cmd!("corpospec-validate")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Validate a CorpoSpec repository"));
}

#[test]
fn cli_cross_reference_failure() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    // Add a file with a broken cross-reference inside .corpospec/.
    let people_dir = dir.path().join(".corpospec").join("people").join("team");
    fs::create_dir_all(&people_dir).unwrap();
    fs::write(
        people_dir.join("participant.yaml"),
        "id: people/team/participant\nrole: people/roles/nonexistent",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("3")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Layer 3"));
}

#[test]
fn cli_domain_consistency_failure() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    let fin_dir = dir
        .path()
        .join(".corpospec")
        .join("financials")
        .join("actuals");
    fs::create_dir_all(&fin_dir).unwrap();
    fs::write(
        fin_dir.join("2026-q1.yaml"),
        "income_statement:\n  revenue: 100000\n  cost_of_revenue: 40000\n  gross_profit: 99999",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("4")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Layer 4"));
}

#[test]
fn cli_leave_ledgers_require_positive_days_and_cannot_supply_a_policy() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join(".corpospec/people");
    for subdir in ["team", "policies", "leave"] {
        fs::create_dir_all(root.join(subdir)).unwrap();
    }
    fs::write(
        root.join("team/staff.yaml"),
        "id: people/team/staff\ntype: Person\nname: { given: A, family: Sample, full: A Sample }\nemail: staff@example.com\nstatus: active\n",
    )
    .unwrap();
    fs::write(
        root.join("policies/flexible.yaml"),
        "id: people/policies/flexible-leave\nname: Flexible leave\n",
    )
    .unwrap();
    let ledger = |year: u16, policy: &str, days: &str| {
        fs::write(
            root.join(format!("leave/staff-{year}.yaml")),
            format!("id: people/leave/ledger/{year}\nperson: people/team/staff\npolicy: {policy}\n\
                     balance_days: -0.5\nentries:\n  - date: '{year}-05-31'\n    days: {days}\n    leave_type: vacation\n    status: requested\n"),
        )
        .unwrap();
    };
    let validate = || {
        cargo_bin_cmd!("corpospec-validate")
            .arg("validate")
            .arg(dir.path())
            .assert()
    };
    ledger(2025, "people/policies/flexible", "0.5");
    ledger(2026, "people/policies/flexible-leave", "0.5");
    validate().success();
    for days in ["0", "-0.5"] {
        ledger(2026, "people/policies/flexible-leave", days);
        validate()
            .code(1)
            .stderr(predicate::str::contains("positive duration"));
    }
    for target in [
        "people/leave/staff-2025",
        "people/leave/staff-2026",
        "people/leave/ledger/2025",
        "people/leave/ledger/2026",
    ] {
        ledger(2026, target, "0.5");
        validate().code(1).stderr(predicate::str::contains(
            "Layer 4: people/leave/staff-2026.yaml leave ledger cannot serve as a policy",
        ));
    }
}

#[test]
fn cli_bdr_completeness_failure() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    let dec_dir = dir
        .path()
        .join(".corpospec")
        .join("governance")
        .join("decisions");
    fs::create_dir_all(&dec_dir).unwrap();
    fs::write(dec_dir.join("0001-test.md"), "# No frontmatter\nJust text.").unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("5")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Layer 5"));
}

#[test]
fn cli_generate_schemas_creates_files() {
    let dir = TempDir::new().unwrap();
    let data_root = dir.path().join(".corpospec");
    fs::create_dir_all(&data_root).unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("generate-schemas")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated"));

    let schemas_dir = dir.path().join("schemas");
    assert!(schemas_dir.is_dir());

    let count = fs::read_dir(&schemas_dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".schema.json")
        })
        .count();
    // (pillar promotions).
    assert_eq!(count, 198);
}

#[test]
fn cli_validates_jurisdiction_de() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    let jur_dir = dir
        .path()
        .join(".corpospec")
        .join("entity")
        .join("jurisdiction");
    fs::create_dir_all(&jur_dir).unwrap();
    fs::write(
        jur_dir.join("de.yaml"),
        "id: entity/jurisdiction/de\n\
         entity: entity/company\n\
         handelsregister:\n\
         \x20 court: Amtsgericht Muenchen\n\
         \x20 number: HRB 123456\n",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("2")
        .assert()
        .success();
}

#[test]
fn cli_validates_resolution() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    let res_dir = dir
        .path()
        .join(".corpospec")
        .join("governance")
        .join("resolutions");
    fs::create_dir_all(&res_dir).unwrap();
    fs::write(
        res_dir.join("2026-01-01-appointment.yaml"),
        "id: governance/resolutions/2026-01-01-appointment\n\
         entity: entity/company\n\
         date: \"2026-01-01\"\n\
         legal_basis: \"§ 48 Abs. 2 GmbHG\"\n\
         procedure: written-circular\n\
         decision_makers:\n\
         \x20 - people/team/member\n\
         items:\n\
         \x20 - number: 1\n\
         \x20   subject: Approve an employment agreement\n\
         \x20   outcome: approved\n\
         retention_years: 10\n",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("2")
        .assert()
        .success();
}

#[test]
fn cli_validates_employment_contract() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);

    let contracts_dir = dir
        .path()
        .join(".corpospec")
        .join("legal")
        .join("contracts")
        .join("agreements");
    fs::create_dir_all(&contracts_dir).unwrap();
    fs::write(
        contracts_dir.join("sample-employment.yaml"),
        "id: legal/contracts/agreements/sample-employment\n\
         type: employment\n\
         title: Example employment agreement\n\
         counterparty: people/team/member\n\
         status: active\n\
         effective_date: \"2026-01-01\"\n\
         governing_law: DE\n\
         contract_subtype: managing-director\n\
         compensation:\n\
         \x20 base_salary:\n\
         \x20   amount: 42000.0\n\
         \x20   currency: EUR\n\
         \x20   frequency: annual\n\
         \x20 variable:\n\
         \x20   type: profit_sharing\n\
         \x20   percentage: 5.0\n\
         \x20   cap_percentage: 15.0\n\
         \x20 benefits:\n\
         \x20   - type: transport\n\
         \x20     description: Local transit pass\n\
         \x20     tax_treatment: tax-free\n\
         working_hours_per_week: 32.0\n\
         leave_days_per_year: 25\n\
         probation_months: 3\n\
         social_insurance_status: exempt\n",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("2")
        .assert()
        .success();
}

// ---- Layer 7 CLI tests ----

#[test]
fn cli_layer7_runs_and_produces_insights() {
    let dir = TempDir::new().unwrap();
    create_repo_with_manifest(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("7")
        .assert()
        .success()
        .stdout(predicate::str::contains("Layer 7"));
}

#[test]
fn cli_layer7_insights_none_suppresses() {
    let dir = TempDir::new().unwrap();
    create_repo_with_manifest(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--insights")
        .arg("none")
        .assert()
        .success()
        .stdout(predicate::str::contains("Layer 7").not());
}

#[test]
fn cli_layer7_insights_suggestions_filters() {
    let dir = TempDir::new().unwrap();
    create_repo_with_manifest(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("7")
        .arg("--insights")
        .arg("suggestions")
        .assert()
        .success();
}

#[test]
fn cli_layer7_does_not_affect_exit_code() {
    let dir = TempDir::new().unwrap();
    create_repo_with_manifest(&dir);

    // Layer 7 insights should never cause non-zero exit
    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .assert()
        .success();
}

#[test]
fn cli_layer7_shows_insight_count_in_summary() {
    let dir = TempDir::new().unwrap();
    create_repo_with_manifest(&dir);

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("insights"));
}

#[test]
fn cli_layer7_reports_declared_pillar_without_directory() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);
    let data_root = dir.path().join(".corpospec");
    // The manifest can declare a pillar before its directory exists.
    fs::write(
        data_root.join("manifest.yaml"),
        "corpospec_version: '0.1.0'\ncompany_id: test\ncreated: '2026-01-01'\nschema_version: '0.1.0'\npillars:\n  - entity\n  - financials",
    )
    .unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("7")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "[financials] Pillar declared in manifest but directory does not exist.",
        ));
}

#[test]
fn cli_layer7_reports_declared_pillar_with_empty_directory() {
    let dir = TempDir::new().unwrap();
    create_valid_repo(&dir);
    let data_root = dir.path().join(".corpospec");
    fs::write(
        data_root.join("manifest.yaml"),
        "corpospec_version: '0.1.0'\ncompany_id: test\ncreated: '2026-01-01'\nschema_version: '0.1.0'\npillars:\n  - entity\n  - financials",
    )
    .unwrap();
    // Directory exists but contains zero YAML files.
    fs::create_dir_all(data_root.join("financials")).unwrap();

    cargo_bin_cmd!("corpospec-validate")
        .arg("validate")
        .arg(dir.path())
        .arg("--layer")
        .arg("7")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "[financials] Pillar declared in manifest but has no data files.",
        ));
}
