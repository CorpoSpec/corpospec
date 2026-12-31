//! Layer 4 checks record consistency. A late response or an assessment still
//! in review can be recorded without asserting that any rule has been met.
use super::{foundation::Record, organization::Index};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn present(v: &Value, k: &str) -> bool {
    !text(v, k).trim().is_empty()
}

fn ordered(v: &Value, keys: &[&str]) -> bool {
    let mut previous = "";
    keys.iter().filter_map(|k| v[*k].as_str()).all(|day| {
        let in_order = day >= previous;
        previous = day;
        in_order
    })
}

fn request<'a>(
    index: &Index<'a>,
    scopes: &HashMap<&str, &str>,
    v: &'a Value,
    fail: &mut impl FnMut(&str),
) {
    let status = text(v, "status");
    let outcome = &v["outcome"];
    let result = text(outcome, "status");
    let decided = |s: &str| {
        matches!(
            s,
            "fulfilled" | "partially_fulfilled" | "refused" | "withdrawn" | "closed"
        )
    };
    if (outcome.is_null() && matches!(status, "fulfilled" | "partially_fulfilled" | "refused"))
        || (!outcome.is_null()
            && (!decided(result)
                || (status != "closed" && status != result)
                || !present(outcome, "narrative")))
        || (status == "extended" && v["extended"] != true)
    {
        fail("align the request status with a documented decision");
    }
    if !ordered(
        v,
        &["received_at", "identity_verified_at", "retention_until"],
    ) || text(v, "deadline") < text(v, "received_at")
        || outcome["responded_on"].as_str().is_some_and(|day| {
            day < text(v, "received_at")
                || day < text(v, "identity_verified_at")
                || day > text(v, "retention_until")
                || !present(outcome, "response_ref")
        })
    {
        fail(
            "check the request, verification, response and retention dates and link evidence for dated responses",
        );
    }
    let entity = index.canonical(v, "entity");
    if rows(&v["scoped_processing_records"])
        .iter()
        .any(|key| scopes.get(index.identity(key)) != Some(&entity))
    {
        fail("scope this request to processing records of the same entity");
    }
}

fn processing<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !ordered(v, &["created_at", "last_reviewed", "next_review_due"]) {
        fail("check the processing record's creation and review dates");
    }
    if !v["dpia_ref"].is_null()
        && !index
            .target(v, "dpia_ref", "gdpr-dpia")
            .is_some_and(|assessment| {
                index.canonical(assessment, "processing_record") == text(v, "id")
            })
    {
        fail("link an assessment of this processing activity");
    }
    for recipient in rows(&v["recipients"]) {
        if recipient["dpa_ref"].is_null() {
            continue;
        }
        if !index.target(recipient, "dpa_ref", "dpa").is_some_and(|d| {
            index.canonical(d, "controller") == index.canonical(v, "entity")
                && d["processor_name"] == recipient["name"]
                && d["processor_jurisdiction"] == recipient["jurisdiction"]
                && (d["processing_record_ref"].is_null()
                    || index.canonical(d, "processing_record_ref") == text(v, "id"))
        }) {
            fail(
                "match the recipient agreement to the controller, processor and processing record",
            );
        }
    }
}

fn assessment<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !index
        .target(v, "processing_record", "gdpr-processing-record")
        .is_some_and(|p| index.same_entity(v, p))
    {
        fail("assess a processing activity of the same entity");
    }
    let status = text(v, "status");
    let signoff = present(v, "dpo_signoff");
    let authority = present(v, "authority_response_ref");
    if !ordered(v, &["created_at", "last_reviewed", "next_review_due"])
        || !ordered(v, &["created_at", "dpo_signoff_date", "last_reviewed"])
        || !ordered(
            v,
            &["created_at", "authority_response_date", "last_reviewed"],
        )
        || signoff != present(v, "dpo_signoff_date")
        || authority != present(v, "authority_response_date")
        || (matches!(status, "approved" | "dpo_reviewed") && !signoff)
        || ((status == "authority_consulted"
            || (status == "approved" && v["art36_required"] == true))
            && !authority)
    {
        fail("match the assessment status to dated sign-off and consultation evidence");
    }
}

