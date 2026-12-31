use super::*;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};

const ENTRY: &str = "people/hiring/entries/platform-operations";
const DIRECT: &str = "people/hiring/entries/berlin-pilot";
const REQ: &str = "people/hiring/reqs/platform-operations";
const CONTRACT: &str = "people/contracts/platform-operations";
const ASSIGN: &str = "people/assignments/platform-operations";
const PLAN: &str = "people/onboarding/platform-operations";
const US: &str = "entity/acme-corp";
const EU: &str = "entity/acme-eu-gmbh";
const PAYSLIP: &str = "people/payroll/payslips/2026-03-platform";
const STATEMENT: &str = "evidence/payroll/2026-03-platform.pdf";

#[derive(Clone)]
struct Data(BTreeMap<String, Value>);

impl Data {
    fn acme() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
        let files = [
            ENTRY,
            DIRECT,
            REQ,
            CONTRACT,
            ASSIGN,
            PLAN,
            PAYSLIP,
            "people/contracts/berlin-pilot",
            "people/assignments/berlin-pilot",
            "people/onboarding/berlin-pilot",
            "people/terminations/berlin-pilot",
            "entity/company",
            "entity/company-eu-gmbh",
            "people/roles/devops-engineer",
            "people/roles/solutions-engineer",
            "people/team/lisa-park",
            "people/team/taylor-brooks",
            "people/team/devon-hayes",
            "people/team/jordan-lee",
            "people/team/lena-voss",
            "people/team/maria-rodriguez",
            "people/team/alex-chen",
            "people/team/niko-stein",
        ];
        Self(
            files
                .into_iter()
                .map(|name| {
                    let path = format!("{name}.yaml");
                    let doc = serde_yaml::from_str(&fs::read_to_string(root.join(&path)).unwrap())
                        .unwrap();
                    (path, doc)
                })
                .collect(),
        )
    }

    fn set(&mut self, doc: &str, pointer: &str, value: Value) {
        let key = format!("{doc}.yaml");
        *self.0.get_mut(&key).unwrap().pointer_mut(pointer).unwrap() = value;
    }

    fn records(&self) -> Vec<Record<'_>> {
        self.0
            .iter()
            .map(|(path, value)| Record {
                path,
                value,
                slug: schemas::schema_for_path(path).unwrap(),
            })
            .collect()
    }

    fn on(&self, day: &str, employer: Option<&str>) -> Report {
        review(self.0.iter().map(|(p, v)| (p.as_str(), v)), day, employer).unwrap()
    }

    fn reject(&self, message: &str) {
        let rows = self.records();
        let mut errors = Vec::new();
        validate(&rows, &mut errors);
        assert!(
            errors.iter().any(|e| e.contains(message)),
            "{message}: {errors:?}"
        );
        assert!(
            review(
                self.0.iter().map(|(p, v)| (p.as_str(), v)),
                "2026-01-01",
                None
            )
            .is_err()
        );
    }
}

#[test]
fn active_scope_and_mandatory_tasks_use_inclusive_calendar_days() {
    let data = Data::acme();
    let before = data.on("2026-01-07", None);
    assert!(!before.passed && before.entries.is_empty());
    let scheduled = data.on("2026-01-08", None);
    assert_eq!(scheduled.entries[0].state, Readiness::Scheduled);
    assert!(!scheduled.passed);
    let dates = [
        ("2026-01-15", 1, Readiness::Pending, Timing::Upcoming, 0),
        ("2026-01-25", 2, Readiness::Due, Timing::Due, 0),
        ("2026-01-26", 2, Readiness::Overdue, Timing::Overdue, 1),
        (
            "2026-01-27",
            3,
            Readiness::Pending,
            Timing::CompletedLate,
            2,
        ),
        ("2026-02-13", 4, Readiness::Ready, Timing::CompletedLate, 2),
    ];
    for (day, n, state, timing, late) in dates {
        let result = data.on(day, Some("entity/company"));
        let row = &result.entries[0];
        assert_eq!(row.entity, US);
        assert_eq!((row.state, row.completed, row.tasks.len()), (state, n, 4));
        let restore = &row.tasks[2];
        assert_eq!((restore.timing, restore.days_late), (timing, late));
        assert_eq!(restore.completed_on.is_some(), n >= 3);
        assert_eq!(result.passed, n == 4);
    }
    let full = data.on("2026-04-06", None);
    assert_eq!((full.active, full.ready), (2, 1));
    assert!(!full.passed);
    assert!(data.on("2026-04-06", Some(US)).passed);
    let berlin = data.on("2026-09-30", Some(EU));
    assert!(berlin.passed);
    assert_eq!(berlin.entries[0].tasks.len(), 2); // Optional introductions never block.
    assert_eq!(berlin.entries[0].requisition, None);
    let ended = data.on("2026-10-01", Some(EU));
    assert!(!ended.passed);
    assert_eq!(ended.entries[0].state, Readiness::Ended);
    assert!(data.on("2026-10-01", None).passed);
}

