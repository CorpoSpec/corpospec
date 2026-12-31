//! Exercise the actual projections and bundled templates against company data.
use super::{copy_dir_recursive, run_generate};
use crate::{
    config::build_config,
    loader::{load_company_data, metric_readings},
    testenv::examples_root,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn companies() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(examples_root, PathBuf::from)
}

fn pdf_available() -> bool {
    Command::new("typst").arg("--version").output().is_ok()
        && Command::new("pdftotext").arg("-v").output().is_ok()
}

fn render(root: &Path, company: &str, profile: &str, section: &str, period: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("metrics.pdf");
    let config = build_config(profile, Some(section), None, Some(period.into())).unwrap();
    run_generate(root, &pdf, None, None, true, &config, Some(company)).unwrap();
    let out = Command::new("pdftotext")
        .arg("-layout")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn measured_intervals_and_private_scopes_have_distinct_pdf_rows() {
    if !pdf_available() {
        return;
    }
    let root = companies();
    for (profile, section) in [
        ("monthly-update", "key-metrics"),
        ("founder-briefing", "metrics"),
    ] {
        let may = render(&root, "relay", profile, section, "2026-05");
        for marker in [
            "USD 12,000",
            "USD 1,710",
            "USD 9,690",
            "5%",
            "2026-05-01",
            "2026-05-31",
            "2026-06-03",
            "2 scoped",
            "recorded after",
        ] {
            assert!(may.contains(marker), "missing {marker} in {may}");
        }
        for private in [
            "No observations",
            "copper-yard",
            "reed-quay",
            "knowledge/meetings",
            "80 count",
            "40 count",
            "120 count",
        ] {
            assert!(!may.contains(private), "unexpected {private}");
        }
    }
    let june = render(&root, "relay", "monthly-update", "key-metrics", "2026-06");
    assert!(
        june.contains("Outside window") && !june.contains("1,710") && !june.contains("2026-05-31")
    );
    for (company, period, day, hidden) in [
        ("forge", "2026-05", "2026-05-25", "FF-0507"),
        ("creator-acme", "2026-10", "2026-10-31", "73,524"),
        ("roastery", "2026-09", "2026-09-22", "PB-0922"),
    ] {
        let text = render(&root, company, "monthly-update", "key-metrics", period);
        assert!(text.contains(day) && text.contains("1 scoped"), "{text}");
        assert!(!text.contains(hidden));
        if company == "forge" {
            assert!(text.contains("No reading on file"));
        }
        if company == "roastery" {
            assert!(text.find("2026-09-08").unwrap() < text.find("2026-09-15").unwrap());
            assert_eq!(text.matches("1 scoped").count(), 5);
        }
    }
    let private = render(&root, "relay", "data-room", "operating-records", "2026-05");
    assert!(private.contains("copper-yard") && private.contains("2026-06-03"));
}

#[test]
fn pdf_separates_snapshot_values_and_hides_non_public_measurements() {
    if !pdf_available() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path().join("relay");
    copy_dir_recursive(&companies().join("relay"), &company).unwrap();
    let metrics = company.join("metrics");
    let target = metrics.join("observations/may-host-payouts.yaml");
    let source = fs::read_to_string(&target).unwrap();
    let precise = source
        .replace("units: 9690, scale: 0", "units: -5, scale: 4")
        .replace("currency: USD", "currency: EUR");
    fs::write(&target, &precise).unwrap();
    fs::create_dir_all(metrics.join("snapshots")).unwrap();
    fs::write(
        metrics.join("snapshots/may.yaml"),
        "metric: metrics/definitions/host-payouts\ndate: 2026-05-31\nvalue: 789\n",
    )
    .unwrap();
    let report = || render(tmp.path(), "relay", "board-pack", "key-metrics", "2026-05");
    let may = report();
    assert!(
        may.contains("EUR -0.0005") && may.contains("789") && may.contains("Latest snapshots"),
        "{may}"
    );
    // An interval that only overlaps May must never appear as a May value.
    fs::write(&target, precise.replace("2026-05-01", "2026-04-30")).unwrap();
    assert!(!report().contains("-0.0005"));
    fs::write(target, precise).unwrap();
    let second = fs::read_to_string(company.join("entity/company.yaml"))
        .unwrap()
        .replace("entity/company", "entity/private-entity")
        .replace("Relay Market LLC", "Secondary Private Name");
    let branch = company.join("entity/company-private.yaml");
    fs::write(&branch, &second).unwrap();
    let masked = report();
    assert!(masked.contains("Relay Market LLC"));
    assert!(masked.contains("1 scoped") && masked.contains("2 scoped"));
    for hidden in [
        "-0.0005",
        "1,710",
        "Secondary Private Name",
        "private-entity",
        "copper-yard",
    ] {
        assert!(!masked.contains(hidden), "unexpected {hidden}");
    }
    // A manifest company_id match still wins over the generic entity/company.
    fs::write(
        branch,
        second
            .replace("entity/private-entity", "entity/relay")
            .replace("Secondary Private Name", "Explicit Primary LLC"),
    )
    .unwrap();
    let nominated = report();
    assert!(nominated.contains("Explicit Primary LLC") && !nominated.contains("Relay Market LLC"));
}

#[test]
fn public_projection_resolves_aliases_and_rejects_bad_evidence() {
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path().join("relay");
    copy_dir_recursive(&companies().join("relay"), &company).unwrap();
    let metrics = company.join("metrics");
    let target = metrics.join("observations/may-host-payouts.yaml");
    fs::rename(
        metrics.join("definitions/host-payouts.yaml"),
        metrics.join("definitions/alias.yaml"),
    )
    .unwrap();
    let source = fs::read_to_string(&target).unwrap().replace(
        "metrics/definitions/host-payouts",
        "metrics/definitions/alias",
    );
    let data = load_company_data(&company).unwrap();
    let report = || metric_readings(&company, &data.metrics, &data.entities, Some("2026-05"));
    fs::write(&target, &source).unwrap();
    let json = serde_json::to_string(&report().unwrap()).unwrap();
    assert!(json.contains("USD 9,690"));
    for hidden in [
        "entity/",
        "payouts",
        "knowledge/",
        "2026-06-03-settlement",
        "depot",
        "copper-yard",
        "metrics/",
    ] {
        assert!(!json.contains(hidden), "unexpected {hidden}");
    }
    for broken in [
        source.replace("2026-06-03\"", "2026-05-10\""),
        source.replace("unit: currency", "unit: count"),
        source.replace("currency: USD", "currency: 123"),
        source.replace(
            "knowledge/meetings/2026-06-03-settlement",
            "knowledge/meetings/missing",
        ),
    ] {
        fs::write(&target, broken).unwrap();
        assert!(report().is_err());
    }
    fs::write(&target, &source).unwrap();
    fs::write(
        metrics.join("observations/duplicate.yaml"),
        source
            .replace("observations/may-host-payouts", "observations/duplicate")
            .replace("definitions/alias", "definitions/host-payouts"),
    )
    .unwrap();
    assert!(report().is_err());
}

#[test]
fn a_revised_snapshot_discloses_both_dates_but_keeps_the_reason_private() {
    if !pdf_available() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let company = dir.path().join("creator");
    copy_dir_recursive(&companies().join("creator-acme"), &company).unwrap();
    let file = company.join("metrics/snapshots/pipelineco-october.yaml");
    let source = fs::read_to_string(&file).unwrap();
    fs::write(
        file,
        format!("{source}\nrestated_on: '2026-11-15'\nrestated_reason: purpose-canary\n"),
    )
    .unwrap();
    let text = render(
        dir.path(),
        "creator",
        "monthly-update",
        "key-metrics",
        "2026-10",
    );
    assert!(
        text.contains("2026-10-01") && text.contains("Revised 2026-11-15"),
        "{text}"
    );
    assert!(!text.contains("purpose-canary"));
}

#[test]
fn snapshots_alone_require_compatible_units_and_independent_measurements() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("company");
    let definitions = dir.join("metrics/definitions");
    fs::create_dir_all(&definitions).unwrap();
    fs::create_dir_all(dir.join("metrics/snapshots")).unwrap();
    for path in [
        "manifest.yaml",
        "entity/company.yaml",
        "metrics/definitions/first-pass-yield.yaml",
        "metrics/definitions/sleeves-dispatch.yaml",
    ] {
        let dst = dir.join(path);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(companies().join("forge").join(path), dst).unwrap();
    }
    // Both the filename and canonical metric ID must use the same definition.
    fs::write(
        definitions.join("billing.yaml"),
        "id: metrics/definitions/receipts\nname: Receipts\ndescription: Cash collected\nunit: currency\ndirection: up\nfrequency: monthly\n",
    ).unwrap();
    let company = load_company_data(&dir).unwrap();
    let file = dir.join("metrics/snapshots/may.yaml");
    let valid = r#"id: metrics/snapshots/may
period: "2026-05"
recorded_at: "2026-05-10"
values:
  - {metric: metrics/definitions/first-pass-yield, value: null, unit: percentage}
  - {metric: metrics/definitions/billing, value: 1234, unit: EUR}
  - {metric: metrics/definitions/sleeves-dispatch, value: 40, unit: confidential-label}
"#;
    fs::write(&file, valid).unwrap();
    let metrics = || metric_readings(&dir, &company.metrics, &company.entities, None);
    let appendix = || crate::loader::operating_records(&dir, None);
    let fresh = || {
        let snapshot = crate::inventory::Snapshot::load(&dir).unwrap();
        crate::freshness::review(&snapshot, "2026-05-11")
    };
    let latest = serde_json::to_value(metrics().unwrap().snapshots).unwrap();
    assert_eq!(latest["metrics/definitions/receipts"]["unit"], "EUR");
    assert_eq!(latest["metrics/definitions/receipts"]["value"], 1234.0);
    assert!(latest.get("metrics/definitions/first-pass-yield").is_none());
    assert!(!latest.to_string().contains("confidential-label"));
    let private = appendix().unwrap();
    assert_eq!(private["metric-snapshot"][0]["values"][1]["unit"], "EUR");
    assert_eq!(fresh().unwrap().summary.current_scopes, 2);
    if pdf_available() {
        let text = render(
            tmp.path(),
            "company",
            "monthly-update",
            "key-metrics",
            "2026-05",
        );
        assert!(
            text.contains("Receipts EUR monthly") && text.contains("1,234"),
            "{text}"
        );
        assert!(!text.contains("confidential-label"));
    }
    for bad in [
        valid.replace("unit: EUR", "unit: count"),
        valid.replace("value: null", "value: 9982"),
        "metric: metrics/definitions/first-pass-yield\ndate: '2026-05-10'\nvalue: 9982\n".into(),
    ] {
        fs::write(&file, bad).unwrap();
        assert!(metrics().is_err());
        assert!(appendix().is_err());
        assert!(fresh().is_err());
    }
}