fn incident<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    let affected = &v["affected"];
    if ["approximate_record_count", "approximate_subject_count"]
        .iter()
        .any(|k| affected[*k].as_i64().is_some_and(|n| n < 0))
    {
        fail("use nonnegative incident counts");
    }
    if !ordered(
        v,
        &[
            "occurred_at",
            "detected_at",
            "art33_notified_at",
            "last_updated",
        ],
    ) || !ordered(v, &["occurred_at", "contained_at", "last_updated"])
        || !ordered(v, &["detected_at", "art34_notified_at", "last_updated"])
        || !ordered(
            v,
            &[
                "detected_at",
                "nis2_early_warning_at",
                "nis2_notification_at",
                "nis2_final_report_at",
                "last_updated",
            ],
        )
        || !ordered(v, &["created_at", "last_updated"])
    {
        fail("check incident occurrence, detection, notification and update dates");
    }
    if !v["art33_filing_ref"].is_null()
        && !index
            .target(v, "art33_filing_ref", "regulatory-filing")
            .is_some_and(|f| {
                // There is no dedicated notification kind. A later filing
                // may supplement the initial notice, but a draft cannot
                // substantiate a notification that has already occurred.
                let filed = text(f, "filed_on");
                index.same_entity(v, f)
                    && f["kind"] == "other"
                    && matches!(text(f, "registry"), "eu_dpa" | "other")
                    && filed >= text(v, "detected_at")
                    && if f["status"] == "draft" {
                        v["art33_notified_at"].is_null()
                    } else {
                        filed >= text(v, "art33_notified_at") && filed <= text(v, "last_updated")
                    }
            })
    {
        fail(
            "match the notification filing's entity, authority, kind, status and dates to this incident",
        );
    }
}

// Keep both directions of delegation consistent with DataProcessingAgreement::is_active.
fn active(agreement: &Value) -> bool {
    matches!(text(agreement, "status"), "active" | "signed")
}

fn active_on(agreement: &Value, day: &str) -> bool {
    active(agreement)
        && text(agreement, "effective_from") <= day
        && agreement["effective_to"]
            .as_str()
            .is_none_or(|end| day <= end)
}

// Verify the named delegation in both directions. The original controller
// stays the same while the contracting processor changes at each hop.
fn delegates<'a>(index: &Index<'a>, parent: &'a Value, item: &'a Value, child: &'a Value) -> bool {
    let Some(operator) = index.target(child, "delegating_processor", "vendor") else {
        return false;
    };
    let date = text(item, "onboarded_at");
    parent["id"] != child["id"]
        && index.canonical(parent, "controller") == index.canonical(child, "controller")
        && index.canonical(parent, "processing_record_ref")
            == index.canonical(child, "processing_record_ref")
        && parent["processor_name"] == operator["legal_name"]
        && parent["processor_jurisdiction"] == operator["jurisdiction"]
        && child["processor_name"] == item["name"]
        && child["processor_jurisdiction"] == item["jurisdiction"]
        && (!active(parent)
            || (index.canonical(operator, "dpa_ref") == text(parent, "id")
                && active_on(parent, date)
                && active_on(child, date)))
}

fn agreement<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !ordered(v, &["effective_from", "effective_to", "retention_until"])
        || !ordered(v, &["signed_on", "retention_until"])
    {
        fail("check agreement term and retention dates");
    }
    if !v["processing_record_ref"].is_null()
        && !index
            .target(v, "processing_record_ref", "gdpr-processing-record")
            .is_some_and(|p| index.canonical(p, "entity") == index.canonical(v, "controller"))
    {
        fail("the agreement and processing record must identify the same controller");
    }
    let processors = rows(&v["subprocessors"]);
    if !processors.is_empty() && v["subprocessor_authorisation"] == "none" {
        fail("an agreement prohibiting delegation cannot list subprocessors");
    }
    let mut linked = HashSet::new();
    for item in processors {
        if item["flow_down_dpa_ref"].is_null() && !active(v) {
            continue;
        }
        if !linked.insert(index.canonical(item, "flow_down_dpa_ref"))
            || !index
                .target(item, "flow_down_dpa_ref", "dpa")
                .is_some_and(|child| delegates(index, v, item, child))
        {
            fail(
                "match each subprocessor to a distinct downstream agreement for this processor, activity and onboarding date",
            );
        }
    }
    if !v["delegating_processor"].is_null() && active(v) {
        let parent = index
            .target(v, "delegating_processor", "vendor")
            .and_then(|op| index.target(op, "dpa_ref", "dpa"));
        if !parent.is_some_and(|p| {
            active(p)
                && rows(&p["subprocessors"]).iter().any(|item| {
                    index.canonical(item, "flow_down_dpa_ref") == text(v, "id")
                        && delegates(index, p, item, v)
                })
        }) {
            fail("the delegating processor's agreement must list this downstream supplier");
        }
    }
}

