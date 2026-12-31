use super::*;
use crate::{config::build_config, generate::run_generate};
use std::{fs, process::Command};

fn examples() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(crate::testenv::examples_root, PathBuf::from)
}

#[test]
fn the_register_does_not_promote_a_shared_field_or_disclose_the_presence_of_a_secret() {
    let snapshot = Snapshot::load(&examples().join("acme")).unwrap();
    let report = Report::project(&snapshot, None, Some("incident"), false).unwrap();
    report.enforce().unwrap();
    assert_eq!(report.entries.len(), 1);
    let entry = &report.entries[0];
    let field = |k| entry.fields.iter().find(|f| f.path == k).unwrap();
    assert_eq!(field("corrective_actions.completed").records, Some(1));
    assert_eq!(field("corrective_actions.completed").samples, 2);
    assert_eq!(
        field("corrective_actions.completed").summary.as_deref(),
        Some("yes × 2")
    );
    assert_eq!(
        field("corrective_actions.description").treatment,
        Treatment::Presence
    );
    assert_eq!(field("corrective_actions.owner").records, None);
    assert_eq!(field("status").summary.as_deref(), Some("closed × 1"));
    assert!(report.text().contains("2 observations in 1 document\n"));
    let whole = Report::project(&snapshot, None, None, true).unwrap();
    let content = serde_json::to_string(&whole).unwrap();
    for marker in [
        "acme-corp",
        "api-degradation",
        "Workflow run creation slowed",
        "people/team/",
        "@acme",
        "https://",
    ] {
        assert!(!content.contains(marker), "Found {marker}");
    }
    for entry in whole.entries.iter().filter(|e| {
        matches!(
            e.schema.as_str(),
            "person" | "gdpr-subject-request" | "consent-record" | "payslip"
        )
    }) {
        assert_eq!(entry.withheld, entry.fields.len());
        assert!(
            entry
                .fields
                .iter()
                .all(|f| f.records.is_none() && f.summary.is_none())
        );
    }
    assert!(Report::project(&snapshot, None, Some("mystery"), false).is_err());
    assert!(Report::project(&snapshot, Some("other"), None, false).is_err());
    assert!(Report::project(&snapshot, Some("privacy"), Some("incident"), true).is_err());
}

#[test]
fn training_outcomes_and_individual_presence_stay_out_of_the_field_register() {
    let snapshot = Snapshot::load(&examples().join("fieldwork")).unwrap();
    let report = Report::project(&snapshot, None, Some("training-completion"), false).unwrap();
    assert_eq!(report.entries.len(), 1);
    let entry = &report.entries[0];
    assert_eq!(entry.records, 2);
    assert_eq!(entry.withheld, 11);
    assert!(
        entry
            .fields
            .iter()
            .all(|f| f.records.is_none() && f.summary.is_none())
    );
    let data = serde_json::to_string(&report).unwrap();
    for marker in ["people/team/", "evidence/", "plot-leaders", "2026-02-24"] {
        assert!(!data.contains(marker));
    }
}

#[test]
fn absence_never_counts_as_an_observation_and_selection_is_respected() {
    let snapshot = Snapshot::load(&examples().join("fieldwork")).unwrap();
    let report = Report::project(&snapshot, None, Some("whistleblower-report"), false).unwrap();
    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.records, 0);
    assert!(report.enforce().is_err());
    let selected = Report::project(&snapshot, Some("sustainability"), None, false).unwrap();
    assert!(
        selected
            .entries
            .iter()
            .all(|e| e.pillar == "sustainability" && e.records > 0)
    );
    selected.enforce().unwrap();
}

