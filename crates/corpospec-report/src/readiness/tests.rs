use super::*;
use serde_json::json;

type Fixture = Vec<(&'static str, &'static str, Value)>;

fn records() -> Fixture {
    vec![
        ("entity/co", "entity", json!({})),
        ("entity/partner", "entity", json!({})),
        (
            "people/team/a",
            "person",
            json!({"employer":"entity/co","status":"active","role":"people/roles/desk","start_date":"2025-01-01"}),
        ),
        ("people/roles/desk", "role", json!({})),
        (
            "operations/services/desk",
            "service-catalog-entry",
            json!({
                "status":"ga","owner":"people/team/a","entity":"entity/co","provisioned_on":"2025-02-01"
            }),
        ),
        (
            "operations/runbooks/open",
            "runbook",
            json!({
                "status":"approved","owner":"people/roles/desk","system":"operations/services/desk",
                "steps":[{"ordinal":1,"action":"Check","expected_observable":"Open"}],
                "last_drilled":"2026-03-01","next_drill_due":"2026-06-30","entity":"entity/co"
            }),
        ),
        (
            "knowledge/artefacts/guide",
            "knowledge-artefact",
            json!({
                "status":"published","owner":"people/team/a","references":["operations/runbooks/open"],"body_ref":"evidence/guide.md",
                "entity":"entity/co","created_at":"2026-03-02","last_reviewed":"2026-03-05","next_review_due":"2026-06-30"
            }),
        ),
    ]
}

fn review(f: &Fixture, when: &str) -> Report {
    selected(f, when, "knowledge/artefacts/guide")
}

fn selected(f: &Fixture, when: &str, from: &str) -> Report {
    let docs: Vec<_> = f
        .iter()
        .map(|(path, schema, v)| Doc { path, schema, v })
        .collect();
    let aliases = docs.iter().map(|d| (d.path, *d)).collect();
    review::inspect(&Catalog { docs, aliases }, date(when).unwrap(), Some(from)).unwrap()
}

#[test]
fn service_coverage_needs_an_applicable_runbook_or_plan() {
    let mut f = records();
    let check = |rows: &Fixture| selected(rows, "2026-03-30", "operations/services/desk").passed;
    assert!(check(&f));
    f.push((
        "operations/services/other",
        "service-catalog-entry",
        f[4].2.clone(),
    ));
    f[5].2["system"] = json!("operations/services/other");
    assert!(!check(&f));
    f.push(("operations/dr/backups","disaster-recovery-plan",json!({
        "entity":"entity/co","owner":"people/team/a","status":"approved",
        "failover_runbook":"operations/runbooks/open","effective_from":"2026-01-01",
        "next_review_due":"2027-01-01","tests":[{"conducted_on":"2026-03-01","outcome":"passed"}]
    })));
    f[4].2["dr_plan_ref"] = json!("operations/dr/backups");
    assert!(!check(&f));
    f[4].2["depends_on"] = json!(["operations/services/other"]);
    assert!(check(&f));
    f[7].2["decommission_on"] = json!("2026-03-29");
    assert!(!check(&f));
}

#[test]
fn assignments_and_contract_successors_do_not_revive_a_stale_primary_role() {
    let mut f = records();
    f.push(("people/contracts/desk","employment-contract",json!({
        "entity":"entity/co","person":"people/team/a","role":"people/roles/desk","start_date":"2025-01-01",
        "status":"superseded","signed_date":"2025-01-01","superseded_by":"people/contracts/new"
    })));
    f.push(("people/contracts/new","employment-contract",json!({
        "entity":"entity/co","person":"people/team/a","role":"people/roles/other","start_date":"2026-04-15","signed_date":"2026-04-15","status":"active"
    })));
    f.push(("people/roles/other", "role", json!({})));
    review(&f, "2026-04-14").enforce().unwrap();
    assert!(review(&f, "2026-04-15").enforce().is_err());
    f.push((
        "people/assignments/desk",
        "work-assignment",
        json!({
            "entity":"entity/co","person":"people/team/a","role":"people/roles/desk",
            "effective_from":"2026-04-15","effective_through":"2026-04-30"
        }),
    ));
    assert!(review(&f, "2026-04-30").passed);
    assert!(!review(&f, "2026-05-01").passed);
    f.push((
        "people/terminations/end",
        "termination",
        json!({"contract":"people/contracts/new","effective_date":"2026-04-25"}),
    ));
    assert!(review(&f, "2026-04-25").passed);
    assert!(!review(&f, "2026-04-26").passed);
    f.push(("people/contracts/return","employment-contract",json!({
        "entity":"entity/co","person":"people/team/a","role":"people/roles/desk","start_date":"2026-04-27","signed_date":"2026-04-25","status":"active"
    })));
    assert!(review(&f, "2026-04-27").passed);
}