fn subprocessor<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !ordered(v, &["authorised_on", "objection_period_end"])
        || !ordered(v, &["authorised_on", "decommissioned_on"])
        || (v["status"] == "objected" && v["controller_objected"] != true)
        || (present(v, "objected_on") && v["controller_objected"] != true)
    {
        fail("align objection and authorisation records with the processor status");
    }
    if v["status"] != "active" {
        return;
    }
    let matching = index.target(v, "parent_dpa", "dpa").is_some_and(|p| {
        active(p)
            && p["subprocessor_authorisation"] == v["authorisation_regime"]
            && rows(&p["subprocessors"]).iter().any(|item| {
                v["name"] == item["name"]
                    && v["jurisdiction"] == item["jurisdiction"]
                    && text(v, "authorised_on") <= text(item, "onboarded_at")
                    && index.canonical(item, "flow_down_dpa_ref")
                        == index.canonical(v, "flow_down_dpa_ref")
                    && index
                        .target(v, "flow_down_dpa_ref", "dpa")
                        .is_some_and(|child| {
                            index.canonical(child, "delegating_processor")
                                == index.canonical(v, "parent_processor")
                        })
            })
    });
    if !matching || v["controller_objected"] == true || !v["decommissioned_on"].is_null() {
        fail(
            "an active subprocessor requires matching authorisation and an active downstream agreement without objection",
        );
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let scopes: HashMap<_, _> = records
        .iter()
        .filter(|r| r.slug == "gdpr-processing-record")
        .map(|r| (text(r.value, "id"), index.canonical(r.value, "entity")))
        .collect();
    let mut parents = HashMap::new();
    for r in records {
        let v = r.value;
        let mut fail = |why: &str| errors.push(format!("Layer 4: {} {why}.", r.path));
        match r.slug {
            "gdpr-subject-request" => request(&index, &scopes, v, &mut fail),
            "gdpr-processing-record" => processing(&index, v, &mut fail),
            "gdpr-dpia" => assessment(&index, v, &mut fail),
            "security-incident" => incident(&index, v, &mut fail),
            "subprocessor" => subprocessor(&index, v, &mut fail),
            "dpa" => {
                agreement(&index, v, &mut fail);
                if let Some(operator) = index.target(v, "delegating_processor", "vendor") {
                    parents.insert(text(v, "id"), index.canonical(operator, "dpa_ref"));
                }
            }
            _ => {}
        }
    }
    // Each downstream record has at most one delegating processor.
    // Consume every edge once, including cycles with no root agreement.
    for r in records.iter().filter(|r| r.slug == "dpa") {
        let mut current = text(r.value, "id");
        let mut visited = HashSet::from([current]);
        while let Some(parent) = parents.remove(current) {
            if !visited.insert(parent) {
                errors.push(format!(
                    "Layer 4: {} break the processor delegation cycle.",
                    r.path
                ));
                break;
            }
            current = parent;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    type Row = (&'static str, &'static str, Value);
    fn errors(rows: &[Row]) -> Vec<String> {
        let records = rows
            .iter()
            .map(|(slug, path, value)| Record { slug, path, value })
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        validate(&records, &mut errors);
        errors
    }

    fn rejects(rows: &[Row], cases: &[(usize, &str, Value)]) {
        assert!(errors(rows).is_empty(), "{:?}", errors(rows));
        for (i, pointer, replacement) in cases {
            let mut mutated = rows.to_vec();
            *mutated[*i].2.pointer_mut(pointer).unwrap() = replacement.clone();
            let failures = errors(&mutated);
            assert!(!failures.is_empty(), "accepted {pointer}");
            assert!(failures.iter().all(|e| !e.contains("private-note")));
        }
    }

    #[test]
    fn decisions_must_agree_with_the_request_and_its_processing_scope() {
        let mut rows = [
            (
                "gdpr-processing-record",
                "privacy/processing-records/a.yaml",
                json!({"id":"privacy/processing-records/a","entity":"entity/main"}),
            ),
            (
                "gdpr-subject-request",
                "privacy/subject-requests/one.yaml",
                json!({
                    "entity":"entity/main","received_at":"2026-03-01","identity_verified_at":"2026-03-08",
                    "status":"fulfilled","outcome":{"status":"fulfilled","responded_on":"2026-04-04","response_ref":"evidence/letter","narrative":"private-note"},
                    "deadline":"2026-04-01","retention_until":"2027-03-01","scoped_processing_records":["privacy/processing-records/a"]
                }),
            ),
        ];
        // Late evidence is valid input. The SDK reports the timing separately.
        rejects(
            &rows,
            &[
                (1, "/deadline", json!("2026-02-01")),
                (1, "/identity_verified_at", json!("2026-04-10")),
                (1, "/outcome/response_ref", Value::Null),
                (1, "/outcome/status", json!("refused")),
                (1, "/outcome", Value::Null),
                (1, "/status", json!("in_progress")),
                (1, "/outcome/responded_on", json!("2026-03-06")),
                (0, "/entity", json!("entity/sub")),
            ],
        );
        rows[1].2["outcome"]["responded_on"] = Value::Null;
        assert!(errors(&rows).is_empty());
    }

    fn delegation() -> [Row; 5] {
        [
            (
                "gdpr-processing-record",
                "privacy/processing-records/a.yaml",
                json!({
                   "id":"privacy/processing-records/a","entity":"entity/main",
                   "recipients":[{"name":"First","jurisdiction":"IE","dpa_ref":"privacy/dpas/one"}]
                }),
            ),
            (
                "vendor",
                "vendors/operator.yaml",
                json!({"id":"vendors/one","legal_name":"First","jurisdiction":"IE","dpa_ref":"privacy/dpas/one","status":"active"}),
            ),
            (
                "dpa",
                "privacy/dpas/one.yaml",
                json!({
                  "id":"privacy/dpas/first","controller":"entity/main","processor_name":"First","processor_jurisdiction":"IE",
                  "processing_record_ref":"privacy/processing-records/a","status":"active","subprocessor_authorisation":"specific",
                  "effective_from":"2026-01-01","subprocessors":[{"name":"Second","jurisdiction":"IE","onboarded_at":"2026-01-02","flow_down_dpa_ref":"privacy/dpas/two"}]
                }),
            ),
            (
                "dpa",
                "privacy/dpas/two.yaml",
                json!({
                  "id":"privacy/dpas/two","controller":"entity/main","processor_name":"Second","processor_jurisdiction":"IE",
                  "processing_record_ref":"privacy/processing-records/a","status":"active","effective_from":"2026-01-02",
                  "delegating_processor":"vendors/operator","subprocessors":[],"subprocessor_authorisation":"none"
                }),
            ),
            (
                "subprocessor",
                "privacy/subprocessors/two.yaml",
                json!({
                  "name":"Second","jurisdiction":"IE","parent_dpa":"privacy/dpas/first","parent_processor":"vendors/one",
                  "authorisation_regime":"specific","authorised_on":"2026-01-01","status":"active","controller_objected":false,
                  "flow_down_dpa_ref":"privacy/dpas/two"
                }),
            ),
        ]
    }

    #[test]
    fn processor_references_match_the_authorised_parties_and_scope() {
        let rows = delegation();
        rejects(
            &rows,
            &[
                (0, "/recipients/0/name", json!("private-note")),
                (1, "/dpa_ref", json!("privacy/dpas/two")),
                (2, "/subprocessor_authorisation", json!("none")),
                (
                    2,
                    "/subprocessors/0/flow_down_dpa_ref",
                    json!("privacy/dpas/first"),
                ),
                (2, "/subprocessors", json!([])),
                (3, "/controller", json!("entity/sub")),
                (
                    3,
                    "/processing_record_ref",
                    json!("privacy/processing-records/b"),
                ),
                (3, "/processor_name", json!("Another provider")),
                (3, "/delegating_processor", Value::Null),
                (3, "/status", json!("terminated")),
                (3, "/effective_from", json!("2026-01-03")),
                (4, "/authorised_on", json!("2026-01-03")),
                (4, "/flow_down_dpa_ref", json!("privacy/dpas/one")),
                (4, "/controller_objected", json!(true)),
                (4, "/authorisation_regime", json!("general_with_objection")),
                (4, "/name", json!("Another provider")),
            ],
        );
    }

    #[test]
    fn signed_agreements_cover_both_roles_only_when_effective_at_onboarding() {
        let mut rows = delegation();
        rows[2].2["status"] = json!("signed");
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
        rows[3].2["status"] = json!("signed");
        rejects(
            &rows,
            &[
                (2, "/effective_from", json!("2026-01-03")),
                (3, "/effective_from", json!("2026-01-03")),
                (4, "/authorised_on", json!("2026-01-03")),
            ],
        );
        // Even if there is no separate disclosure, the two in-force
        // agreements must name one another through the vendor.
        rejects(&rows[..4], &[(2, "/subprocessors", json!([]))]);
        let mut unlinked = rows[..3].to_vec();
        unlinked[2].2["subprocessors"][0]["flow_down_dpa_ref"] = Value::Null;
        assert!(
            errors(&unlinked)
                .iter()
                .any(|e| e.contains("downstream agreement"))
        );
        unlinked[2].2["status"] = json!("draft");
        assert!(errors(&unlinked).is_empty());
        rows[2].2["status"] = json!("superseded");
        rows[3].2["status"] = json!("terminated");
        rows[4].2["status"] = json!("decommissioned");
        assert!(errors(&rows).is_empty(), "{:?}", errors(&rows));
    }

    #[test]
    fn an_incident_may_link_a_notification_or_a_pending_draft() {
        let mut rows = [
            (
                "security-incident",
                "legal/security/incidents/a.yaml",
                json!({
                    "entity":"entity/main","detected_at":"2026-03-02","last_updated":"2026-03-12",
                    "art33_notified_at":"2026-03-10","art33_filing_ref":"legal/regulatory-filings/notice"
                }),
            ),
            (
                "regulatory-filing",
                "legal/regulatory-filings/notice.yaml",
                json!({
                    "id":"legal/regulatory-filings/a","entity":"entity/main","registry":"eu_dpa",
                    "kind":"other","filed_on":"2026-03-10","status":"submitted"
                }),
            ),
        ];
        rejects(
            &rows,
            &[
                (1, "/entity", json!("entity/sub")),
                (1, "/registry", json!("de_handelsregister")),
                (1, "/kind", json!("incorporation")),
                (1, "/status", json!("draft")),
                (1, "/filed_on", json!("2026-03-01")),
                (1, "/filed_on", json!("2026-03-09")),
                (1, "/filed_on", json!("2026-03-13")),
            ],
        );
        rows[1].2["filed_on"] = json!("2026-03-11");
        assert!(errors(&rows).is_empty());
        rows[0].2["art33_notified_at"] = Value::Null;
        rows[1].2["registry"] = json!("other");
        rows[1].2["status"] = json!("draft");
        rows[1].2["filed_on"] = json!("2026-03-14");
        rejects(&rows, &[(1, "/filed_on", json!("2026-03-01"))]);
    }

    #[test]
    fn processing_records_cannot_borrow_another_activitys_assessment() {
        let rows = [
            (
                "gdpr-processing-record",
                "privacy/processing-records/a.yaml",
                json!({
                    "id":"privacy/processing-records/main","entity":"entity/main","dpia_ref":"privacy/dpia/a",
                    "created_at":"2026-01-01","last_reviewed":"2026-02-01","next_review_due":"2026-05-01"
                }),
            ),
            (
                "gdpr-processing-record",
                "privacy/processing-records/b.yaml",
                json!({
                    "id":"privacy/processing-records/b","entity":"entity/main"
                }),
            ),
            (
                "gdpr-dpia",
                "privacy/dpia/a.yaml",
                json!({
                    "id":"privacy/dpia/main","entity":"entity/main","processing_record":"privacy/processing-records/a"
                }),
            ),
        ];
        rejects(
            &rows,
            &[
                (0, "/last_reviewed", json!("2025-01-01")),
                (
                    2,
                    "/processing_record",
                    json!("privacy/processing-records/b"),
                ),
            ],
        );
    }

    #[test]
    fn incident_dates_and_assessment_signatures_need_consistent_evidence() {
        let rows = [
            (
                "security-incident",
                "legal/security/incidents/one.yaml",
                json!({
                  "detected_at":"2026-03-02","occurred_at":"2026-03-01","contained_at":"2026-03-02",
                  "art33_notified_at":"2026-03-05","created_at":"2026-03-02","last_updated":"2026-03-10",
                  "affected":{"approximate_record_count":10,"approximate_subject_count":5}
                }),
            ),
            (
                "gdpr-processing-record",
                "privacy/processing-records/a.yaml",
                json!({"id":"privacy/processing-records/a","entity":"entity/main"}),
            ),
            (
                "gdpr-dpia",
                "privacy/dpia/one.yaml",
                json!({
                  "entity":"entity/main","processing_record":"privacy/processing-records/a","created_at":"2026-01-01",
                  "last_reviewed":"2026-01-10","next_review_due":"2027-01-10","status":"approved",
                  "dpo_signoff":"people/team/a","dpo_signoff_date":"2026-01-10","art36_required":false
                }),
            ),
        ];
        rejects(
            &rows,
            &[
                (0, "/art33_notified_at", json!("2026-02-27")),
                (0, "/affected/approximate_record_count", json!(-1)),
                (0, "/occurred_at", json!("2026-03-03")),
                (2, "/entity", json!("entity/sub")),
                (2, "/dpo_signoff", Value::Null),
                (2, "/dpo_signoff_date", json!("2025-11-11")),
                (2, "/art36_required", json!(true)),
            ],
        );
    }
}
