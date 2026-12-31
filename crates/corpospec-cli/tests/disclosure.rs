//! Exercise the private review through real company checkouts and disposable mutations.
use assert_cmd::Command;
use corpospec_validate::yaml::Budget;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const INVENTORY: &str = "sustainability/emissions/2026-q1";
const REPORT: &str = "sustainability/disclosures/marsh-review";
const HOURS: &str = "metrics/observations/volunteer-hours-march";
const SHIFT: &str = "sustainability/observations/volunteer-hours-07";

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    )
}

fn copy(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for file in fs::read_dir(src).unwrap() {
        let file = file.unwrap();
        let target = dst.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            copy(&file.path(), &target);
        } else {
            fs::copy(file.path(), target).unwrap();
        }
    }
}

fn fieldwork() -> TempDir {
    let dir = tempdir().unwrap();
    copy(&examples().join("fieldwork"), dir.path());
    dir
}

fn read(root: &Path, id: &str) -> Value {
    Budget::default()
        .parse(&fs::read(root.join(format!("{id}.yaml"))).unwrap())
        .unwrap()
}

fn write(root: &Path, id: &str, doc: &Value) {
    fs::write(
        root.join(format!("{id}.yaml")),
        serde_json::to_string(doc).unwrap(),
    )
    .unwrap();
}

fn review(root: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "disclosure", "--as-of", day, "--corpospec-dir"])
        .arg(root);
    cmd
}

fn checked(cmd: &mut Command, passed: bool) -> Value {
    let result = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!passed));
    let report: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(report["passed"], passed, "{report}");
    report
}

#[test]
fn scoped_estimates_use_the_disclosed_inventory_and_keep_missing_distinct_from_zero() {
    for (name, day, total) in [
        ("fieldwork", "2026-04-07", "1.2"),
        ("forge", "2026-06-04", "6.71"),
        ("roastery", "2026-10-05", "3.6835"),
    ] {
        let report = checked(&mut review(&examples().join(name), day), true);
        let item = &report["disclosures"][0];
        assert_eq!(item["location_total"], total);
        assert!(item["market_total"].is_null());
        assert_eq!(item["assurance"]["level"], "none");
    }
}

#[test]
fn the_shift_sum_is_optional_and_cannot_use_an_april_ninth_record_two_days_early() {
    let dir = examples().join("fieldwork");
    let run = |day: &str| {
        checked(
            review(&dir, day).args(["--entity", "entity/company", "--sum-impact", HOURS]),
            day == "2026-04-09",
        )
    };
    let early = run("2026-04-07");
    assert!(early["impact"].is_null());
    assert!(!early.to_string().contains("288"));
    let report = run("2026-04-09");
    assert_eq!(report["impact"]["recorded"], "288");
    assert_eq!(report["impact"]["sum"], "288");
    assert_eq!(report["impact"]["unit"], "hours");
    assert_eq!(report["impact"]["parts"].as_array().unwrap().len(), 4);
    assert_eq!(report["disclosures"][0]["entity"], "entity/fieldwork");
    assert!(!report.to_string().contains("people/team/"));
    assert!(!report.to_string().contains("evidence/"));
}

fn invalid(root: &Path, day: &str, extra: &[&str]) {
    let output = review(root, day)
        .args(extra)
        .arg("--format=json")
        .assert()
        .failure();
    assert!(output.get_output().stdout.is_empty());
}

#[test]
fn same_owner_aliases_resolve_and_canonical_duplicates_wrong_owners_and_changed_dates_fail() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    let mut d = read(root, REPORT);
    let alternate = "sustainability/emissions/south";
    i["id"] = json!(alternate);
    i["entity"] = json!("entity/company");
    write(root, INVENTORY, &i);
    let report = checked(
        review(root, "2026-04-07").args(["--disclosure", REPORT]),
        true,
    );
    assert_eq!(report["disclosures"][0]["inventories"][0]["id"], alternate);
    d["emission_inventory_refs"] = json!([alternate, INVENTORY]);
    write(root, REPORT, &d);
    invalid(root, "2026-04-07", &[]);
    d["emission_inventory_refs"] = json!([INVENTORY]);
    write(root, REPORT, &d);
    for (field, wrong) in [
        ("entity", "entity/company-bell-reach"),
        ("reporting_period_start", "2025-12-31"),
        ("reporting_period_end", "2026-04-01"),
    ] {
        let mut bad = i.clone();
        bad[field] = json!(wrong);
        write(root, INVENTORY, &bad);
        invalid(root, "2026-04-07", &[]);
    }
    write(root, INVENTORY, &i);
    for (field, wrong) in [
        ("filed_at", "2026-04-06"),
        ("reporting_period_end", "2025-12-31"),
    ] {
        let mut bad = d.clone();
        bad[field] = json!(wrong);
        write(root, REPORT, &bad);
        invalid(root, "2026-04-07", &[]);
    }
}

