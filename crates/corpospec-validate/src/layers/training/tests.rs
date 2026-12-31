use super::*;
use crate::{ValidationResult, schemas::schema_for_path};
use serde_json::json;

const JUNIOR: &str = "people/training-completions/admission-rehearsal-junior.yaml";
const ADULT: &str = "people/training-completions/admission-rehearsal-adult.yaml";
const DESK: &str = "people/training-completions/admission-rehearsal-desk.yaml";
const COACH: &str = "people/team/mara-bay.yaml";
const MODULE: &str = "people/training/admission-rehearsal.yaml";
const COURSE: &str = "operations/service-series/spring-junior.yaml";
const END: &str = "2026-06-01";

type Files = BTreeMap<String, Value>;

fn swim() -> Files {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/swim");
    let pattern = format!(
        "{}/**/*.yaml",
        glob::Pattern::escape(&root.to_string_lossy())
    );
    glob::glob(&pattern)
        .unwrap()
        .map(|file| {
            let p = file.unwrap();
            let k = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (
                k,
                serde_yaml::from_slice(&std::fs::read(p).unwrap()).unwrap(),
            )
        })
        .collect()
}

fn run(files: &Files, cutoff: &str) -> ValidationResult<Report> {
    review(files.iter().map(|(k, v)| (k.as_str(), v)), cutoff, None)
}

fn rejects(files: &Files, why: &str) {
    // Invalid records are errors even before their assignment and outside
    // the review scope. Missing records instead leave a coverage gap.
    let msg = run(files, "2025-12-01").unwrap_err().to_string();
    assert!(msg.contains(why), "{msg} (expected {why})");
    let records = files
        .iter()
        .filter_map(|(path, value)| {
            Some(Record {
                slug: schema_for_path(path)?,
                path,
                value,
            })
        })
        .collect::<Vec<_>>();
    let mut errors = Vec::new();
    validate(&records, &mut errors);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains(why));
}

fn change(files: &mut Files, path: &str, key: &str, value: Value) {
    files.get_mut(path).unwrap()[key] = value;
}

#[test]
fn completion_chronology_scope_and_receipt_are_validated_in_both_paths() {
    let base = swim();
    for (path, key, value, reason) in [
        (
            JUNIOR,
            "id",
            json!("people/training-completions/mismatch"),
            "ID",
        ),
        (
            JUNIOR,
            "person",
            json!("people/roles/junior-coach"),
            "unique local",
        ),
        (
            JUNIOR,
            "module",
            json!("people/team/dev-lark"),
            "unique local",
        ),
        (
            JUNIOR,
            "assigned_on",
            json!("2026-04-01"),
            "assignment, due",
        ),
        (
            JUNIOR,
            "completed_on",
            json!("2026-03-01"),
            "ordered completion",
        ),
        (JUNIOR, "completed_on", json!("2026-02-29"), "calendar"),
        (
            JUNIOR,
            "expires_on",
            json!("2026-03-09"),
            "ordered completion",
        ),
        (JUNIOR, "completed_on", Value::Null, "completion day"),
        (JUNIOR, "score_pct", json!(100.01), "score"),
        (JUNIOR, "score_pct", json!(-0.2), "score"),
        (JUNIOR, "status", json!("started"), "omit outcome"),
        (JUNIOR, "status", json!("waived"), "waiver"),
        (JUNIOR, "unexpected", json!(true), "field types"),
        (JUNIOR, "pii_class", json!("none"), "personal data"),
        (JUNIOR, "certificate_ref", Value::Null, "receipt"),
        (
            JUNIOR,
            "certificate_ref",
            base[ADULT]["certificate_ref"].clone(),
            "distinct",
        ),
        (
            JUNIOR,
            "certificate_ref",
            json!("evidence/registers/junior-2026-04-04"),
            "distinct",
        ),
        (
            JUNIOR,
            "certificate_ref",
            json!("evidence/../arbitrary"),
            "distinct",
        ),
        (COACH, "employer", Value::Null, "service"),
        (COACH, "start_date", json!("2026-03-13"), "service"),
        (COACH, "end_date", json!("2026-03-08"), "service"),
        (COACH, "status", json!("planned"), "service"),
        (MODULE, "duration_minutes", json!(0), "positive duration"),
        (
            MODULE,
            "recertification_months",
            json!(-1),
            "positive refresher",
        ),
        (
            MODULE,
            "effective_from",
            json!("2026-03-11"),
            "effective module",
        ),
        (
            MODULE,
            "effective_to",
            json!("2026-03-11"),
            "effective module",
        ),
    ] {
        let mut files = base.clone();
        change(&mut files, path, key, value);
        rejects(&files, reason);
    }
    let mut files = base;
    change(&mut files, JUNIOR, "status", json!("expired"));
    assert!(run(&files, END).unwrap().passed);
    change(&mut files, JUNIOR, "expires_on", Value::Null);
    rejects(&files, "explicit end");
}