#[test]
fn a_later_signature_cannot_cover_an_earlier_date_or_revive_the_directory_entry() {
    let mut f = records();
    f.push((
        "people/contracts/desk",
        "employment-contract",
        json!({
            "entity":"entity/co","person":"people/team/a","role":"people/roles/desk",
            "start_date":"2026-03-01","signed_date":"2026-04-15","status":"active"
        }),
    ));
    let early = review(&f, "2026-04-14");
    assert!(!early.passed);
    assert!(
        early
            .records
            .iter()
            .all(|r| matches!(r.owner, Owner::Unconfirmed))
    );
    assert!(review(&f, "2026-04-15").passed);
    f.push((
        "people/assignments/desk",
        "work-assignment",
        json!({"entity":"entity/co","person":"people/team/a","role":"people/roles/desk",
            "effective_from":"2026-03-01"}),
    ));
    assert!(!review(&f, "2026-04-14").passed);
    assert!(review(&f, "2026-04-15").passed);
    f[3].2["custom"] = json!({"employment_entity":"entity/partner"});
    let after = review(&f, "2026-04-15");
    assert!(!after.passed);
    // The person remains in service. The designated role belongs elsewhere.
    assert_eq!(
        after
            .records
            .iter()
            .filter(|r| matches!(r.owner, Owner::Unconfirmed))
            .count(),
        1
    );
}

#[test]
fn a_contributor_cannot_replace_the_owner_or_borrow_another_entity() {
    let mut f = records();
    f[6].2["contributors"] = json!(["people/team/b"]);
    f[6].2["owner"] = json!("people/team/b");
    f.push((
        "people/team/b",
        "person",
        json!({"employer":"entity/partner","status":"active","start_date":"2026-02-02"}),
    ));
    assert!(!review(&f, "2026-05-05").passed);
    f[7].2["employer"] = json!("entity/co");
    assert!(review(&f, "2026-05-05").passed);
    f[5].2["entity"] = json!("entity/partner");
    let r = review(&f, "2026-05-05");
    assert_eq!(r.records.len(), 1);
    assert_eq!(r.records[0].findings[0].code, "scope");
    assert!(!r.passed);
}

#[test]
fn article_and_drill_evidence_are_bounded_by_the_day_and_document_status() {
    let mut f = records();
    assert!(!review(&f, "2026-03-04").passed);
    assert!(review(&f, "2026-03-05").passed);
    for status in ["draft", "retired", "broken", "in_revision"] {
        f[5].2["status"] = json!(status);
        assert!(!review(&f, "2026-05-01").passed);
    }
    f[5].2["status"] = json!("approved");
    f[5].2["recent_executions"] = json!([
        {"executed_at":"2026-05-20","successful":true},
        {"executed_at":"2026-05-02","successful":false},
    ]);
    let r = review(&f, "2026-05-19");
    assert!(!r.passed);
    assert!(!r.text().contains("2026-05-20"));
    assert!(review(&f, "2026-05-20").passed);
    f.push(("knowledge/artefacts/new","knowledge-artefact",json!({
        "status":"published","created_at":"2026-06-01","supersedes":["knowledge/artefacts/guide"]
    })));
    assert!(review(&f, "2026-05-31").passed);
    assert!(!review(&f, "2026-06-01").passed);
}

#[test]
fn sdk_matches_the_standalone_example_and_empty_inputs_fail_closed() {
    let root = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    );
    let r = Report::review(
        &root,
        "forge",
        "2026-05-13",
        Some("operations/bcp/inspection-outage"),
    )
    .unwrap();
    r.enforce().unwrap();
    assert_eq!(r.records.len(), 5);
    assert_eq!(r.links.len(), 7);
    let r = Report::review(&root, "creator-acme", "2026-05-13", None).unwrap();
    assert!(r.enforce().is_err());
    assert!(r.text().contains("No current procedures"));
}