#[test]
fn signed_handoffs_respect_start_end_and_successor_dates_without_double_counting() {
    let mut data = Data::acme();
    let renewal = "people/contracts/replacement";
    let mut next = data.0[&format!("{CONTRACT}.yaml")].clone();
    next["id"] = json!(renewal);
    next["signed_date"] = json!("2026-06-14");
    next["start_date"] = json!("2026-07-01");
    next["status"] = json!("signed");
    next.as_object_mut().unwrap().remove("probation_end");
    data.0.insert(format!("{renewal}.yaml"), next);
    let original = data.0.get_mut(&format!("{CONTRACT}.yaml")).unwrap();
    original["status"] = json!("superseded");
    original["superseded_by"] = json!(renewal);
    let on = |day| {
        review_with_contracts(
            data.0.iter().map(|(p, v)| (p.as_str(), v)),
            day,
            Some("entity/company"),
        )
        .unwrap()
    };
    assert!(on("2026-01-07").1.signed.is_empty());
    assert_eq!(on("2026-01-08").1.signed, [CONTRACT]);
    assert_eq!(on("2026-06-13").1.signed, [CONTRACT]);
    let (scheduled, signed) = on("2026-06-14");
    assert_eq!(signed.signed, [CONTRACT, renewal]);
    assert_eq!(scheduled.unlinked_contracts, 0);
    let (after, signed) = on("2026-07-01");
    assert_eq!(signed.signed, [renewal]);
    assert!(signed.unconfirmed_ends.is_empty());
    assert_eq!(after.unlinked_contracts, 1);
    assert_eq!(after.entries[0].state, Readiness::Ended);
}

#[test]
fn a_paid_statement_does_not_close_a_hire_or_missing_task() {
    let mut data = Data::acme();
    assert!(data.0.contains_key(&format!("{PAYSLIP}.yaml")));
    data.set(ENTRY, "/tasks", json!([]));
    let report = data.on("2026-04-10", None);
    assert!(!report.passed);
    assert_eq!((report.ready, report.overdue), (1, 4));
    data.0.remove(&format!("{ENTRY}.yaml"));
    let report = data.on("2026-04-10", None);
    assert_eq!(
        (
            report.ready,
            report.unlinked_contracts,
            report.unmatched_seats
        ),
        (1, 1, 1)
    );
    assert!(!report.passed);
    assert!(data.on("2026-04-10", Some(EU)).passed);
}