#[test]
fn entity_boundaries_and_shared_salary_or_funding_receipts_are_enforced() {
    let mut f = swim();
    f.insert(
        "entity/company-other.yaml".into(),
        json!({"id":"entity/other"}),
    );
    change(&mut f, MODULE, "entity", json!("entity/other"));
    rejects(&f, "service");
    change(&mut f, MODULE, "entity", json!("entity/company"));
    let receipt = f[JUNIOR]["certificate_ref"].clone();
    for (path, value) in [
        (
            "people/payroll/payslips/other.yaml",
            json!({"document":receipt}),
        ),
        (
            "people/hiring/entries/other.yaml",
            json!({"funding_ref":receipt}),
        ),
        (
            "people/contracts/other.yaml",
            json!({"status":"draft","signed_documents":[receipt]}),
        ),
    ] {
        let mut copy = f.clone();
        copy.insert(path.into(), value);
        rejects(&copy, "distinct");
    }
    let selected = review(
        f.iter().map(|(k, v)| (k.as_str(), v)),
        END,
        Some("entity/company-other"),
    )
    .unwrap();
    assert_eq!(selected.current.subjects, 0);
    assert_eq!(selected.delivered_sessions, 0);
    assert!(!selected.passed);
}

#[test]
fn aliases_do_not_duplicate_people_modules_roles_or_assignments() {
    let mut f = swim();
    change(&mut f, MODULE, "id", json!("people/training/rehearsal"));
    change(&mut f, COACH, "id", json!("people/team/coach"));
    change(
        &mut f,
        "people/roles/junior-coach.yaml",
        "id",
        json!("people/roles/instructor"),
    );
    let report = run(&f, END).unwrap();
    assert_eq!(report.current.required, 4);
    assert!(report.passed);
    let mut duplicate_role = f.clone();
    duplicate_role.get_mut(MODULE).unwrap()["mandatory_for_roles"]
        .as_array_mut()
        .unwrap()
        .push(json!("people/roles/instructor"));
    rejects(&duplicate_role, "each required role once");
    let mut duplicate_alias = f.clone();
    duplicate_alias.insert(
        "people/team/other.yaml".into(),
        json!({"id":"people/team/coach"}),
    );
    rejects(&duplicate_alias, "unique local");
    let mut other = f[JUNIOR].clone();
    other["person"] = json!("people/team/coach");
    other["module"] = json!("people/training/rehearsal");
    other["certificate_ref"] = json!("evidence/training/other");
    other["id"] = json!("people/training-completions/other");
    let renewal = "people/training-completions/other.yaml";
    f.insert(renewal.into(), other);
    rejects(&f, "distinct assignment");
    change(&mut f, renewal, "assigned_on", json!("2026-03-03"));
    rejects(&f, "once per day");
}

#[test]
fn late_completion_does_not_cover_prior_work_or_reveal_a_future_delivery() {
    let mut f = swim();
    change(&mut f, JUNIOR, "completed_on", json!("2026-04-05"));
    let before = run(&f, "2026-03-31").unwrap();
    assert_eq!((before.current.pending, before.current.overdue), (1, 0));
    assert_eq!(before.delivered_sessions, 0);
    f.get_mut(COURSE).unwrap()["sessions"][0]["delivery"]["recorded_on"] = json!("2026-04-06");
    let interim = run(&f, "2026-04-05").unwrap();
    assert_eq!(interim.delivered_sessions, 1);
    assert!(interim.passed);
    let after = run(&f, END).unwrap();
    assert_eq!(after.delivered_sessions, 12);
    assert_eq!(after.current.completed, 4);
    assert_eq!(after.days["2026-04-04"].overdue, 1);
    assert_eq!(after.delivered.completed, 11);
    assert!(!after.passed);
}