#[test]
fn dual_methods_are_alternatives_and_a_recorded_zero_is_not_missing() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    let mut market = i["lines"][1].clone();
    market["scope2_method"] = json!("market_based");
    market["emission_factor_kg_co2e"] = json!(0);
    market["tco2e"] = json!(0);
    i["lines"].as_array_mut().unwrap().push(market);
    write(root, INVENTORY, &i);
    let result = checked(&mut review(root, "2026-04-07"), true);
    let item = &result["disclosures"][0];
    assert_eq!(item["totals"]["market"], "0");
    assert_eq!(item["location_total"], "1.2");
    assert_eq!(item["market_total"], "0.96");
    i["lines"][3]["activity_quantity"] = json!(799);
    write(root, INVENTORY, &i);
    let item = &checked(&mut review(root, "2026-04-07"), false)["disclosures"][0];
    assert!(item["market_total"].is_null());
    assert!(item["location_total"].is_null());
}

#[test]
fn overlapping_and_partial_periods_or_boundaries_do_not_support_a_combined_total() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    let mut second = i.clone();
    let b = "sustainability/emissions/march";
    second["id"] = json!(b);
    second["reporting_period_start"] = json!("2026-03-01");
    write(root, b, &second);
    let mut d = read(root, REPORT);
    d["emission_inventory_refs"] = json!([b, INVENTORY]);
    write(root, REPORT, &d);
    for (end, pass) in [
        ("2026-03-01", false),
        ("2026-02-27", false),
        ("2026-02-28", true),
    ] {
        i["reporting_period_end"] = json!(end);
        write(root, INVENTORY, &i);
        let item = &checked(&mut review(root, "2026-04-07"), pass)["disclosures"][0];
        assert_eq!(
            item["location_total"],
            if pass { json!("2.4") } else { Value::Null }
        );
    }
    // Swapping just one kWh between periods preserves the quarterly
    // quantity but breaks the paired location and market estimates.
    for (id, source, kwh) in [(INVENTORY, &mut i, 801), (b, &mut second, 799)] {
        let mut line = source["lines"][1].clone();
        line["scope2_method"] = json!("market_based");
        line["activity_quantity"] = json!(kwh);
        line["emission_factor_kg_co2e"] = json!(0);
        line["tco2e"] = json!(0);
        source["lines"].as_array_mut().unwrap().push(line);
        write(root, id, source);
        source["lines"].as_array_mut().unwrap().pop();
    }
    let item = &checked(&mut review(root, "2026-04-07"), false)["disclosures"][0];
    assert!(item["location_total"].is_null() && item["market_total"].is_null());
    write(root, INVENTORY, &i);
    second["organisational_boundary"] = json!("financial_control");
    write(root, b, &second);
    let item = &checked(&mut review(root, "2026-04-07"), false)["disclosures"][0];
    assert!(item["location_total"].is_null());
}

