//! Internal consistency of legal and assurance records. Due dates are
//! recorded targets. Late reviews and responses remain valid evidence.
use super::{foundation::Record, organization::Index};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn present(v: &Value, field: &str) -> bool {
    v[field].as_str().is_some_and(|s| !s.trim().is_empty())
}

fn reversed(start: &Value, end: &Value) -> bool {
    start.as_str().zip(end.as_str()).is_some_and(|(a, b)| a > b)
}

fn negative(v: &Value, fields: &[&str]) -> bool {
    fields
        .iter()
        .any(|key| v[*key].as_f64().is_some_and(|amount| amount < 0.0))
}

fn access<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !index
        .target(v, "system", "asset-inventory")
        .is_some_and(|asset| index.same_entity(v, asset))
    {
        fail("review an asset registered to this entity");
    }
    if present(v, "second_reviewer")
        && index.canonical(v, "reviewer") == index.canonical(v, "second_reviewer")
    {
        fail("use a distinct secondary reviewer");
    }
    if ["period_end", "due_date", "completed_at"]
        .iter()
        .any(|key| reversed(&v["period_start"], &v[*key]))
        || (v["status"] == "closed") != present(v, "completed_at")
    {
        fail("check the access review period and record the completion date when closed");
    }

    // Some reports keep detailed grants in the signed log and list only
    // selected decisions locally. Those decisions still count against the total.
    let decisions = rows(&v["decisions"]);
    let mut keys = HashSet::new();
    if v["grants_reviewed"].as_u64().is_none_or(|count| {
        count < decisions.len() as u64
            || (v["status"] == "closed"
                && count > decisions.len() as u64
                && !present(v, "evidence_ref"))
    }) || decisions.iter().any(|d| {
        let role = d["role"].as_str().unwrap_or_default().trim();
        role.is_empty() || !keys.insert((index.canonical(d, "person"), role))
    }) {
        fail(
            "supply a nonnegative grant count, distinct decisions and evidence for any omitted closed-review detail",
        );
    }
}

fn evidence<'a>(index: &Index<'a>, v: &'a Value, fail: &mut impl FnMut(&str)) {
    if !index
        .target(v, "control", "security-control")
        .is_some_and(|control| index.same_entity(v, control))
    {
        fail("match the evidence to a control belonging to this entity");
    }
    if reversed(&v["valid_from"], &v["valid_to"])
        || reversed(&v["collected_on"], &v["reviewed_on"])
        || (!v["review_status"].is_null()
            && v["review_status"] != "pending"
            && (!present(v, "reviewed_by") || !present(v, "reviewed_on")))
    {
        fail("check the evidence interval and document completed reviews on or after collection");
    }
}

fn insurance(v: &Value, fail: &mut impl FnMut(&str)) {
    if reversed(&v["effective_from"], &v["expires_at"])
        || negative(
            v,
            &[
                "coverage_limit",
                "aggregate_limit",
                "deductible",
                "self_insured_retention",
                "premium_per_period",
            ],
        )
    {
        fail("check coverage dates and use nonnegative policy amounts");
    }
    // A claims-made policy can cover earlier losses.
    let mut numbers = HashSet::new();
    for claim in rows(&v["claims"]) {
        let number = claim["claim_number"].as_str().unwrap_or_default().trim();
        if number.is_empty()
            || !numbers.insert(number)
            || reversed(&claim["date_of_loss"], &claim["reported_on"])
            || negative(claim, &["claim_amount", "payout"])
        {
            fail(
                "supply distinct claim numbers, ordered loss and report dates, and nonnegative amounts",
            );
            break;
        }
    }
}