#[test]
fn a_multiday_session_checks_each_utc_day_even_when_a_renewal_closes_both_ends() {
    let mut f = swim();
    change(&mut f, JUNIOR, "expires_on", json!("2026-04-04"));
    let mut renewal = f[JUNIOR].clone();
    renewal["id"] = json!("people/training-completions/renew");
    renewal["assigned_on"] = json!("2026-04-03");
    renewal["due_date"] = json!("2026-04-06");
    renewal["completed_on"] = json!("2026-04-06");
    renewal["expires_on"] = Value::Null;
    renewal["certificate_ref"] = json!("evidence/training/renew");
    f.insert("people/training-completions/renew.yaml".into(), renewal);
    let first = &mut f.get_mut(COURSE).unwrap()["sessions"][0];
    first["starts_at"] = json!("2026-04-04T22:30:00Z");
    first["ends_at"] = json!("2026-04-05T02:00:00+02:00");
    first["delivery"]["recorded_on"] = json!("2026-04-06");
    let midnight = run(&f, END).unwrap();
    assert!(midnight.passed);
    assert_eq!(midnight.delivered.subjects, 12);
    assert!(!midnight.days.contains_key("2026-04-05"));
    f.get_mut(COURSE).unwrap()["sessions"][0]["ends_at"] =
        json!("2026-04-06T02:00:00.000000001+02:00");
    let longer = run(&f, END).unwrap();
    assert_eq!(longer.delivered.subjects, 14);
    assert_eq!(longer.delivered_sessions, 12);
    assert_eq!(longer.days["2026-04-04"].completed, 2);
    assert_eq!(longer.days["2026-04-05"].expired, 1);
    assert_eq!(longer.days["2026-04-06"].completed, 1);
    assert!(!longer.passed);
}

#[test]
fn refresher_caps_expiry_with_month_end_clamping_and_inclusive_anniversaries() {
    let mut files = swim();
    change(&mut files, MODULE, "recertification_months", json!(1));
    change(&mut files, DESK, "completed_on", json!("2026-03-31"));
    change(&mut files, JUNIOR, "expires_on", Value::Null);
    assert!(run(&files, "2026-04-12").unwrap().passed);
    let stale = run(&files, "2026-04-13").unwrap();
    assert_eq!(stale.current.expired, 2);
    assert!(!stale.passed);
    assert_eq!(run(&files, "2026-04-30").unwrap().current.completed, 1);
    assert_eq!(run(&files, "2026-05-01").unwrap().current.completed, 0);
}