#[test]
fn even_an_unbundled_template_receives_only_the_minimized_input() {
    if Command::new("typst").arg("--version").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let template = temp.path().join("template");
    fs::create_dir(&template).unwrap();
    fs::write(
        template.join("main.typ"),
        r#"
#let v=json("data.json")
#assert.eq(v.keys().sorted(),("field_register","generated_at","manifest","report_config"))
#assert.eq(v.manifest.keys(),("corpospec_version",))
#let entries=v.field_register.entries
#let incident=entries.find(x=>x.schema=="incident")
#assert.eq(incident.fields.find(f=>f.path=="affected_customers").summary, "12")
#let person=entries.find(x=>x.schema=="person")
#assert(person.records>0)
#assert(person.fields.all(f=>f.records==none and f.summary==none))
#assert(not json.encode(v).contains("people/team/"))
[Restricted projection]
"#,
    )
    .unwrap();
    let config = build_config("data-room", Some("field-register"), None, None).unwrap();
    let out = temp.path().join("review.pdf");
    run_generate(
        &examples(),
        &out,
        Some(&template),
        None,
        true,
        &config,
        Some("acme"),
    )
    .unwrap();
    let sentinel = temp.path().join("existing.pdf");
    fs::write(&sentinel, b"keep").unwrap();
    assert!(
        run_generate(
            &examples(),
            &sentinel,
            Some(&template),
            None,
            true,
            &config,
            Some("acme")
        )
        .is_err()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        assert_eq!(fs::metadata(&out).unwrap().permissions().mode() & 0o077, 0);
        let link = temp.path().join("link.pdf");
        symlink(&sentinel, &link).unwrap();
        assert!(
            run_generate(
                &examples(),
                &link,
                Some(&template),
                None,
                true,
                &config,
                Some("acme")
            )
            .is_err()
        );
    }
    assert_eq!(fs::read(&sentinel).unwrap(), b"keep");
    // Library clients can bypass build_config, but cannot move the projection
    // to an investor profile or silently present all dates as one period.
    let mut invalid = config.clone();
    invalid.profile = crate::config::ReportProfile::MonthlyUpdate;
    assert!(
        run_generate(
            &examples(),
            &out,
            Some(&template),
            None,
            true,
            &invalid,
            Some("acme")
        )
        .is_err()
    );
    assert!(
        run_generate(
            &examples(),
            &out,
            Some(&template),
            None,
            true,
            &config.with_period("2026".to_owned()),
            Some("acme")
        )
        .is_err()
    );
}

#[test]
fn assembled_pdf_reaches_the_expected_type_and_summary_without_source_text() {
    if Command::new("typst").arg("--version").output().is_err()
        || Command::new("pdftotext").arg("-v").output().is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("register.pdf");
    let config = build_config("data-room", Some("field-register"), None, None).unwrap();
    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("template");
    run_generate(
        &examples(),
        &output,
        Some(&template),
        None,
        true,
        &config,
        Some("acme"),
    )
    .unwrap();
    let extracted = Command::new("pdftotext")
        .arg("-layout")
        .arg(&output)
        .arg("-")
        .output()
        .unwrap();
    assert!(extracted.status.success());
    let text = String::from_utf8(extracted.stdout)
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for label in [
        "Private field register",
        "incident 1 document",
        "corrective actions / completed yes × 2",
        "affected customers 12",
        "workforce-entry",
        "service-level-agreement",
        "invoice-issued",
        "subscription",
    ] {
        assert!(text.contains(label), "Missing {label}");
    }
    for marker in [
        "acme-corp",
        "api-degradation",
        "Workflow run creation slowed",
        "people/team/",
        "@acme",
        "https://",
    ] {
        assert!(!text.contains(marker), "Found {marker}");
    }
}