fn whistleblower(v: &Value, fail: &mut impl FnMut(&str)) {
    let first = &v["received_at"];
    let last = &v["retention_until"];
    if reversed(first, last)
        || ["ack_deadline", "response_deadline"]
            .iter()
            .any(|k| reversed(first, &v[*k]))
        || ["acknowledged_on", "responded_on"]
            .iter()
            .any(|k| reversed(first, &v[*k]) || reversed(&v[*k], last))
        || rows(&v["retaliation_checks"]).iter().any(|check| {
            reversed(first, &check["conducted_on"]) || reversed(&check["conducted_on"], last)
        })
    {
        fail("check receipt, acknowledgement, response, follow-up and retention chronology");
    }
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let controls: HashMap<_, _> = records
        .iter()
        .filter(|r| r.slug == "audit-evidence")
        .map(|r| {
            (
                index.canonical(r.value, "id"),
                index.canonical(r.value, "control"),
            )
        })
        .collect();
    for r in records {
        let v = r.value;
        let mut fail = |why: &str| errors.push(format!("Layer 4: {} {why}.", r.path));
        match r.slug {
            "access-review" => access(&index, v, &mut fail),
            "audit-evidence" => evidence(&index, v, &mut fail),
            "security-control"
                if reversed(&v["last_tested"], &v["next_test_due"])
                    || rows(&v["evidence_refs"]).iter().any(|key| {
                        controls.get(index.identity(key)) != Some(&index.canonical(v, "id"))
                    }) =>
            {
                fail("check control test dates and link evidence collected for this control")
            }
            "contract"
                if reversed(&v["effective_date"], &v["expiration_date"])
                    || negative(
                        v,
                        &[
                            "leave_days_per_year",
                            "probation_months",
                            "notice_period_days",
                            "working_hours_per_week",
                            "renewal_term_months",
                        ],
                    )
                    || v["working_hours_per_week"]
                        .as_f64()
                        .is_some_and(|n| n > 168.0) =>
            {
                fail("check contract dates, nonnegative durations and weekly hours")
            }
            "regulatory-filing"
                if reversed(&v["filed_on"], &v["retention_until"])
                    || (v["status"] == "late"
                        && !reversed(&v["filed_on"], &v["statutory_deadline"]))
                    || negative(v, &["fee_amount"])
                    || (v["fee_amount"].is_null() != v["fee_currency"].is_null()) =>
            {
                fail(
                    "check filing dates, late status and retention, and pair any nonnegative fee with its currency",
                )
            }
            "insurance-policy" => insurance(v, &mut fail),
            "litigation"
                if reversed(&v["opened_at"], &v["closed_at"])
                    || negative(v, &["claim_amount", "accrued_provision"]) =>
            {
                fail("check case dates and use nonnegative amounts for claims and provisions")
            }
            "whistleblower-report" => whistleblower(v, &mut fail),
            _ => {}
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
    fn permit_external_grant_detail_but_reject_a_missing_basis_or_duplicated_grant() {
        let mut rows = [
            ("entity", "entity/company.yaml", json!({"id":"entity/one"})),
            (
                "asset-inventory",
                "legal/security/assets/a.yaml",
                json!({"entity":"entity/one","id":"legal/security/assets/a"}),
            ),
            (
                "person",
                "people/team/a.yaml",
                json!({"id":"people/team/alex"}),
            ),
            (
                "access-review",
                "legal/security/access-reviews/one.yaml",
                json!({
                   "status":"closed","entity":"entity/company","system":"legal/security/assets/a",
                   "period_start":"2026-03-01","period_end":"2026-03-31","due_date":"2026-04-04",
                   "completed_at":"2026-04-06","grants_reviewed":3,"evidence_ref":"evidence/signed-log",
                   "reviewer":"people/team/alex","second_reviewer":"people/team/b",
                   "decisions":[{"person":"people/team/a","role":"read","justification":"private-note"},
                    {"person":"people/team/alex","role":"write","justification":"private-note"}]
                }),
            ),
        ];
        rejects(
            &rows,
            &[
                (1, "/entity", json!("entity/two")),
                (3, "/completed_at", Value::Null),
                (3, "/period_end", json!("2026-02-01")),
                (3, "/second_reviewer", json!("people/team/a")),
                (3, "/grants_reviewed", json!(-1)),
                (3, "/grants_reviewed", json!(1)),
                (3, "/evidence_ref", Value::Null),
                (3, "/decisions/1/role", json!("read")),
            ],
        );
        rows[3].2["grants_reviewed"] = json!(2);
        rows[3].2["evidence_ref"] = Value::Null;
        assert!(errors(&rows).is_empty());
    }

    #[test]
    fn evidence_supports_the_stated_control_and_entity_after_collection() {
        let rows = [
            (
                "security-control",
                "legal/security/controls/x.yaml",
                json!({
                   "id":"legal/security/controls/x","entity":"entity/one","last_tested":"2026-01-03","next_test_due":"2026-04-03",
                   "evidence_refs":["legal/security/audit-evidence/a"]
                }),
            ),
            (
                "audit-evidence",
                "legal/security/audit-evidence/a.yaml",
                json!({
                   "id":"legal/security/audit-evidence/first","entity":"entity/one","control":"legal/security/controls/x",
                   "valid_from":"2026-01-01","valid_to":"2026-01-31","collected_on":"2026-01-03",
                   "review_status":"internally_reviewed","reviewed_on":"2026-02-03","reviewed_by":"people/team/reviewer"
                }),
            ),
            (
                "security-control",
                "legal/security/controls/y.yaml",
                json!({"id":"legal/security/controls/y","entity":"entity/one"}),
            ),
        ];
        rejects(
            &rows,
            &[
                (0, "/next_test_due", json!("2025-11-02")),
                (1, "/entity", json!("entity/two")),
                (1, "/control", json!("legal/security/controls/y")),
                (1, "/valid_to", json!("2025-11-02")),
                (1, "/reviewed_on", json!("2026-01-02")),
                (1, "/reviewed_by", Value::Null),
            ],
        );
    }

    #[test]
    fn preserve_late_reports_and_retroactive_filings_without_reversed_dates_or_amounts() {
        let rows = [
            (
                "regulatory-filing",
                "legal/regulatory-filings/a.yaml",
                json!({
                    "filed_on":"2026-02-10","effective_on":"2026-02-01","statutory_deadline":"2026-02-02","status":"late",
                    "retention_until":"2029-01-01","fee_amount":50,"fee_currency":"USD"
                }),
            ),
            (
                "whistleblower-report",
                "legal/whistleblower/a.yaml",
                json!({
                    "received_at":"2026-01-10","acknowledged_on":"2026-01-22","ack_deadline":"2026-01-17",
                    "responded_on":"2026-04-09","response_deadline":"2026-04-08","retention_until":"2029-01-01",
                    "retaliation_checks":[{"conducted_on":"2026-05-04"}],"summary_redacted":"private-note"
                }),
            ),
            (
                "insurance-policy",
                "legal/insurance/p.yaml",
                json!({
                    "effective_from":"2026-01-01","expires_at":"2026-12-31","deductible":100,
                    "claims":[{"claim_number":"sample","date_of_loss":"2025-12-30","reported_on":"2026-01-02","payout":0,"claim_amount":500}]
                }),
            ),
            (
                "litigation",
                "legal/litigation/a.yaml",
                json!({"opened_at":"2026-03-01","closed_at":"2026-04-08","accrued_provision":0}),
            ),
            (
                "contract",
                "legal/contracts/a.yaml",
                json!({"effective_date":"2026-01-01","expiration_date":"2026-12-31"}),
            ),
        ];
        rejects(
            &rows,
            &[
                (0, "/retention_until", json!("2025-01-01")),
                (0, "/statutory_deadline", json!("2026-02-10")),
                (0, "/fee_currency", Value::Null),
                (0, "/fee_amount", json!(-5)),
                (1, "/acknowledged_on", json!("2025-12-22")),
                (1, "/responded_on", json!("2025-12-22")),
                (1, "/retaliation_checks/0/conducted_on", json!("2025-12-22")),
                (2, "/claims/0/date_of_loss", json!("2026-02-10")),
                (2, "/claims/0/payout", json!(-1)),
                (2, "/deductible", json!(-1)),
                (3, "/closed_at", json!("2026-01-01")),
                (3, "/accrued_provision", json!(-2)),
                (4, "/expiration_date", json!("2025-12-31")),
            ],
        );
    }
}