#[test]
fn creation_dates_and_assurance_metadata_are_separate_from_reported_amounts() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    i["created_at"] = json!("2026-04-08");
    write(root, INVENTORY, &i);
    let before = checked(&mut review(root, "2026-04-06"), false);
    assert!(before["disclosures"].as_array().unwrap().is_empty());
    let pending = checked(&mut review(root, "2026-04-07"), false);
    assert!(!pending.to_string().contains(INVENTORY));
    assert!(pending["disclosures"][0]["location_total"].is_null());
    let mut d = read(root, REPORT);
    d["filed_at"] = json!("2026-04-07");
    write(root, REPORT, &d);
    invalid(root, "2026-04-08", &[]);
    d["filed_at"] = json!("2026-04-12");
    d["status"] = json!("filed");
    d["assurance_level"] = json!("limited");
    write(root, REPORT, &d);
    let incomplete = checked(&mut review(root, "2026-04-08"), false);
    assert!(!incomplete.to_string().contains("2026-04-12"));
    assert_eq!(incomplete["disclosures"][0]["location_total"], "1.2");
    d["assurance_provider"] = json!("hidden-assurance-provider");
    d["assurance_opinion_ref"] = json!("evidence/hidden-opinion");
    write(root, REPORT, &d);
    let html = root.join("review.html");
    let r = checked(review(root, "2026-04-12").arg("--html").arg(&html), true);
    let page = fs::read_to_string(&html).unwrap();
    let data = page
        .split_once(r#"<script type="application/json" id="data">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(serde_json::from_str::<Value>(data).unwrap(), r);
    assert!(!page.contains("hidden-assurance-provider") && !page.contains("hidden-opinion"));
    assert_eq!(r["disclosures"][0]["filed"], "2026-04-12");
    review(root, "2026-04-12")
        .arg("--html")
        .arg(&html)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(html).unwrap(), page);
}

#[test]
fn shift_math_uses_scaled_quantities_and_rejects_mixed_boundaries_and_duplicate_periods() {
    let dir = fieldwork();
    let root = dir.path();
    let mut part = read(root, SHIFT);
    let run = |pass| {
        checked(
            review(root, "2026-04-09").args(["--sum-impact", HOURS]),
            pass,
        )
    };
    part["value"] = json!({"units":720,"scale":1,"unit":"hours"});
    write(root, SHIFT, &part);
    assert_eq!(run(true)["impact"]["sum"], "288");
    part["value"]["units"] = json!(719);
    write(root, SHIFT, &part);
    assert_eq!(run(false)["impact"]["sum"], "287.9");
    for (field, value) in [
        ("period_end", json!("2026-03-14")),
        ("boundary", json!("North bank")),
        ("method", json!("Include travel")),
        ("evidence", json!("evidence/shifts/2026-03-14")),
        ("value", json!({"units":72,"scale":0,"unit":"minutes"})),
    ] {
        let mut bad = part.clone();
        bad[field] = value;
        write(root, SHIFT, &bad);
        invalid(root, "2026-04-09", &["--sum-impact", HOURS]);
    }
}

#[test]
fn repeat_activity_needs_review_but_independent_purchases_can_have_equal_quantities() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    let mut second = i["lines"][0].clone();
    second["activity_quantity"] = json!(300.0);
    i["lines"].as_array_mut().unwrap().push(second);
    write(root, INVENTORY, &i);
    let flagged = checked(&mut review(root, "2026-04-07"), false);
    let sheet = &flagged["disclosures"][0];
    assert!(sheet["location_total"].is_null());
    assert!(sheet["inventories"][0]["totals"]["scope1"].is_null());
    assert_eq!(sheet["inventories"][0]["totals"]["scope3"], "0.24");
    assert!(sheet["findings"].to_string().contains("repeated"));

    i["lines"][3]["activity"] = json!("Fuel for the other field van");
    write(root, INVENTORY, &i);
    let accepted = checked(&mut review(root, "2026-04-07"), true);
    assert_eq!(accepted["disclosures"][0]["location_total"], "1.92");
    // Equal quantities in two different classifications need not be duplicates.
    let mut shipping = i["lines"][2].clone();
    shipping["scope3_category"] = json!("downstream_transport");
    i["lines"].as_array_mut().unwrap().push(shipping);
    write(root, INVENTORY, &i);
    let accepted = checked(&mut review(root, "2026-04-07"), true);
    assert_eq!(accepted["disclosures"][0]["location_total"], "2.16");
}

#[test]
fn filing_claims_need_dates_and_opinions_can_cite_an_opaque_document() {
    let dir = fieldwork();
    let root = dir.path();
    let mut d = read(root, REPORT);
    d["status"] = json!("filed");
    write(root, REPORT, &d);
    let sheet = &checked(&mut review(root, "2026-04-09"), false)["disclosures"][0];
    assert_eq!(sheet["location_total"], "1.2");
    assert!(sheet["findings"].to_string().contains("filing date"));
    d["status"] = json!("draft");
    d["filed_at"] = json!("2026-04-09");
    write(root, REPORT, &d);
    checked(&mut review(root, "2026-04-09"), false);
    d["status"] = json!("filed");
    d["assurance_level"] = json!("limited");
    d["assurance_provider"] = json!("Provider");
    d["assurance_opinion_ref"] = json!("evidence/..");
    write(root, REPORT, &d);
    invalid(root, "2026-04-09", &[]);
    d["assurance_opinion_ref"] = json!("evidence/opinion.pdf");
    write(root, REPORT, &d);
    let valid = checked(&mut review(root, "2026-04-09"), true);
    assert!(!valid.to_string().contains("opinion.pdf"));
}

