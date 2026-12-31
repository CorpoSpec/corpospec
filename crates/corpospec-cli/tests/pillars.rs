use assert_cmd::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

fn workspace_examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
fn fixtures() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(workspace_examples, PathBuf::from)
}

// Keep every current mutation test active when replaying the previous export.
// The manifest selects expectations, never the presence of the links under test.
fn replay_relations(scenario: fn(&Path, bool)) {
    scenario(&workspace_examples(), true);
    if let Some(root) = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT") {
        let root = PathBuf::from(root);
        let version = |company: &str| {
            let manifest: corpospec_types::manifest::Manifest = serde_yaml::from_slice(
                &fs::read(root.join(company).join("manifest.yaml")).unwrap(),
            )
            .unwrap();
            assert_eq!(manifest.corpospec_version, manifest.schema_version);
            manifest.corpospec_version.0
        };
        let release = version("acme");
        assert_eq!(version("creator-acme"), release);
        assert!(matches!(
            release.as_str(),
            "0.20.0" | "0.21.0" | env!("CARGO_PKG_VERSION")
        ));
        scenario(&root, release != "0.20.0");
    }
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
    assert!(body.contains("21 of 21") && body.contains("lines.quantity.unit"));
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

#[test]
fn link_requirements_count_every_source_once_and_preserve_direction() {
    let dir = sample();
    let run = |rules: &[&str], ok: bool| {
        let mut cmd = cli(&dir);
        for rule in rules {
            cmd.args(["--require-link", rule]);
        }
        let result = cmd.assert().code(if ok { 0 } else { 1 });
        let data: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
        assert_eq!(data["requirements_met"], ok);
        assert!(!data.to_string().contains("cedar-bend"));
        data["connections"].clone()
    };
    let g = run(
        &["stock-movement=location", "customer-return=trade-order"],
        true,
    );
    assert_eq!(g["all"]["records"], 78);
    assert_eq!(g["all"]["components"], 1);
    assert_eq!(g["without_entity"]["components"], 3);
    assert_eq!(g["without_directory"]["components"], 6);
    assert_eq!(g["without_directory"]["isolated"], 3);
    assert_eq!(g["types"]["entity"]["isolated_without_entity"], Value::Null);
    assert_eq!(g["requirements"][0]["source"], "customer-return");
    assert_eq!(g["requirements"][0]["qualifying"], 1);
    assert!(g["requirements"][0].get("selection").is_none());
    let specific = run(
        &[
            "trade-order.lines.offer=offer",
            "customer-return.order=trade-order",
        ],
        true,
    );
    assert_eq!(specific["requirements"][1]["qualifying"], 2);
    assert_eq!(specific["requirements"][1]["field"], "lines.offer");
    let wrong = run(&["trade-order.party=offer"], false);
    assert_eq!(wrong["requirements"][0]["qualifying"], 0);
    let backwards = run(&["trade-order=customer-return"], false);
    assert_eq!(backwards["requirements"][0]["qualifying"], 0);
    let mixed = run(
        &[
            "bank-transaction=invoice-issued",
            "customer-return=trade-order",
        ],
        false,
    );
    assert_eq!(mixed["requirements"][0]["qualifying"], 1);
    assert!(mixed["requirements"][0]["records"].as_u64().unwrap() > 1);
    assert_eq!(mixed["requirements"][1]["passed"], true);
    let absent = run(&["video=channel"], false);
    assert_eq!(absent["requirements"][0]["records"], 0);
}

#[test]
fn selected_observations_distinguish_missing_calculation_from_a_failed_link() {
    replay_relations(check_survey_selection);
}