#[test]
fn malformed_linked_measurements_do_not_disappear_from_coverage() {
    for (slug, target) in [
        ("publication", "creator/publications/incomplete"),
        (
            "impact-observation",
            "sustainability/observations/incomplete",
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::copy(
            companies().join("forge/manifest.yaml"),
            dir.join("manifest.yaml"),
        )
        .unwrap();
        let file = dir.join(format!("{target}.yaml"));
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("id: {target}\n")).unwrap();
        let snapshot = crate::inventory::Snapshot::load(dir).unwrap();
        assert_eq!(snapshot.inventory().roots[slug].invalid, 1);
        assert!(snapshot.checked_observation_dates().is_err());
        assert!(crate::freshness::review(&snapshot, "2026-05-11").is_err());
        assert!(crate::loader::operating_records(dir, None).is_err());
    }
}

#[test]
fn survey_measurements_cannot_bypass_the_floor_or_substitute_an_unchecked_snapshot() {
    check_survey_privacy(&examples_root());
    if let Some((export, true)) = exported_relations() {
        check_survey_privacy(&export);
    }
}

fn check_survey_privacy(root: &Path) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("company");
    for path in [
        "manifest.yaml",
        "entity/company.yaml",
        "people/engagement/january-handoffs.yaml",
        "metrics/definitions/survey-response.yaml",
        "metrics/observations/january-response.yaml",
    ] {
        let dst = dir.join(path);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(root.join("acme").join(path), dst).unwrap();
    }
    let mut company = load_company_data(&dir).unwrap();
    assert_eq!(company.entities.len(), 1);
    super::separate_operating_links(&mut company);
    assert!(company.metrics.is_empty());
    let public = metric_readings(&dir, &company.metrics, &company.entities, None).unwrap();
    assert!(!serde_json::to_string(&public).unwrap().contains("78.95"));
    let appendix = || crate::loader::operating_records(&dir, None);
    assert!(appendix().is_ok());
    let path = dir.join("people/engagement/january-handoffs.yaml");
    let survey = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        survey.replace("anonymity_floor: 5", "anonymity_floor: 31"),
    )
    .unwrap();
    assert!(appendix().is_err());
    fs::write(path, survey).unwrap();
    fs::remove_file(dir.join("metrics/observations/january-response.yaml")).unwrap();
    fs::create_dir_all(dir.join("metrics/snapshots")).unwrap();
    fs::write(
        dir.join("metrics/snapshots/claim.yaml"),
        "metric: metrics/definitions/survey-response\ndate: 2026-01-28\nvalue: 100\n",
    )
    .unwrap();
    assert!(appendix().is_err());
    let snapshot = crate::inventory::Snapshot::load(&dir).unwrap();
    let mut claims = vec![(
        "metrics/definitions/survey-response".to_string(),
        "2026-01-28".to_string(),
    )];
    assert!(snapshot.append_metric_coverage(&mut claims).is_err());
}

