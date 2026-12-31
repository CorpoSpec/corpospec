use assert_cmd::Command;
use serde_json::{Value, json};
use std::{fs, path::Path};
use tempfile::TempDir;

fn command(cmd: &str, dir: &Path) -> Command {
    let mut c = Command::cargo_bin("corpospec").unwrap();
    c.arg(cmd).arg("--corpospec-dir").arg(dir);
    c
}
fn example(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}
fn report(cmd: &mut Command) -> Value {
    let output = cmd.args(["--format", "json"]).assert().success();
    serde_json::from_slice(&output.get_output().stdout).unwrap()
}
fn fixture() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::copy(
        example("acme").join("manifest.yaml"),
        dir.path().join("manifest.yaml"),
    )
    .unwrap();
    dir
}
fn put(dir: &Path, id: &str, value: &Value) {
    let file = dir.join(format!("{id}.yaml"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, value.to_string()).unwrap();
}
fn statement(id: &str, start: &str, end: &str, revenue: f64) -> Value {
    json!({"id":id,"entity":"entity/acme-corp","currency":"GBP","period":{"type":"duration","start":start,"end":end},
           "income_statement":{"revenue":revenue,"cost_of_revenue":30,"operating_expenses":{"general_and_administrative":90},"net_income":revenue-120.0},
           "balance_sheet":{"assets":{"cash_and_equivalents":600,"total_assets":1000},"liabilities":{"total_liabilities":0},"equity":{"total_equity":1000}}})
}
#[test]
fn operating_cash_differs_from_earnings_and_quarterly_totals_are_monthly_rates() {
    for (company, cash, flow, rev) in [
        ("acme", 7300000., -355000., 475000.),
        ("fieldwork", 77000., 57000. / 3., 40000.),
        ("studio", 14000., -16000. / 3., 20800.),
        ("forge", 38000., 5174., 29520.),
        ("roastery", 25000., 5486., 26880.),
    ] {
        let dir = example(company);
        let simulation = report(command("simulate", &dir).args(["--horizon", "3"]));
        let runway = report(&mut command("runway", &dir));
        assert_eq!(simulation["currency"], "USD");
        assert_eq!(runway["currency"], "USD");
        assert_eq!(simulation["months"][0]["revenue"], rev);
        assert!(
            (simulation["months"][2]["cash_position"].as_f64().unwrap() - (cash + flow * 3.)).abs()
                < 0.001
        );
        assert!((runway["cash_in_3_months"].as_f64().unwrap() - (cash + flow * 3.)).abs() < 0.001);
        assert_eq!(
            runway["months_at_current_burn"],
            runway["months_with_trends"]
        );
        if flow < 0. {
            assert!(
                (runway["months_at_current_burn"].as_f64().unwrap() + cash / flow).abs() < 0.001
            );
        } else {
            assert_eq!(runway["runway_status"], "no_net_burn");
        }
    }
}
#[test]
fn net_burn_counts_revenue_once_and_break_even_is_not_profitable() {
    let dir = fixture();
    let root = dir.path();
    let id = "financials/model";
    put(root, id, &statement(id, "2024-01-01", "2024-01-31", 100.));
    let r = report(&mut command("runway", root));
    assert_eq!(r["cash_in_3_months"], 540.);
    assert_eq!(r["cash_in_6_months"], 480.);
    assert_eq!(r["cash_in_12_months"], 360.);
    assert_eq!(r["months_with_trends"], 30.);
    assert_eq!(r["currency"], "GBP");
    put(root, id, &statement(id, "2024-01-01", "2024-01-31", 120.));
    assert_eq!(
        report(&mut command("runway", root))["reaches_profitability"],
        false
    );
}
#[test]
fn incomplete_or_invalid_models_never_become_zero_income_or_cash() {
    let dir = fixture();
    let root = dir.path();
    let id = "financials/model";
    for (field, v) in [
        ("/balance_sheet/assets/cash_and_equivalents", Value::Null),
        ("/income_statement", Value::Null),
        ("/income_statement/revenue", json!(-1)),
        ("/period/end", json!("2024-02-31")),
        ("/currency", json!("dollars")),
        ("/period/end", json!("2023-01-31")),
    ] {
        let mut m = statement(id, "2024-01-01", "2024-01-31", 100.);
        *m.pointer_mut(field).unwrap() = v;
        put(root, id, &m);
        command("runway", root).assert().failure().stdout("");
    }
}
#[test]
fn bad_events_and_overlarge_horizons_fail_without_partial_reports() {
    let dir = fixture();
    let events = dir.path().join("events.yaml");
    for yaml in [
        "- {type: one_time_expense, amount: -1, month: 0}",
        "- {type: one_time_expense, amount: .nan, month: 0}",
        "- {type: hire, role: sales, month: 2, monthly_salary: 1}",
        "- {type: revenue_start, month: 0, monthly: 100, growth_rate: 1e308}",
        "- {type: capital_injection, month: 0, amount: 1, typo: bad}",
    ] {
        fs::write(&events, yaml).unwrap();
        command("simulate", &example("acme"))
            .args(["--horizon", "2", "--events-file"])
            .arg(&events)
            .assert()
            .failure()
            .stdout("");
    }
    command("simulate", &example("acme"))
        .args(["--horizon", "10001"])
        .assert()
        .failure()
        .stdout("");
}
#[test]
fn divergence_matches_dates_and_reports_no_comparison_explicitly() {
    let dir = fixture();
    let root = dir.path();
    let model = "financials/model";
    put(
        root,
        model,
        &statement(model, "2024-01-01", "2024-01-31", 100.),
    );
    let empty = report(&mut command("divergence", root));
    assert_eq!(empty["status"], "no_comparable_periods");
    for (id, m, r) in [
        ("financials/actuals/a", "03", 80.),
        ("financials/actuals/z", "01", 100.),
        ("financials/forecasts/start", "01", 100.),
        ("financials/forecasts/end", "03", 100.),
    ] {
        put(
            root,
            id,
            &statement(id, &format!("2024-{m}-01"), &format!("2024-{m}-31"), r),
        );
    }
    let out = report(&mut command("divergence", root));
    assert_eq!(out["periods"][0]["actual"], "financials/actuals/z");
    assert_eq!(out["periods"][1]["forecast"], "financials/forecasts/end");
    assert_eq!(
        out["periods"][1]["report"]["divergences"][0]["deviation_pct"],
        -20.
    );
    command("divergence", root)
        .assert()
        .success()
        .stdout(predicates::str::contains("-20.0%"));
    let id = "financials/forecasts/end";
    let mut mixed = statement(id, "2024-03-01", "2024-03-31", 100.);
    mixed["currency"] = json!("USD");
    put(root, id, &mixed);
    command("divergence", root).assert().failure().stdout("");
}
#[test]
fn dilution_safely_rejects_nonfinite_and_overflowing_terms() {
    for (amount, valuation) in [
        ("NaN", "1000"),
        ("inf", "1000"),
        ("1e39", "1"),
        ("1", "NaN"),
        ("1", "0"),
        ("-1", "1000"),
    ] {
        command("dilution", &example("acme"))
            .args([
                format!("--investment={amount}"),
                format!("--pre-money={valuation}"),
            ])
            .assert()
            .code(1)
            .stdout("");
    }
    let result = report(command("dilution", &example("acme")).args([
        "--investment",
        "100000",
        "--pre-money",
        "1000000",
        "--option-pool",
        "10",
    ]));
    assert!((result["option_pool_pct"].as_f64().unwrap() - 10.).abs() < 0.001);
    assert_eq!(result["currency"], "USD");
    assert!(result["additional_authorization_needed"].is_u64());
}
#[test]
fn missing_evidence_is_never_a_clean_bill_of_health() {
    let dir = fixture();
    let result = report(&mut command("consistency", dir.path()));
    assert_eq!(result["checks_run"], 0);
    assert_ne!(result["status"], "healthy");
    let compliance = report(command("compliance", dir.path()).args(["--framework", "gdpr"]));
    assert_eq!(compliance["scope"], "file_presence_only");
    command("compliance", &dir.path().join("absent"))
        .args(["--framework", "soc2"])
        .assert()
        .failure();
}

#[test]
fn forecast_zero_and_multiple_scenarios_do_not_hide_differences() {
    let dir = fixture();
    let root = dir.path();
    for (id, revenue) in [
        ("financials/actuals/april", 80.),
        ("financials/forecasts/base", 0.),
        ("financials/forecasts/other", 80.),
    ] {
        put(
            root,
            id,
            &statement(id, "2024-04-04", "2024-04-10", revenue),
        );
    }
    let out = report(&mut command("divergence", root));
    assert_eq!(out["status"], "compared");
    assert_eq!(out["periods"].as_array().unwrap().len(), 2);
    assert_eq!(out["total_divergences"], 1);
    assert!(out["periods"][0]["report"]["divergences"][0]["deviation_pct"].is_null());
    // An exact seven-day comparison is valid. Dividing by a calendar month would not be.
    command("runway", root).assert().failure();
    let id = "financials/actuals/april";
    put(root, id, &statement(id, "2024-04-04", "2024-04-10", -100.));
    command("divergence", root).assert().failure();
}

#[test]
fn counts_only_supported_consistency_checks_and_separates_share_classes() {
    let overissued = fixture();
    for class in ["common-a", "other"] {
        let id = format!("entity/equity/stock-classes/{class}");
        put(
            overissued.path(),
            &id,
            &json!({"id":id,"name":"Common","type":"common","status":"active","authorized_shares":10}),
        );
    }
    let id = "entity/equity/stakeholders/founder";
    put(
        overissued.path(),
        id,
        &json!({"id":id,"person":"people/team/founder","type":"founder","relationship_status":"active","stock_holdings":[{"stock_class":"entity/equity/stock-classes/common-a","quantity":11}],"options":[],"convertibles":[]}),
    );
    let out = report(&mut command("consistency", overissued.path()));
    let violations = out["violations"].as_array().unwrap();
    assert!(
        violations
            .iter()
            .any(|v| v["check"] == "equity_authorized_shares"
                && v["description"].as_str().unwrap().contains("common-a"))
    );
    let out = report(&mut command("consistency", &example("acme")));
    let violations = out["violations"].as_array().unwrap();
    assert!(
        !violations
            .iter()
            .any(|v| v["check"] == "headcount_payroll_match")
    );
    assert!(!violations.iter().any(|v| {
        v["description"]
            .as_str()
            .unwrap()
            .contains("metrics/definitions/arr'")
    }));
    let dir = fixture();
    let root = dir.path();
    for id in ["financials/model", "financials/actuals/one"] {
        let mut model = statement(id, "2024-01-01", "2024-01-31", 100.);
        if id.ends_with("one") {
            model["balance_sheet"]["equity"]["total_equity"] = json!(500.);
        }
        put(root, id, &model);
    }
    let out = report(&mut command("consistency", root));
    assert_eq!(out["checks_run"], 2);
    assert_eq!(out["errors"], 1);
    assert!(
        out["violations"][0]["description"]
            .as_str()
            .unwrap()
            .contains("actuals/one")
    );
}

#[test]
fn dilution_counts_direct_members_and_keeps_acme_register_historical() {
    let terms = ["--investment", "10", "--pre-money", "100"];
    let roster = report(command("dilution", &example("roastery")).args(terms));
    assert_eq!(roster["entity"], "entity/company");
    assert_eq!(roster["issued_shares"], 100);
    assert_eq!(roster["new_investor_shares"], 10);
    assert_eq!(roster["other_pct"], 0.);
    let check = report(&mut command("consistency", &example("roastery")));
    assert!(
        !check["skipped"]
            .as_array()
            .unwrap()
            .contains(&json!("share authorization"))
    );

    let acme = report(command("dilution", &example("acme")).args(terms));
    assert_eq!(acme["entity"], "entity/acme-corp");
    assert_eq!(acme["issued_shares"], 13_250_000);
    assert_eq!(acme["reserved_shares"], 2_142_858);
    assert_eq!(acme["existing_authorization_deficit"], 250_000);
    assert_eq!(acme["additional_authorization_needed"], 1_575_000);
    assert_eq!(acme["register_as_of"], "2025-09-18");
    assert_eq!(
        acme["overissued_classes"],
        json!(["entity/equity/stock-classes/common-a"])
    );
    command("dilution", &example("acme"))
        .args(terms)
        .args(["--entity", "entity/acme-eu-gmbh"])
        .assert()
        .failure();
}

#[test]
fn capitalization_aliases_use_the_canonical_party_class_and_issuer() {
    let dir = fixture();
    let root = dir.path();
    put(root, "entity/company", &json!({"id":"entity/bakery"}));
    put(root, "people/team/owner", &json!({"id":"people/team/lou"}));
    let class = "entity/equity/stock-classes/common";
    put(
        root,
        class,
        &json!({
            "id":"entity/equity/stock-classes/a","type":"common","name":"Units",
            "entity":"entity/company","status":"active","authorized_shares":10
        }),
    );
    let id = "entity/equity/stakeholders/owner";
    put(
        root,
        id,
        &json!({
            "id":id,"person":"people/team/lou","type":"founder","relationship_status":"active",
            "stock_holdings":[{"stock_class":class,"quantity":10}]
        }),
    );
    let id = "entity/shareholders/owner";
    put(
        root,
        id,
        &json!({
            "id":id,"party":"people/team/owner","entity":"entity/bakery","kind":"founder",
            "status":"active","holdings":[{"share_class":"entity/equity/stock-classes/a",
            "units":10,"voting_units":10,"vesting":false}],"onboarded_at":"2025-01-01",
            "fully_diluted_voting_pct":100,"fully_diluted_economic_pct":100,
            "board_representation":"none","confidentiality":"restricted"
        }),
    );
    let out = report(command("dilution", root).args([
        "--entity",
        "entity/company",
        "--investment",
        "10",
        "--pre-money",
        "100",
    ]));
    assert_eq!(out["entity"], "entity/bakery");
    assert_eq!(out["issued_shares"], 10);
    assert_eq!(report(&mut command("consistency", root))["errors"], 0);
}

#[test]
fn multiple_issuers_need_a_selection_and_separate_currencies() {
    let dir = fixture();
    for (issuer, units, currency) in [("east", 10, "EUR"), ("west", 11, "USD")] {
        let id = format!("entity/equity/stock-classes/{issuer}");
        let entity = format!("entity/{issuer}");
        put(
            dir.path(),
            &id,
            &json!({
                "id":id, "entity":entity, "type":"common", "status":"active", "name":"Units",
                "authorized_shares":10, "par_value":{"amount":1, "currency":currency}
            }),
        );
        let holder = format!("entity/shareholders/{issuer}");
        put(
            dir.path(),
            &holder,
            &json!({
                "id":holder, "entity":entity, "party":"people/team/founder", "kind":"founder",
                "status":"active", "holdings":[{"share_class":id,"units":units,"voting_units":units,"vesting":false}],
                "fully_diluted_voting_pct":100,"fully_diluted_economic_pct":100,
                "board_representation":"none","onboarded_at":"2025-01-01","confidentiality":"restricted"
            }),
        );
    }
    let terms = ["--investment", "10", "--pre-money", "100"];
    command("dilution", dir.path())
        .args(terms)
        .assert()
        .failure();
    let east = report(
        command("dilution", dir.path())
            .args(terms)
            .args(["--entity", "entity/east"]),
    );
    assert_eq!(east["issued_shares"], 10);
    assert_eq!(east["currency"], "EUR");
    let check = report(&mut command("consistency", dir.path()));
    assert_eq!(check["errors"], 1);
    assert!(
        check["violations"][0]["description"]
            .as_str()
            .unwrap()
            .contains("west")
    );
}

#[test]
fn missing_roster_and_operating_cash_are_labeled_and_growth_applies_next_month() {
    let dir = fixture();
    let root = dir.path();
    let id = "financials/model";
    put(root, id, &statement(id, "2024-01-01", "2024-01-31", 100.));
    let events = root.join("events.yaml");
    fs::write(&events,"- {type: hire, month: 0, role: operator, monthly_salary: 50}\n- {type: revenue_start, month: 0, monthly: 200, growth_rate: 0.1}\n").unwrap();
    let out = report(
        command("simulate", root)
            .args(["--horizon", "2", "--events-file"])
            .arg(&events),
    );
    assert_eq!(out["cash_basis"], "same_month_settlement");
    assert_eq!(out["headcount_source"], "unavailable");
    assert_eq!(out["months"][0]["additional_hires"], 1);
    assert!(out["months"][0]["headcount"].is_null());
    assert_eq!(out["months"][0]["cash_position"], 630.);
    assert_eq!(out["months"][1]["cash_position"], 680.);
}

#[cfg(unix)]
#[test]
fn compliance_ignores_empty_files_and_symlinks_with_a_literal_root() {
    let dir = fixture();
    let root = dir.path().join("[company]");
    fs::create_dir_all(root.join("product/security")).unwrap();
    fs::copy(dir.path().join("manifest.yaml"), root.join("manifest.yaml")).unwrap();
    let item = root.join("product/security/governance-policy.yaml");
    let score = || {
        report(command("compliance", &root).args(["--framework", "soc2"]))["controls_present"]
            .clone()
    };
    fs::write(&item, "").unwrap();
    assert_eq!(score(), 0);
    fs::write(&item, "active: true").unwrap();
    assert_eq!(score(), 1);
    std::os::unix::fs::symlink(&item, root.join("product/security/security-awareness.yaml"))
        .unwrap();
    assert_eq!(score(), 1);
}

#[test]
fn nested_collections_accept_same_scope_aliases_and_reject_duplicate_ids() {
    let dir = fixture();
    let root = dir.path();
    let data = statement("financials/actuals/april", "2024-04-01", "2024-04-30", 100.);
    put(root, "financials/actuals/2024/04", &data);
    assert_eq!(
        report(&mut command("runway", root))["source"],
        "financials/actuals/april"
    );
    put(root, "financials/actuals/other", &data);
    command("runway", root).assert().failure().stdout("");
    command("consistency", root).assert().failure().stdout("");
}

#[test]
fn acme_available_cash_and_extra_spending_match_the_projection_and_do_not_mutate_actuals() {
    let dir = example("acme");
    let actual = dir.join("financials/actuals/2026-03.yaml");
    let saved = fs::read(&actual).unwrap();
    for (basis, extra, opening, burn, months) in [
        ("total", "0", 7_300_000., 355_000., 20.56),
        ("operating", "0", 6_200_000., 355_000., 17.46),
        ("operating", "50000", 6_200_000., 405_000., 15.31),
    ] {
        let options = ["--cash-basis", basis, "--extra-burn", extra];
        let runway = report(command("runway", &dir).args(options));
        let simulation = report(
            command("simulate", &dir)
                .args(options)
                .args(["--horizon", "3"]),
        );
        for output in [&runway, &simulation] {
            assert_eq!(output["cash_scope"], basis);
            assert_eq!(output["opening_cash"], opening);
            assert_eq!(output["total_cash"], 7_300_000.);
            assert_eq!(output["operating_cash"], 6_200_000.);
            assert_eq!(output["restricted_cash"], 1_100_000.);
            assert_eq!(output["extra_burn"], burn - 355_000.);
            assert_eq!(output["monthly_net_burn"], burn);
            assert_eq!(output["cash_basis"], "operating_cash_flow");
        }
        let length = runway["months_at_current_burn"].as_f64().unwrap();
        assert_eq!((length * 100.).round() / 100., months);
        assert_eq!(runway["cash_in_3_months"], opening - 3. * burn);
        assert_eq!(
            runway["cash_in_3_months"],
            simulation["months"][2]["cash_position"]
        );
        assert_eq!(
            simulation["months"][0]["expenses"],
            1_030_000. + burn - 355_000.
        );
        assert_eq!(simulation["months"][0]["headcount"], 47);
    }
    let default = report(&mut command("runway", &dir));
    assert_eq!(default["cash_scope"], "total");
    assert_eq!(default["opening_cash"], 7_300_000.);
    command("runway", &dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("Includes restricted cash"));
    command("simulate", &dir)
        .args(["--cash-basis", "operating"])
        .assert()
        .success()
        .stdout(predicates::str::contains("Excludes restricted cash"));
    assert_eq!(fs::read(&actual).unwrap(), saved);
}

#[test]
fn operating_cash_requires_complete_reconciled_split_on_the_selected_statement() {
    let fixture = fixture();
    let dir = fixture.path();
    let model = "financials/model";
    let mut previous = statement(model, "2024-01-01", "2024-01-31", 100.);
    previous["custom"] = json!({"cash_split":{"operating":550,"restricted":50}});
    put(dir, model, &previous);
    let id = "financials/actuals/current";
    let mut newest = statement(id, "2024-02-01", "2024-02-29", 100.);
    put(dir, id, &newest);
    for cmd in ["runway", "simulate"] {
        command(cmd, dir)
            .args(["--cash-basis", "operating"])
            .assert()
            .failure()
            .stdout("");
        let output = report(&mut command(cmd, dir));
        assert!(output["restricted_cash"].is_null());
        for extra in ["NaN", "inf", "-0.01", "1e308"] {
            command(cmd, dir)
                .arg(format!("--extra-burn={extra}"))
                .assert()
                .failure()
                .stdout("");
        }
    }
    for bad in [
        json!({"operating":500}),
        json!({"operating":500,"restricted":99.99}),
        json!({"operating":500,"restricted":100.01}),
        json!({"operating":-10,"restricted":610}),
        json!({"operating":601,"restricted":-1}),
        json!({"operating":500,"restricted":"100"}),
        json!({"operating":500,"restricted":100,"extra":100}),
        json!([500, 100]),
        Value::Null,
    ] {
        newest["custom"] = json!({"cash_split":bad});
        put(dir, id, &newest);
        for cmd in ["runway", "simulate"] {
            command(cmd, dir)
                .args(["--cash-basis", "operating"])
                .assert()
                .failure()
                .stdout("");
        }
    }
    newest["custom"] = json!({"cash_split":{"operating":500,"restricted":100}});
    put(dir, id, &newest);
    let opts = ["--cash-basis", "operating", "--extra-burn", "15"];
    let result = report(command("runway", dir).args(opts));
    assert_eq!(result["cash_in_3_months"], 395.);
    let simulation = report(command("simulate", dir).args(opts));
    assert_eq!(simulation["months"][2]["cash_position"], 395.);
    assert_eq!(simulation["cash_basis"], "same_month_settlement");
}

#[test]
fn compromised_equity_record_cannot_support_a_round_or_consistency_check() {
    let dir = fixture();
    let tx = "entity/equity/transactions/2025-06-15-alex-chen";
    for id in [
        "entity/equity/stock-classes/common-a",
        "entity/equity/stakeholders/alex-chen",
        tx,
    ] {
        let target = dir.path().join(format!("{id}.yaml"));
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(example("acme").join(format!("{id}.yaml")), target).unwrap();
    }
    let terms = ["--investment", "10", "--pre-money", "100"];
    command("dilution", dir.path())
        .args(terms)
        .assert()
        .success();
    let file = dir.path().join(format!("{tx}.yaml"));
    let changed = fs::read_to_string(&file)
        .unwrap()
        .replace("CA-001", "CA-002");
    fs::write(file, changed).unwrap();
    command("dilution", dir.path())
        .args(terms)
        .assert()
        .failure();
    command("consistency", dir.path()).assert().failure();
}

#[test]
fn missing_party_in_an_existing_roster_is_not_a_second_owner() {
    let dir = fixture();
    for id in [
        "entity/equity/stock-classes/member-units",
        "entity/shareholders/nia-coveley",
    ] {
        let target = dir.path().join(format!("{id}.yaml"));
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(example("roastery").join(format!("{id}.yaml")), target).unwrap();
    }
    put(
        dir.path(),
        "people/team/other",
        &json!({"id":"people/team/other"}),
    );
    command("dilution", dir.path())
        .args(["--investment", "10", "--pre-money", "100"])
        .assert()
        .failure();
    command("consistency", dir.path()).assert().failure();
}

#[test]
fn treasury_shares_consume_their_class_authorization_but_do_not_dilute_holders() {
    let dir = fixture();
    for id in [
        "entity/equity/stock-classes/member-units",
        "entity/shareholders/nia-coveley",
    ] {
        let target = dir.path().join(format!("{id}.yaml"));
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(example("roastery").join(format!("{id}.yaml")), target).unwrap();
    }
    let id = "entity/shareholders/treasury";
    let class = "entity/equity/stock-classes/member-units";
    let mut treasury = json!({
        "id":id,"entity":"entity/company","party":"entity/company","kind":"treasury",
        "status":"active","holdings":[{"share_class":class,"units":15,"voting_units":0,"vesting":false}],
        "fully_diluted_voting_pct":0,"fully_diluted_economic_pct":0,"board_representation":"none",
        "onboarded_at":"2025-01-01","confidentiality":"restricted"
    });
    let terms = ["--investment", "10", "--pre-money", "100"];
    put(dir.path(), id, &treasury);
    let out = report(command("dilution", dir.path()).args(terms));
    assert_eq!(out["issued_shares"], 115);
    assert_eq!(out["outstanding_shares"], 100);
    assert_eq!(out["treasury_by_class"][class], 15);
    assert_eq!(out["treasury_shares"], 15);
    assert_eq!(out["new_investor_shares"], 10);
    assert_eq!(out["total_post_round_shares"], 110);
    assert_eq!(out["additional_authorization_needed"], 25);
    let review = report(&mut command("consistency", dir.path()));
    assert_eq!(review["errors"], 1);
    assert!(
        review["violations"][0]["description"]
            .as_str()
            .unwrap()
            .contains("15 in treasury")
    );

    treasury["party"] = json!("entity/other");
    put(dir.path(), id, &treasury);
    command("dilution", dir.path())
        .args(terms)
        .assert()
        .failure();
}

#[test]
fn consistency_scopes_contracts_and_distinguishes_payroll_records_from_a_comparison() {
    let before = report(command("consistency", &example("studio")).args(["--as-of", "2025-01-01"]));
    assert!(
        before["skipped"]
            .as_array()
            .unwrap()
            .contains(&json!("contract expiration"))
    );
    let active = report(command("consistency", &example("studio")).args(["--as-of", "2026-01-01"]));
    assert!(
        !active["skipped"]
            .as_array()
            .unwrap()
            .contains(&json!("contract expiration"))
    );
    let acme = report(&mut command("consistency", &example("acme")));
    assert!(acme["skipped"].to_string().contains("outside this review"));
    assert!(!acme.to_string().contains("no payroll records"));
}

#[test]
fn consistency_resolves_okr_files_without_snapshots_and_rejects_identity_conflicts() {
    let tmp = fixture();
    let dir = tmp.path();
    let metric = "metrics/definitions/mrr.yaml";
    let okr = "governance/strategy/okrs/2026-q1.yaml";
    for path in [metric, okr] {
        fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        fs::copy(example("acme").join(path), dir.join(path)).unwrap();
    }
    let missing = || {
        report(&mut command("consistency", dir))["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["check"] == "okr_metric_reference")
    };
    let file = dir.join(metric);
    let renamed = fs::read_to_string(&file).unwrap().replace(
        "id: metrics/definitions/mrr",
        "id: metrics/definitions/monthly",
    );
    fs::write(&file, &renamed).unwrap();
    assert!(!missing());
    fs::rename(&file, dir.join("metrics/definitions/other.yaml")).unwrap();
    assert!(missing());
    fs::write(&file, renamed).unwrap();
    command("consistency", dir).assert().failure().stdout("");
}

#[test]
fn restatements_change_availability_without_changing_the_closing_date() {
    let tmp = fixture();
    let root = tmp.path();
    let metric = "metrics/definitions/mrr.yaml";
    fs::create_dir_all(root.join("metrics/definitions")).unwrap();
    fs::copy(example("acme").join(metric), root.join(metric)).unwrap();
    let id = "metrics/snapshots/january";
    let mut batch = json!({"id":id,"recorded_at":"2026-01-01","period":"2026-01","restated_on":"2026-03-01","restated_reason":"private calculation","values":[{"metric":"metrics/definitions/mrr","value":12}]});
    put(root, id, &batch);
    let check = |day| report(command("consistency", root).args(["--as-of", day]));
    let before = check("2026-02-28");
    assert_eq!(before["warnings"], 1);
    assert!(!before.to_string().contains("private calculation"));
    assert_eq!(check("2026-03-01")["warnings"], 0);
    let second = "metrics/snapshots/second";
    batch["id"] = json!(second);
    batch["recorded_at"] = json!("2026-01-02");
    put(root, second, &batch);
    assert_eq!(check("2026-03-01")["warnings"], 0);
    batch["recorded_at"] = json!("2026-01-01");
    batch["restated_on"] = json!("2026-03-02");
    put(root, second, &batch);
    command("consistency", root).assert().failure().stdout("");
}

#[test]
fn unavailable_rows_still_identify_a_metric_and_individual_samples_cannot_carry_batch_dates() {
    let tmp = fixture();
    let dir = tmp.path();
    let metric = "metrics/definitions/mrr.yaml";
    fs::create_dir_all(dir.join("metrics/definitions")).unwrap();
    let source = fs::read_to_string(example("acme").join(metric)).unwrap();
    fs::write(
        dir.join(metric),
        source.replace(
            "id: metrics/definitions/mrr",
            "id: metrics/definitions/monthly",
        ),
    )
    .unwrap();
    let id = "metrics/snapshots/first";
    let mut batch = json!({"id":id,"recorded_at":"2026-01-31","period":"2026-01","values":[{"metric":"metrics/definitions/monthly","value":null}]});
    put(dir, id, &batch);
    assert_eq!(report(&mut command("consistency", dir))["warnings"], 1);
    batch["values"]
        .as_array_mut()
        .unwrap()
        .push(json!({"metric":"metrics/definitions/mrr","value":250}));
    for _ in 0..2 {
        put(dir, id, &batch);
        command("consistency", dir).assert().failure().stdout("");
        batch["values"].as_array_mut().unwrap().reverse();
    }
    let mut single = json!({"id":id,"date":"2026-01-31","as_of":null,"metric":"metrics/definitions/mrr","value":250});
    put(dir, id, &single);
    assert_eq!(report(&mut command("consistency", dir))["warnings"], 0);
    single["period"] = json!("2026-04");
    single["recorded_at"] = json!("2026-04-01");
    put(dir, id, &single);
    command("consistency", dir)
        .args(["--as-of", "2026-03-01"])
        .assert()
        .failure()
        .stdout("");
}