fn check_survey_selection(root: &Path, linked: bool) {
    let dir = tempdir().unwrap();
    duplicate(&root.join("acme"), &dir.path().join(".corpospec"));
    // Two absent calculations and one explicit null must all remain visible as unknown.
    change(
        &dir,
        "metrics/observations/havel-druck-march.yaml",
        "dimensions:",
        "calculation: null\ndimensions:",
    );
    let direct = "metric-observation[calculation=survey_response_rate]=engagement-survey";
    let exact = "metric-observation[calculation=survey_response_rate].evidence=engagement-survey";
    let flags = ["--require-link", direct, "--require-link", exact];
    let (selected, total, status) = if linked { (1, 4, 0) } else { (0, 3, 1) };
    let out = cli(&dir).args(flags).assert().code(status);
    let data: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(data["validation_errors"], 0);
    assert_eq!(data["requirements_met"], linked);
    let rules = data["connections"]["requirements"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    for rule in rules {
        assert_eq!(rule["records"], selected);
        assert_eq!(rule["qualifying"], selected);
        assert_eq!(rule["passed"], linked);
        assert_eq!(
            rule["selection"],
            json!({"field":"calculation","value":"survey_response_rate","total":total,"unspecified":3})
        );
    }
    let html = dir.path().join("survey.html");
    let shown = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
        .args(["report", "pillars"])
        .arg(dir.path())
        .args(flags)
        .arg("--html")
        .arg(&html)
        .assert()
        .code(status);
    let text = String::from_utf8_lossy(&shown.get_output().stdout);
    let page = fs::read_to_string(html).unwrap();
    for view in [text.as_ref(), page.split("<script").next().unwrap()] {
        assert!(view.contains(
            "metric-observation[calculation=survey_response_rate].evidence → engagement-survey"
        ));
        assert!(view.contains(&format!(
            "{selected} selected from {total} records. 3 had no value for calculation."
        )));
        assert!(!view.contains("january-handoffs"));
    }

    // A valid but empty selection fails even when an unselected survey link exists.
    let none = cli(&dir)
        .args([
            "--require-link",
            "metric-observation[calculation=scrap_rate]=engagement-survey",
        ])
        .assert()
        .code(1);
    let data: Value = serde_json::from_slice(&none.get_output().stdout).unwrap();
    let rule = &data["connections"]["requirements"][0];
    assert_eq!(rule["records"], 0);
    assert_eq!(rule["qualifying"], 0);
    assert_eq!(rule["passed"], false);
    assert_eq!(rule["selection"]["unspecified"], 3);
}

#[test]
fn selected_links_require_all_matches_and_preserve_boolean_false() {
    let dir = sample();
    let mixed = cli(&dir)
        .args([
            "--require-link",
            "pricing-plan[publicly_listed=false].entity=entity",
            "--require-link",
            "bank-transaction[reconciliation_status=reconciled].reconciled_to=invoice-issued",
            "--require-link",
            "stock-movement[kind=ship].from=location",
            "--require-link",
            "stock-movement[kind=ship].to=location",
        ])
        .assert()
        .code(1);
    let data: Value = serde_json::from_slice(&mixed.get_output().stdout).unwrap();
    assert_eq!(data["validation_errors"], 0);
    assert_eq!(data["requirements_met"], false);
    let rules = &data["connections"]["requirements"];
    assert_eq!(rules[0]["records"], 2);
    assert_eq!(rules[0]["qualifying"], 1);
    assert_eq!(rules[0]["passed"], false);
    assert_eq!(rules[1]["selection"]["value"], "false");
    assert_eq!(rules[1]["passed"], true);
    // The destination may be absent on shipments even when the origin resolves.
    assert_eq!(rules[2]["selection"]["total"], 7);
    assert_eq!(rules[2]["selection"]["unspecified"], 0);
    assert_eq!(rules[2]["records"], 2);
    assert_eq!(rules[2]["qualifying"], 2);
    assert_eq!(rules[3]["qualifying"], 0);
    assert_eq!(rules[3]["passed"], false);
}

#[test]
fn link_rule_errors_keep_user_supplied_names_out_of_the_report() {
    let dir = sample();
    for rule in [
        "PRIVATE_VALUE=customer",
        "trade-order.lines.PRIVATE_VALUE=offer",
        "trade-order.lines[0].offer=offer",
        "trade-order.=offer",
        "role=PRIVATE_VALUE",
        "person",
        "manifest=entity",
        "company-model=role",
        "person=role=entity",
        "stock-movement[kind=ship.from=location",
        "stock-movement[kind=ship][kind=ship].from=location",
        "stock-movement[kind=PRIVATE_VALUE].from=location",
        "stock-movement[lot=PRIVATE_VALUE].from=location",
        "stock-movement[quantity.unit=piece].from=location",
        "pricing-plan[publicly_listed=0].entity=entity",
        "metric-observation[calculation=null]=engagement-survey",
    ] {
        let path = dir.path().join("invalid.html");
        let failure = cli(&dir)
            .args(["--require-link", rule, "--html"])
            .arg(&path)
            .assert()
            .failure();
        assert!(failure.get_output().stdout.is_empty());
        assert!(!String::from_utf8_lossy(&failure.get_output().stderr).contains("PRIVATE_VALUE"));
        assert!(!path.exists());
    }
    cli(&dir)
        .args([
            "--require-link",
            "person=role",
            "--require-link",
            "person=role",
        ])
        .assert()
        .failure();
    let selected = "stock-movement[kind=ship].from=location";
    cli(&dir)
        .args(["--require-link", selected, "--require-link", selected])
        .assert()
        .failure();
}

#[test]
fn unavailable_graph_cannot_confirm_a_requirement() {
    let dir = sample();
    fs::write(
        dir.path()
            .join(".corpospec/operations/returns/cedar-bend.yaml"),
        "not: a return\n",
    )
    .unwrap();
    let outcome = cli(&dir)
        .args(["--require-link", "stock-movement=location"])
        .assert()
        .code(1);
    let data: Value = serde_json::from_slice(&outcome.get_output().stdout).unwrap();
    assert_eq!(data["connections"], Value::Null);
    assert_eq!(data["requirements_met"], false);
}

#[test]
fn direct_and_selected_checks_cannot_overlook_a_misnamed_order() {
    let dir = tempdir().unwrap();
    let company = dir.path().join(".corpospec");
    duplicate(&fixtures().join("forge"), &company);
    let order = fs::read_to_string(company.join("market/orders/cedar-bend.yaml")).unwrap();
    let other = order.replace("market/orders/cedar-bend", "market/orders/other");
    fs::write(company.join("notes.yml"), "label: local").unwrap();
    let rule = "trade-order[side=sell].party=customer";
    cli(&dir).args(["--require-link", rule]).assert().success();
    for variant in [
        "market/orders/other.YaMl",
        "market/orders/other.yml",
        "Market/orders/other.yaml",
    ] {
        let path = company.join(variant);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &other).unwrap();
        for requirement in [rule, "trade-order=customer"] {
            let result = cli(&dir)
                .args(["--require-link", requirement])
                .assert()
                .failure();
            assert!(result.get_output().stdout.is_empty());
            assert!(!String::from_utf8_lossy(&result.get_output().stderr).contains(variant));
        }
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn broken_background_references_explain_a_hold_even_without_script() {
    let dir = tempdir().unwrap();
    duplicate(&fixtures().join("acme"), &dir.path().join(".corpospec"));
    change(
        &dir,
        "governance/decisions/0001-entity-formation.md",
        "supersedes: []",
        "supersedes: []\nrelated: [governance/decisions/0099-old-name]",
    );
    assert_eq!(check(&dir, true)["connections"]["broken"], 1);
    let path = dir.path().join("review.html");
    let outcome = cli(&dir)
        .args(["--require-link", "journal=coa", "--html"])
        .arg(&path)
        .assert()
        .code(1);
    let data: Value = serde_json::from_slice(&outcome.get_output().stdout).unwrap();
    assert_eq!(data["validation_errors"], 0);
    assert_eq!(data["connections"]["requirements"][0]["passed"], true);
    let page = fs::read_to_string(path).unwrap();
    let static_text = page.split("<script").next().unwrap();
    assert!(static_text.contains("Review required"));
    assert!(static_text.contains("1 broken reference blocks this review"));
    assert!(static_text.contains("journal → coa"));
    assert!(static_text.contains("5 of 5 source records"));
    assert!(!page.contains("0099-old-name"));
}

#[test]
fn explicit_registration_ownership_and_survey_evidence_cross_pillars() {
    replay_relations(check_registration_and_ownership);
}

fn check_registration_and_ownership(root: &Path, linked: bool) {
    let dir = tempdir().unwrap();
    duplicate(&root.join("acme"), &dir.path().join(".corpospec"));
    let scope = || {
        let mut cmd = cli(&dir);
        cmd.args([
            "--require-link",
            "jurisdiction-de.handelsregister.incorporation_filing=regulatory-filing",
            "--require-link",
            "consolidation.members.direct_ownership=ownership-link",
        ]);
        cmd
    };
    let observation = "metrics/observations/january-response.yaml";
    if !linked {
        // A filing, a stake and a survey already exist, but no explicit links.
        check(&dir, true);
        let out = scope().assert().code(1);
        let data: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
        let rules = data["connections"]["requirements"].as_array().unwrap();
        assert_eq!(rules.len(), 2);
        for rule in rules {
            assert_eq!(rule["records"], 1);
            assert_eq!(rule["qualifying"], 0);
            assert_eq!(rule["passed"], false);
        }
        let acme = root.join("acme");
        assert!(!acme.join(observation).try_exists().unwrap());
        assert!(
            !acme
                .join("metrics/definitions/survey-response.yaml")
                .try_exists()
                .unwrap()
        );
        return;
    }
    scope().assert().success();
    change(&dir, observation, "7895", "7894");
    let bad = check(&dir, false);
    assert!(bad["validation_errors"].as_u64().unwrap() > 0);
    change(&dir, observation, "7894", "7895");
    let filing = "entity/jurisdiction/de.yaml";
    change(
        &dir,
        filing,
        "legal/regulatory-filings/berlin-registration",
        "external:legal/regulatory-filings/berlin-registration",
    );
    Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
        .arg("validate")
        .arg(dir.path())
        .args(["--layer", "3"])
        .assert()
        .failure();
    change(&dir, filing, "external:", "");

    // Legacy records are still valid without a direct stake. A company
    // choosing this stricter link requirement must supply it on each member.
    change(
        &dir,
        "financials/consolidations/acme.yaml",
        "    direct_ownership: entity/ownership/eu-subsidiary\n",
        "",
    );
    check(&dir, true);
    scope().assert().code(1);
}

#[test]
fn april_and_october_cash_statements_name_each_stream_without_netting_discrepancies() {
    replay_relations(check_cash_statements);
}

fn check_cash_statements(root: &Path, linked: bool) {
    let dir = tempdir().unwrap();
    duplicate(&root.join("creator-acme"), &dir.path().join(".corpospec"));
    let out = cli(&dir)
        .args([
            "--require-link",
            "financial-model.revenue_breakdown.stream=revenue-stream",
        ])
        .assert()
        .code(if linked { 0 } else { 1 });
    let report: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let rule = &report["connections"]["requirements"][0];
    assert_eq!(report["validation_errors"], 0);
    assert_eq!(rule["records"], 2);
    assert_eq!(rule["qualifying"], if linked { 2 } else { 1 });
    assert_eq!(rule["passed"], linked);
    if !linked {
        check(&dir, true);
        return;
    }
    let source = "financials/model.yaml";
    change(&dir, source, "minor: 1200000", "minor: 1199999");
    change(&dir, source, "minor: 586275", "minor: 586276");
    let mismatch = check(&dir, false);
    assert!(mismatch["validation_errors"].as_u64().unwrap() > 0);
}