#[test]
fn contradictory_dates_roles_payroll_links_and_hidden_task_names_are_rejected() {
    let data = Data::acme();
    for (name, path, value, reason) in [
        (ENTRY, "/seat", json!(2), "headcount"),
        (ENTRY, "/pii_class", json!("none"), "personal data"),
        (ENTRY, "/route", json!("direct"), "direct appointment"),
        (DIRECT, "/seat", json!(2), "direct appointment"),
        (ENTRY, "/approved_on", json!("2026-01-09"), "by signature"),
        (
            ENTRY,
            "/approved_by",
            json!("people/team/jordan-lee"),
            "service on",
        ),
        (ENTRY, "/funding_ref", json!(PAYSLIP), "funding evidence"),
        (ENTRY, "/funding_ref", json!(STATEMENT), "funding evidence"),
        (REQ, "/state", json!("draft"), "requisition window"),
        (REQ, "/closed_at", json!("2026-01-07"), "requisition window"),
        (REQ, "/opened_at", json!("2026-01-09"), "requisition window"),
        (REQ, "/entity", json!(EU), "employing entity"),
        (
            REQ,
            "/role",
            json!("people/roles/solutions-engineer"),
            "employing entity",
        ),
        (CONTRACT, "/status", json!("draft"), "signed contract"),
        (CONTRACT, "/signed_documents", json!([]), "signed contract"),
        (
            CONTRACT,
            "/signed_documents",
            json!([STATEMENT]),
            "signed contract",
        ),
        (
            CONTRACT,
            "/signed_documents",
            json!([PAYSLIP]),
            "signed contract",
        ),
        (
            ASSIGN,
            "/person",
            json!("people/team/niko-stein"),
            "employer, person",
        ),
        (
            ASSIGN,
            "/role",
            json!("people/roles/solutions-engineer"),
            "employer, person",
        ),
        (
            ASSIGN,
            "/effective_from",
            json!("2026-01-16"),
            "initial assignment",
        ),
        (PLAN, "/entity", json!(EU), "employer, person"),
        (
            PLAN,
            "/applies_to_roles",
            json!(["people/roles/solutions-engineer"]),
            "in force",
        ),
        (PLAN, "/effective_from", json!("2026-01-16"), "in force"),
        (PLAN, "/tasks/1/key", json!("equipment"), "unique plan"),
        (PLAN, "/tasks/0/key", json!("\u{202e}equipment"), "visible"),
        (
            PLAN,
            "/tasks/0/due_offset_days",
            json!(i32::MAX),
            "outside the calendar",
        ),
        (ENTRY, "/tasks/0/key", json!("sandbox"), "at most once"),
        (ENTRY, "/tasks/0/key", json!("other"), "selected plan"),
        (ENTRY, "/tasks/0/due_date", json!("2026-01-16"), "due date"),
        (
            ENTRY,
            "/tasks/0/status",
            json!("blocked"),
            "completion date",
        ),
        (
            ENTRY,
            "/tasks/0/completed_at",
            Value::Null,
            "completion date",
        ),
        (
            ENTRY,
            "/tasks/0/completed_at",
            json!("2026-01-07"),
            "between signature",
        ),
        (
            DIRECT,
            "/tasks/0/completed_at",
            json!("2026-10-01"),
            "between signature",
        ),
        (
            ENTRY,
            "/tasks/0/evidence_ref",
            json!(PAYSLIP),
            "private receipt",
        ),
        (
            ENTRY,
            "/tasks/0/evidence_ref",
            json!(STATEMENT),
            "private receipt",
        ),
        (
            ENTRY,
            "/tasks/0/evidence_ref",
            json!("evidence/headcount/de-pilot-2026"),
            "private receipt",
        ),
        (
            ENTRY,
            "/tasks/0/evidence_ref",
            json!("evidence/../payroll"),
            "private receipt",
        ),
        (
            ENTRY,
            "/tasks/0/evidence_ref",
            json!("evidence/headcount/us-platform-2025"),
            "private receipt",
        ),
    ] {
        let mut bad = data.clone();
        bad.set(name, path, value);
        bad.reject(reason);
    }
}

#[test]
fn rejected_payroll_evidence_depends_on_actual_documents_not_a_filename_guess() {
    let mut data = Data::acme();
    let key = json!("evidence/onboarding/receipt-7");
    data.set(ENTRY, "/tasks/0/evidence_ref", key.clone());
    assert!(data.on("2026-04-15", None).passed);
    data.set(PAYSLIP, "/document", key);
    data.reject("private receipt");
}

#[test]
fn contract_funding_and_task_receipts_are_distinct_across_the_checkout() {
    let data = Data::acme();
    let signed = data.0[&format!("{CONTRACT}.yaml")]["signed_documents"][0].clone();
    for (entry, field, reason) in [
        (ENTRY, "/funding_ref", "funding evidence"),
        (DIRECT, "/tasks/0/evidence_ref", "private receipt"),
    ] {
        let mut bad = data.clone();
        bad.set(entry, field, signed.clone());
        bad.reject(reason);
    }

    // A second document on a different contract is still a contract receipt.
    for (field, reason) in [
        ("funding_ref", "funding evidence"),
        ("tasks/1/evidence_ref", "private receipt"),
    ] {
        let mut bad = data.clone();
        let proof = data.0[&format!("{DIRECT}.yaml")]
            .pointer(&format!("/{field}"))
            .unwrap();
        bad.set(CONTRACT, "/signed_documents", json!([signed, proof]));
        bad.reject(reason);
    }
}

#[test]
fn one_checklist_can_document_different_outcomes_with_distinct_line_references() {
    let mut data = Data::acme();
    let first = json!("evidence/induction/checklist/line-1");
    data.set(ENTRY, "/tasks/0/evidence_ref", first.clone());
    data.set(
        ENTRY,
        "/tasks/1/evidence_ref",
        json!("evidence/induction/checklist/line-2"),
    );
    assert!(data.on("2026-04-15", None).passed);
    for entry in [ENTRY, DIRECT] {
        let mut bad = data.clone();
        bad.set(entry, "/tasks/1/evidence_ref", first.clone());
        bad.reject("private receipt");
    }
    // Completing a voluntary task is a separate outcome, even though
    // skipping that task would have no effect on the readiness count.
    data.set(PLAN, "/tasks/1/mandatory", json!(false));
    data.set(ENTRY, "/tasks/1/evidence_ref", first);
    data.reject("private receipt");
}