#[test]
fn registration_links_and_survey_rates_stay_in_the_private_operating_view() {
    check_operating_links(&examples_root(), true);
    if let Some((export, linked)) = exported_relations() {
        check_operating_links(&export, linked);
    }
}

// Keep current privacy checks active even when the export predates the links.
fn exported_relations() -> Option<(PathBuf, bool)> {
    let root = PathBuf::from(std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")?);
    let version = |company: &str| {
        let manifest = load_company_data(&root.join(company)).unwrap().manifest;
        assert_eq!(manifest.schema_version, manifest.corpospec_version);
        manifest.corpospec_version.0
    };
    let release = version("acme");
    assert_eq!(release, version("creator-acme"));
    assert!(matches!(
        release.as_str(),
        "0.20.0" | "0.21.0" | env!("CARGO_PKG_VERSION")
    ));
    Some((root, release != "0.20.0"))
}

fn check_operating_links(root: &Path, linked: bool) {
    let acme = root.join("acme");
    let mut data = load_company_data(&acme).unwrap();
    super::separate_operating_links(&mut data);
    let external = serde_json::to_string(&data).unwrap();
    for marker in [
        "incorporation_filing",
        "direct_ownership",
        "survey_response_rate",
        "metrics/definitions/survey-response",
    ] {
        assert!(
            !external.contains(marker),
            "{marker} reached a general template"
        );
    }
    let private = crate::loader::operating_records(&acme, Some("2026-01")).unwrap();
    if linked {
        let observation = &private["metric-observation"][0];
        assert_eq!(observation["value"]["units"], 7895);
        assert!(observation.get("evidence").is_none());
    } else {
        assert!(!private.contains_key("metric-observation"));
    }
    assert!(!private.contains_key("consolidation") && !private.contains_key("jurisdiction-de"));
    let register = crate::loader::operating_records(&acme, Some("2025-09")).unwrap();
    for kind in ["consolidation", "jurisdiction-de"] {
        assert_eq!(register.contains_key(kind), linked);
    }
    let creator = root.join("creator-acme");
    for (period, expected) in [("2026-04", linked), ("2026-10", true)] {
        let records = crate::loader::operating_records(&creator, Some(period)).unwrap();
        assert_eq!(records.contains_key("financial-model"), expected);
    }
    if !pdf_available() {
        return;
    }
    let links = render(root, "acme", "data-room", "operating-records", "2025-09");
    for marker in ["Incorporation filing", "Direct interest at inclusion"] {
        assert_eq!(links.contains(marker), linked, "{marker}");
    }
    if linked {
        assert!(links.contains("legal/regulatory-filings/berlin-registration"));
        assert!(links.contains("entity/ownership/eu-subsidiary"));
    }
    let summary = render(root, "acme", "data-room", "operating-records", "2026-01");
    assert_eq!(summary.contains("78.95%"), linked);
    assert!(
        !summary.contains("january-handoffs") && !summary.contains("Commercial and administration")
    );
    let general = render(root, "acme", "monthly-update", "key-metrics", "2026-01");
    assert!(!general.contains("78.95%") && !general.contains("Survey participation"));
    let april = render(
        root,
        "creator-acme",
        "data-room",
        "operating-records",
        "2026-04",
    );
    for marker in [
        "36750.00 USD",
        "12000.00 USD",
        "5862.75 USD",
        "2640.00 USD",
        "1017.25 USD",
    ] {
        assert_eq!(april.contains(marker), linked, "{marker}");
    }
}
