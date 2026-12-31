//! Use only synthetic examples and isolated copies.
use super::{
    available, build_config, companies, copy_dir_recursive, expect, fs, render, run_generate,
};
use crate::{loader::load_company_data, testenv::missing_prerequisite};

#[test]
fn nested_registered_collections_follow_aliases_once_and_ignore_unregistered_files() {
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path().join("swim");
    copy_dir_recursive(&companies().join("swim"), &company).unwrap();
    let before = load_company_data(&company).unwrap();
    assert_eq!(before.privacy.consents.len(), 1);
    let src = company.join("privacy/consents/guardian-17.yaml");
    let nested = company.join("legal/gdpr/consent/2026/04/revoked.yaml");
    fs::create_dir_all(nested.parent().unwrap()).unwrap();
    fs::rename(&src, &nested).unwrap();
    let local = company.join("knowledge/local-copy.yaml");
    fs::create_dir_all(local.parent().unwrap()).unwrap();
    fs::copy(&nested, local).unwrap();
    let after = load_company_data(&company).unwrap();
    assert!(after.privacy.consents == before.privacy.consents);
    assert_eq!(
        after.knowledge.artefacts.len(),
        before.knowledge.artefacts.len()
    );
    fs::copy(&nested, &src).unwrap();
    let err = load_company_data(&company).unwrap_err().to_string();
    assert!(!err.contains("guardian-17") && !err.contains("revoked.yaml"));
    // Distinct IDs are still ambiguous if one is the other file's stem.
    let shadow = fs::read_to_string(&src).unwrap().replace(
        "id: privacy/consents/guardian-17",
        "id: privacy/consents/other",
    );
    fs::write(&src, shadow).unwrap();
    assert!(load_company_data(&company).is_err());
}

#[test]
fn nested_meetings_incidents_and_emissions_keep_their_coverage_and_period() {
    let root = companies().join("forge");
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(root.join("manifest.yaml"), tmp.path().join("manifest.yaml")).unwrap();
    for (directory, name) in [
        ("knowledge/meetings", "2026-03-26-release.yaml"),
        ("operations/incidents", "2026-05-07-reference-drift.yaml"),
        ("sustainability/emissions", "2026-05.yaml"),
    ] {
        let nested = tmp.path().join(directory).join("archive/2026");
        fs::create_dir_all(&nested).unwrap();
        fs::copy(root.join(directory).join(name), nested.join(name)).unwrap();
    }
    let all = load_company_data(tmp.path()).unwrap();
    assert_eq!(all.knowledge.meetings.len(), 1);
    assert_eq!(all.operations.incidents.len(), 1);
    assert_eq!(all.sustainability.emissions_inventories.len(), 1);
    let may = crate::loader::filter_by_period(all, "2026-05").unwrap();
    assert!(may.knowledge.meetings.is_empty());
    assert_eq!(may.operations.incidents.len(), 1);
    assert_eq!(may.sustainability.emissions_inventories.len(), 1);
}

#[test]
#[cfg(unix)]
fn nested_directory_and_record_links_cannot_be_followed() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path().join("swim");
    let origin = companies().join("swim");
    let alias = tmp.path().join("alias");
    symlink(&origin, &alias).unwrap();
    assert!(load_company_data(&alias.join(".")).is_err());
    fs::create_dir_all(company.join("privacy/consents")).unwrap();
    fs::copy(origin.join("manifest.yaml"), company.join("manifest.yaml")).unwrap();
    let nested = company.join("privacy/consents/2026");
    symlink(origin.join("privacy/consents"), &nested).unwrap();
    assert!(load_company_data(&company).is_err());
    fs::remove_file(nested).unwrap();
    symlink(
        origin.join("privacy/consents/guardian-17.yaml"),
        company.join("privacy/consents/alias.yaml"),
    )
    .unwrap();
    assert!(load_company_data(&company).is_err());
}

#[test]
fn pdf_shows_privacy_review_without_subject_identifiers() {
    if !available() {
        return missing_prerequisite("Typst and pdftotext");
    }
    let root = companies();
    let summary = render(&root, "swim", "founder-briefing", Some("privacy"), None);
    expect(
        &summary,
        &[
            "Optional progress photographs",
            "2026-05-10",
            "Art. 17 erasure",
            "Records across all states: 1",
            "Harbourfen Registers",
            "Retention Schedules",
        ],
        &[
            "erase-progress-copy",
            "private-progress",
            "erase-progress-confirmation",
            "guardian-17",
            "The guardian requested deletion",
        ],
    );
    let investor = render(&root, "swim", "monthly-update", None, None);
    expect(
        &investor,
        &[],
        &[
            "Optional progress photographs",
            "Standalone Consent Records",
            "erase-progress-copy",
        ],
    );
}