#[test]
fn skipping_a_required_task_and_removing_a_requisition_never_confers_readiness() {
    let mut data = Data::acme();
    data.set(ENTRY, "/tasks/0/status", json!("skipped"));
    data.set(ENTRY, "/tasks/0/completed_at", Value::Null);
    let result = data.on("2026-04-15", None);
    assert!(!result.passed);
    assert_eq!(result.overdue, 1);
    data.set(ENTRY, "/route", json!("direct"));
    data.set(ENTRY, "/requisition", Value::Null);
    let result = data.on("2026-04-15", None);
    assert_eq!(result.unmatched_seats, 1);
    assert!(!result.passed);
}

#[test]
fn historic_completion_dates_and_missing_templates_do_not_create_readiness() {
    let mut data = Data::acme();
    data.set(PLAN, "/applies_to_roles", json!([]));
    data.set(PLAN, "/tasks/0/due_offset_days", json!(-1));
    data.set(ENTRY, "/tasks/0/due_date", json!("2026-01-14"));
    assert!(data.on("2026-03-01", Some(US)).passed);
    let row = &data.on("2026-03-01", Some(US)).entries[0];
    assert_eq!(row.tasks[0].days_late, 1);
    data.set(ENTRY, "/tasks", json!([]));
    data.set(PLAN, "/tasks", json!([]));
    let rows = data.on("2026-04-10", None);
    assert_eq!(rows.entries[0].state, Readiness::NoRequirements);
    assert!(!rows.passed);
    data.0.get_mut(&format!("{ASSIGN}.yaml")).unwrap()["effective_through"] = json!("2026-01-30");
    let rows = data.on("2026-04-10", None);
    assert_eq!(rows.unlinked_contracts, 1);
    assert!(!rows.passed);
}

#[test]
fn multiple_seats_share_approval_but_cannot_reuse_a_position_or_signed_contract() {
    let mut data = Data::acme();
    data.set(REQ, "/headcount", json!(2));
    data.set(REQ, "/id", json!("people/hiring/reqs/current"));
    assert_eq!(data.on("2026-04-10", None).unmatched_seats, 1);
    let mut second = data.0[&format!("{ENTRY}.yaml")].clone();
    second["id"] = json!("people/hiring/entries/second");
    second["requisition"] = json!("people/hiring/reqs/current");
    for (i, task) in second["tasks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        task["evidence_ref"] = json!(format!("evidence/induction/seat-two/task-{i}"));
    }
    data.0
        .insert("people/hiring/entries/second.yaml".into(), second);
    data.reject("requisition seat once");
    data.set("people/hiring/entries/second", "/seat", json!(2));
    data.reject("one entry");
    for (path, field) in [(ASSIGN, "assignment"), (CONTRACT, "contract")] {
        let mut copy = data.0[&format!("{path}.yaml")].clone();
        let key = format!("{path}-two");
        copy["id"] = json!(key);
        copy["person"] = json!("people/team/taylor-brooks");
        if path == CONTRACT {
            copy["signed_documents"] = json!(["evidence/employment/seat-two.pdf"]);
        }
        data.0.insert(format!("{key}.yaml"), copy);
        data.set(
            "people/hiring/entries/second",
            &format!("/{field}"),
            json!(key),
        );
    }
    // The second worker needs their own receipts. A single signed checklist
    // can cover several tasks for that worker with distinct line references.
    let copied = data.0[&format!("{ENTRY}.yaml")]["tasks"][0]["evidence_ref"].clone();
    data.set(
        "people/hiring/entries/second",
        "/tasks/0/evidence_ref",
        copied,
    );
    data.reject("different people");
    for i in 0..4 {
        data.set(
            "people/hiring/entries/second",
            &format!("/tasks/{i}/evidence_ref"),
            json!(format!("evidence/induction/checklist-two/line-{i}")),
        );
    }
    let result = data.on("2026-04-10", None);
    assert!(result.passed);
    assert_eq!(result.ready, 3);
    data.0.insert(
        "people/hiring/reqs/shadow.yaml".into(),
        json!({"id":"people/hiring/reqs/current"}),
    );
    data.reject("unique local record");
}