#[test]
fn activity_and_impact_descriptions_need_visible_text_and_quantities_need_additive_units() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    for field in ["activity", "factor_source"] {
        i["lines"][0][field] = json!("\u{200b}\n\u{2800}");
        write(root, INVENTORY, &i);
        invalid(root, "2026-04-09", &[]);
        i["lines"][0][field] = json!("Field van\nFuel");
    }
    write(root, INVENTORY, &i);
    let shifts = [
        SHIFT,
        "sustainability/observations/volunteer-hours-14",
        "sustainability/observations/volunteer-hours-21",
        "sustainability/observations/volunteer-hours-28",
    ];
    let set = |unit: &str, description: &str| {
        for key in shifts {
            let mut s = read(root, key);
            s["value"]["unit"] = json!(unit);
            s["boundary"] = json!(description);
            s["evidence"] = json!(format!("evidence/{}.pdf", key));
            write(root, key, &s);
        }
        let mut m = read(root, HOURS);
        m["value"]["unit"] = json!(unit);
        write(root, HOURS, &m);
    };
    const DEFINITION: &str = "metrics/definitions/volunteer-hours";
    let mut def = read(root, DEFINITION);
    def["unit"] = json!("units");
    write(root, DEFINITION, &def);
    for (unit, scope) in [("hours", "\u{200b}"), ("%", "Field"), ("BPS", "Field")] {
        set(unit, scope);
        invalid(root, "2026-04-09", &["--sum-impact", HOURS]);
    }
    set("crew-hours", "Field\nShifts");
    let valid = checked(
        review(root, "2026-04-09").args(["--sum-impact", HOURS]),
        true,
    );
    assert_eq!(valid["impact"]["sum"], "288");
}

#[test]
fn invalid_calendar_days_unsupported_sources_and_unregistered_shadow_files_fail_closed() {
    let dir = fieldwork();
    let root = dir.path();
    invalid(root, "2026-02-29", &[]);
    invalid(root, "2026-4-7", &[]);
    invalid(root, "2026-04-07", &["--entity", "entity/no-one"]);
    invalid(root, "2026-04-07", &["--sum-impact", INVENTORY]);
    let other = checked(
        review(root, "2026-04-07").args(["--entity", "entity/company-bell-reach"]),
        false,
    );
    assert!(other["disclosures"].as_array().unwrap().is_empty());
    fs::write(
        root.join("sustainability/emissions/lost.yml"),
        "hidden: true",
    )
    .unwrap();
    invalid(root, "2026-04-07", &[]);
}

#[test]
fn the_validator_blocks_contradictory_evidence_without_requiring_a_report() {
    let dir = fieldwork();
    let root = dir.path();
    let mut i = read(root, INVENTORY);
    let mut d = read(root, REPORT);
    let rejects = |fragment: &str| {
        let output = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
            .args(["validate", "--format", "json", "--corpospec-dir"])
            .arg(root)
            .assert()
            .failure();
        let data: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        assert!(data.to_string().contains(fragment), "{data}");
    };
    i["entity"] = json!("entity/company-bell-reach");
    write(root, INVENTORY, &i);
    rejects("another entity");
    i["entity"] = json!("entity/fieldwork");
    i["id"] = json!("sustainability/emissions/shift");
    write(root, INVENTORY, &i);
    d["emission_inventory_refs"] = json!([INVENTORY, "sustainability/emissions/shift"]);
    write(root, REPORT, &d);
    rejects("including aliases");
    d["emission_inventory_refs"] = json!(["local/shadow"]);
    write(root, REPORT, &d);
    fs::create_dir_all(root.join("local")).unwrap();
    write(root, "local/shadow", &json!({"id":"local/shadow"}));
    rejects("unambiguous local record");
}