#[test]
fn neither_surface_exposes_invalid_private_data_or_silently_ignores_a_lookalike_file() {
    let config = build_config("data-room", Some("field-register"), None, None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");
    let people = root.join("people/team");
    fs::create_dir_all(&people).unwrap();
    fs::copy(
        examples().join("acme/manifest.yaml"),
        root.join("manifest.yaml"),
    )
    .unwrap();
    for suffix in ["yaml", "YAML", "yml"] {
        let record = people.join(format!("confidential-name.{suffix}"));
        fs::write(&record, "name: [confidential-data\n").unwrap();
        let err = Report::load(&root, None, None, false).unwrap_err();
        assert!(!format!("{err:#}").contains("confidential"));
        let pdf = dir.path().join("demo.pdf");
        let err =
            run_generate(dir.path(), &pdf, None, None, true, &config, Some("demo")).unwrap_err();
        assert!(!err.to_string().contains("confidential"));
        assert!(!pdf.exists());
        fs::remove_file(record).unwrap();
    }
}

#[test]
fn every_allowed_label_is_listed_even_for_siblings_of_references() {
    use std::collections::BTreeSet;
    // The catalog is trusted, checked-in JSON. Walk refs and sibling
    // constraints, including properties beside a referenced object.
    fn labels<'a>(
        root: &'a serde_json::Value,
        node: &'a serde_json::Value,
        path: &str,
        out: &mut BTreeSet<&'a str>,
        depth: usize,
    ) {
        assert!(depth < 80);
        if let Some(reference) = node["$ref"].as_str() {
            labels(
                root,
                root.pointer(reference.strip_prefix('#').unwrap()).unwrap(),
                path,
                out,
                depth + 1,
            );
        }
        for key in ["oneOf", "anyOf", "allOf", "prefixItems"] {
            if let Some(alternatives) = node[key].as_array() {
                for option in alternatives {
                    labels(root, option, path, out, depth + 1);
                }
            }
        }
        if let Some(items) = node.get("items") {
            labels(root, items, path, out, depth + 1);
        }
        if path.is_empty() {
            if let Some(value) = node["const"].as_str() {
                out.insert(value);
            }
            if let Some(items) = node["enum"].as_array() {
                out.extend(items.iter().filter_map(|v| v.as_str()));
            }
        } else {
            let (field, next) = path.split_once('.').unwrap_or((path, ""));
            if let Some(sub) = node["properties"].get(field) {
                labels(root, sub, next, out, depth + 1);
            }
        }
    }
    let catalog = crate::coverage::model_schemas();
    for (slug, rules) in policy::policy().unwrap() {
        for (path, rule) in rules {
            if rule.kind != Treatment::Choices {
                continue;
            }
            let mut allowed = BTreeSet::new();
            labels(&catalog[slug], &catalog[slug], path, &mut allowed, 0);
            assert_eq!(allowed, rule.literals.split(',').collect(), "{slug}.{path}");
        }
    }
}

#[test]
fn a_remote_posting_cannot_supply_an_address_but_a_postal_location_can() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("people/hiring/reqs");
    fs::create_dir_all(&target).unwrap();
    fs::copy(
        examples().join("acme/manifest.yaml"),
        dir.path().join("manifest.yaml"),
    )
    .unwrap();
    let name = "people/hiring/reqs/platform-operations.yaml";
    let source = fs::read_to_string(examples().join("acme").join(name)).unwrap();
    for (kind, city, expected) in [("remote", "[untrusted]", 0), ("address", "Anytown", 1)] {
        let text = source.replace("kind: remote", &format!("kind: {kind}\n    city: {city}"));
        fs::write(dir.path().join(name), text).unwrap();
        let data = Snapshot::load(dir.path()).unwrap();
        assert_eq!(data.inventory().invalid, 0);
        let slug = "job-requisition";
        assert_eq!(
            data.inventory().roots[slug].fields["posted_locations.city"],
            expected
        );
        // Raw source and signed comparison inputs remain untouched.
        let raw = data.records().find(|(path, _)| *path == name).unwrap().1;
        assert!(raw["posted_locations"][0]["city"].is_array() || kind == "address");
        let row = &data.evidence(slug)[0];
        assert_eq!(
            row["posted_locations"][0].get("city").is_some(),
            expected == 1
        );
        let register = Report::project(&data, None, Some(slug), false).unwrap();
        let fields = &register.entries[0].fields;
        assert_eq!(
            fields
                .iter()
                .find(|f| f.path == "posted_locations.city")
                .unwrap()
                .records,
            Some(expected)
        );
        assert_eq!(
            fields
                .iter()
                .find(|f| f.path == "posted_locations.kind")
                .unwrap()
                .summary,
            Some(format!("{kind} × 1"))
        );
        assert!(!register.text().contains(city));
    }
}