#[test]
fn cohort_table_can_render_without_definitions_and_does_not_import_later_offsets() {
    if !available() {
        return missing_prerequisite("Typst and pdftotext");
    }
    let root = companies();
    let briefing = render(&root, "acme", "founder-briefing", Some("metrics"), None);
    expect(
        &briefing,
        &["Cohort Retention", "Early Adopters", "80.2%", "51%"],
        &[],
    );
    let investor = render(&root, "acme", "monthly-update", None, None);
    expect(&investor, &[], &["Cohort Retention", "Early Adopters"]);
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path().join("new");
    fs::create_dir_all(company.join("metrics/cohorts/2025")).unwrap();
    fs::copy(
        root.join("acme/manifest.yaml"),
        company.join("manifest.yaml"),
    )
    .unwrap();
    let source = fs::read_to_string(root.join("acme/metrics/cohorts/early-adopters.yaml")).unwrap();
    let path = company.join("metrics/cohorts/2025/early.yaml");
    let sample = source.replace("product: product/overview\n", "");
    fs::write(&path, &sample).unwrap();
    let q3 = render(
        tmp.path(),
        "new",
        "founder-briefing",
        Some("metrics"),
        Some("2025-Q3"),
    );
    expect(
        &q3,
        &["Cohort Retention", "100%"],
        &["80.2%", "51%", "Metric Definitions"],
    );
    let older = render(
        tmp.path(),
        "new",
        "founder-briefing",
        Some("metrics"),
        Some("2025-Q2"),
    );
    expect(&older, &[], &["Cohort Retention"]);
    let cfg = build_config("founder-briefing", Some("metrics"), None, None).unwrap();
    let pdf = tmp.path().join("invalid.pdf");
    for broken in [
        sample.replace("0.802", "0.99"),
        sample.replace("period_offset: 1", "period_offset: 0"),
        source, // Missing local product.
    ] {
        fs::write(&path, broken).unwrap();
        assert!(run_generate(tmp.path(), &pdf, None, None, true, &cfg, Some("new")).is_err());
        assert!(!pdf.exists());
    }
}

#[test]
fn template_input_excludes_subject_details_and_unused_equity_even_in_private_profiles() {
    if !available() {
        return missing_prerequisite("Typst and pdftotext");
    }
    let tmp = tempfile::tempdir().unwrap();
    let templates = tmp.path().join("templates");
    fs::create_dir(&templates).unwrap();
    // Assert against the exact temporary data file consumed by a custom
    // template. Omission from the visible pages alone would not suffice.
    fs::write(
        templates.join("main.typ"),
        r#"
#let info = json("data.json")
#let all = json.encode(info)
#let sections = info.report_config.sections
#assert("transactions" not in info.equity)
#assert(not all.contains("entity/equity/transactions/"))
#assert(not all.contains("erase-progress-copy"))
#assert(not all.contains("erase-progress-confirmation"))
#assert(not all.contains("registrar confirmed removal"))
#assert(not all.contains("subject_pseudonym"))
#assert(not all.contains("subject_ref"))
#assert(not all.contains("privacy/dpia/private-progress"))
#assert(not all.contains("A local copy remains available"))
#if info.manifest.company_id == "acme-corp" {
  assert(("share_registers" in info.equity) == ("cap-table" in sections))
  assert(("cohorts" in info) == ("metrics" in sections))
  if "cap-table" in sections {
    let entry = info.equity.share_registers.first().entries.first()
    assert("acquired_via" not in entry and "serial_numbers" not in entry)
    assert(entry.quantity > 0)
  }
} else {
  assert(("privacy" in info) == ("privacy" in sections))
  if "privacy" in sections {
    let view = info.privacy
    assert(view.consent_count == 1 and "consents" not in view)
    assert(view.dpias.first().risks == 2)
    assert(view.subject_requests.first().responded_on == "2026-04-10")
    assert(not json.encode(view).contains("privacy/"))
    assert(not json.encode(view).contains("commercial/customers/"))
  }
}
Restricted fields checked.
"#,
    )
    .unwrap();
    let root = companies();
    for company in ["acme", "swim"] {
        let typed = load_company_data(&root.join(company)).unwrap();
        if company == "swim" {
            assert_eq!(typed.privacy.consents.len(), 1);
            assert!(typed.privacy.subject_requests[0].outcome.is_some());
        } else {
            assert_eq!(typed.equity.transactions.len(), 2);
        }
        for (profile, sections) in [
            ("founder-briefing", None),
            ("founder-briefing", Some("people")),
            ("board-pack", None),
            ("monthly-update", None),
            ("data-room", None),
            ("data-room", Some("privacy")),
        ] {
            let config = build_config(profile, sections, None, None).unwrap();
            run_generate(
                &root,
                &tmp.path().join("inspection.pdf"),
                Some(&templates),
                None,
                true,
                &config,
                Some(company),
            )
            .unwrap();
        }
    }
}