#[test]
fn no_policy_no_role_and_no_evidence_are_distinct_from_a_documented_waiver() {
    let mut f = swim();
    f.remove(JUNIOR);
    let missing = run(&f, END).unwrap();
    assert_eq!(missing.delivered.missing, 6);
    assert!(!missing.passed);
    change(&mut f, COACH, "role", Value::Null);
    let unknown = run(&f, END).unwrap();
    assert_eq!(unknown.current.unassessed, 1);
    assert_eq!(unknown.delivered.unassessed, 6);
    change(&mut f, COACH, "role", json!("people/roles/junior-coach"));
    f.get_mut(MODULE).unwrap()["mandatory_for_roles"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    let outside = run(&f, END).unwrap();
    assert_eq!(outside.current.outside_scope, 1);
    assert_eq!(outside.delivered.unassessed, 6);
    assert!(!outside.passed);
    change(&mut f, MODULE, "mandatory", json!(false));
    let optional = run(&f, END).unwrap();
    assert_eq!(optional.current.unassessed, 4);
    assert!(!optional.passed);
    change(&mut f, MODULE, "mandatory", json!(true));
    change(&mut f, MODULE, "mandatory_for_roles", json!([]));
    let mut waiver = swim()[JUNIOR].clone();
    waiver["status"] = json!("waived");
    waiver["completed_on"] = Value::Null;
    waiver["expires_on"] = json!("2026-05-02");
    f.insert(JUNIOR.into(), waiver);
    let waived = run(&f, "2026-05-02").unwrap();
    assert_eq!(waived.current.waived, 1);
    assert_eq!(waived.delivered.waived, 4);
    assert!(!waived.passed);
    assert_eq!(run(&f, END).unwrap().current.missing, 1);
    change(&mut f, JUNIOR, "expires_on", Value::Null);
    rejects(&f, "waiver receipt");
}

#[test]
fn dated_secondary_role_adds_an_obligation_only_during_its_term() {
    let mut f = swim();
    f.insert(
        "people/roles/extra.yaml".into(),
        json!({"id":"people/roles/extra"}),
    );
    f.insert("people/assignments/extra.yaml".into(),json!({
        "entity":"entity/company", "person":"people/team/mara-bay",
        "role":"people/roles/extra", "effective_from":"2026-04-11", "effective_through":"2026-04-25"
    }));
    let mut extra = f[MODULE].clone();
    extra["id"] = json!("people/training/extra");
    extra["mandatory_for_roles"] = json!(["people/roles/extra"]);
    f.insert("people/training/extra.yaml".into(), extra);
    let report = run(&f, END).unwrap();
    assert_eq!(report.current.required, 4);
    assert_eq!(report.delivered.required, 14);
    assert_eq!(report.delivered.missing, 2);
    assert_eq!(report.days["2026-04-18"].required, 1);
    assert!(!report.passed);
    change(
        &mut f,
        "people/assignments/extra.yaml",
        "role",
        json!("people/roles/junior-coach"),
    );
    assert!(run(&f, END).unwrap().passed);
}

#[test]
fn early_contract_end_does_not_leave_directory_only_coverage() {
    let mut files = swim();
    files.insert("people/contracts/coach.yaml".into(),json!({
        "id":"people/contracts/coach", "entity":"entity/company", "person":"people/team/mara-bay",
        "role":"people/roles/junior-coach", "status":"terminated", "start_date":"2025-01-03"
    }));
    files.insert(
        "people/terminations/coach.yaml".into(),
        json!({
            "contract":"people/contracts/coach", "effective_date":"2026-04-11"
        }),
    );
    let r = run(&files, END).unwrap();
    assert_eq!(r.current.unassessed, 1);
    assert_eq!(r.delivered.unassessed, 4);
    assert!(!r.passed);
    change(
        &mut files,
        "people/terminations/coach.yaml",
        "effective_date",
        json!("2026-03-04"),
    );
    rejects(&files, "service");
}

#[test]
fn unknown_last_day_cannot_remove_a_current_requirement_from_review() {
    let mut f = swim();
    f.remove(DESK);
    change(
        &mut f,
        "people/team/ella-reed.yaml",
        "status",
        json!("departed"),
    );
    let uncertain = run(&f, END).unwrap();
    assert_eq!(uncertain.current.unassessed, 1);
    assert!(!uncertain.passed);
    change(
        &mut f,
        "people/team/ella-reed.yaml",
        "end_date",
        json!("2026-03-26"),
    );
    assert!(run(&f, END).unwrap().passed);
}

#[test]
fn invalid_calendar_and_unregistered_inputs_fail_closed() {
    let mut f = swim();
    assert!(run(&f, "2026-2-3").is_err());
    assert!(run(&f, "2026-02-29").is_err());
    f.insert("local/note.yaml".into(), json!({}));
    assert!(run(&f, END).is_err());
    f.remove("local/note.yaml");
    f.insert(
        "people/training-completions/private.yml".into(),
        f[JUNIOR].clone(),
    );
    assert!(run(&f, END).is_err());
}

#[test]
fn open_assignments_pending_overdue_and_renewals_keep_distinct_effective_dates() {
    let mut f = swim();
    let mut open = f[JUNIOR].clone();
    open["status"] = json!("assigned");
    for key in ["completed_on", "expires_on", "certificate_ref"] {
        open.as_object_mut().unwrap().remove(key);
    }
    open["assigned_on"] = json!("2026-03-05");
    open["due_date"] = json!("2026-05-01");
    f.insert(JUNIOR.into(), open.clone());
    let pending = run(&f, "2026-05-01").unwrap();
    assert_eq!(pending.current.pending, 1);
    assert_eq!(pending.current.overdue, 0);
    change(&mut f, JUNIOR, "status", json!("started"));
    let overdue = run(&f, END).unwrap();
    assert_eq!(overdue.current.overdue, 1);
    assert_eq!(overdue.delivered.overdue, 3);
    assert_eq!(overdue.delivered.pending, 3);
    open["id"] = json!("people/training-completions/renew");
    let mut renewed = swim();
    renewed.insert("people/training-completions/renew.yaml".into(), open);
    assert!(run(&renewed, END).unwrap().passed);
}

#[test]
fn an_onboarding_task_may_cite_the_same_certificate_for_the_same_trainee() {
    let mut files = swim();
    let role = "people/assignments/coach.yaml";
    let entry = "people/hiring/entries/coach.yaml";
    files.insert(
        role.into(),
        json!({
            "id":"people/assignments/coach", "person":"people/team/mara-bay",
            "role":"people/roles/junior-coach", "entity":"entity/company",
            "effective_from":"2026-03-01"
        }),
    );
    files.insert(
        entry.into(),
        json!({
            "entity":"entity/company", "assignment":"people/assignments/coach",
            "tasks":[{"status":"completed","completed_at":"2026-03-13",
                "evidence_ref":files[JUNIOR]["certificate_ref"], "owner":"people/team/dev-lark"}]
        }),
    );
    assert!(run(&files, END).unwrap().passed);
    change(&mut files, role, "person", json!("people/team/dev-lark"));
    rejects(&files, "trainee");
    change(&mut files, role, "person", json!("people/team/mara-bay"));
    files.get_mut(entry).unwrap()["tasks"][0]["completed_at"] = json!("2026-03-11");
    rejects(&files, "trainee");
}

#[test]
fn secondary_position_without_a_directory_employer_cannot_erase_the_primary_role() {
    let mut f = swim();
    let desk = "people/team/ella-reed.yaml";
    f.remove(DESK);
    change(&mut f, desk, "employer", Value::Null);
    let no_scope = run(&f, END).unwrap();
    assert_eq!(no_scope.current.unassessed, 1);
    assert!(!no_scope.passed);
    f.insert(
        "people/roles/support.yaml".into(),
        json!({"id":"people/roles/support"}),
    );
    let extra = "people/assignments/support.yaml";
    f.insert(extra.into(),json!({
        "id":"people/assignments/support","person":"people/team/ella-reed","entity":"entity/company",
        "role":"people/roles/support","allocation_bps":1000,"effective_from":"2026-03-01"
    }));
    let selected = |files: &Files| {
        review(
            files.iter().map(|(k, v)| (k.as_str(), v)),
            END,
            Some("entity/company"),
        )
        .unwrap()
    };
    for report in [run(&f, END).unwrap(), selected(&f)] {
        assert_eq!(report.current.subjects, 4);
        assert_eq!(report.current.required, 4);
        assert_eq!(report.current.missing, 1);
        assert_eq!(report.current.outside_scope, 0);
        assert!(!report.passed);
    }
    // A second employer cannot make the unplaced directory role disappear.
    f.insert(
        "entity/company-other.yaml".into(),
        json!({"id":"entity/other"}),
    );
    f.insert("people/assignments/other.yaml".into(),json!({
        "id":"people/assignments/other","person":"people/team/ella-reed","entity":"entity/other",
        "role":"people/roles/support","allocation_bps":1000,"effective_from":"2026-05-01"
    }));
    let uncertain = selected(&f);
    assert_eq!(uncertain.current.unassessed, 1);
    assert_eq!(uncertain.current.outside_scope, 0);
    assert!(!uncertain.passed);
    // A dated role that explicitly requires the module still counts.
    change(&mut f, extra, "role", json!("people/roles/registrar"));
    assert_eq!(selected(&f).current.missing, 1);
    f.insert(DESK.into(), swim()[DESK].clone());
    assert!(selected(&f).passed);
}

#[test]
fn dated_service_gaps_and_stale_hiring_status_cannot_shrink_a_roster() {
    let mut f = swim();
    f.remove(DESK);
    let desk = "people/team/ella-reed.yaml";
    change(&mut f, desk, "end_date", json!("2024-01-01"));
    rejects(&f, "service start and end");
    change(&mut f, desk, "end_date", Value::Null);
    change(&mut f, desk, "status", json!("planned"));
    change(&mut f, desk, "start_date", json!("2026-06-02"));
    let before = run(&f, END).unwrap();
    assert_eq!(before.current.subjects, 3);
    assert!(before.passed);
    for date in ["2026-06-02", "2026-06-03"] {
        let due = run(&f, date).unwrap();
        assert_eq!(due.current.unassessed, 1);
        assert!(!due.passed);
    }
    change(&mut f, desk, "start_date", Value::Null);
    assert_eq!(run(&f, END).unwrap().current.unassessed, 1);
    change(&mut f, desk, "status", json!("on-leave"));
    change(&mut f, desk, "start_date", json!("2026-05-01"));
    assert_eq!(run(&f, END).unwrap().current.missing, 1);
    change(&mut f, desk, "status", json!("departed"));
    change(&mut f, desk, "end_date", json!("2026-05-31"));
    assert_eq!(run(&f, "2026-05-31").unwrap().current.missing, 1);
    assert!(run(&f, END).unwrap().passed);
    // A contract still showing service after the directory exit needs review.
    let contract = "people/contracts/desk.yaml";
    f.insert(contract.into(),json!({"id":"people/contracts/desk","entity":"entity/company",
        "person":"people/team/ella-reed","role":"people/roles/registrar","status":"active","start_date":"2026-05-01"}));
    let conflict = run(&f, END).unwrap();
    assert_eq!(conflict.current.unassessed, 1);
    assert!(!conflict.passed);
    change(&mut f, contract, "end_date", json!("2026-05-31"));
    assert!(run(&f, END).unwrap().passed);
}
