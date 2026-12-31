//! Data-room-only evidence. Never add these records to the general CompanyData
//! aggregate, which also feeds external-facing templates and other consumers.
use super::{Result, bail, period_to_date_range};
use crate::{error::ReportError, inventory::Snapshot};
use corpospec_types::published_roots;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, path::Path};

mod registers;

type OperatingRecords = BTreeMap<&'static str, Vec<Value>>;

// Unlike the operating roots these also serve other purposes. Only project
// expressly linked records, never their complete legacy or extension data.
const PROJECTED: &[&str] = &[
    "manifest",
    "jurisdiction-de",
    "consolidation",
    "brand-foundation",
    "option-plan",
    "legal-action-item",
    "tax-profile",
    "statutory-contribution",
    "market-sizing",
    "gtm-strategy",
    "cohort",
    "financial-model",
];

fn select(doc: &Value, fields: &[&str]) -> Map<String, Value> {
    let mut result = Map::new();
    for &field in fields {
        let value = &doc[field];
        if !value.is_null() && !value.as_array().is_some_and(Vec::is_empty) {
            result.insert(field.to_owned(), value.clone());
        }
    }
    result
}

fn projection(slug: &str, doc: &Value) -> Option<Value> {
    let (links, context): (&[&str], &[&str]) = match slug {
        "manifest" => (&["operating_model"], &["created"]),
        "jurisdiction-de" => {
            let register = &doc["handelsregister"];
            return register["incorporation_filing"].is_string().then(||json!({
                "id":doc["id"], "entity":doc["entity"],
                "handelsregister":select(register, &["first_registration","incorporation_filing"]),
            }));
        }
        "consolidation" => {
            let members: Vec<_> = doc["members"]
                .as_array()?
                .iter()
                .filter(|m| m["direct_ownership"].is_string())
                .map(|m| select(m, &["entity", "direct_ownership", "inclusion_date"]))
                .collect();
            return (!members.is_empty()).then(|| {
                json!({
                    "id":doc["id"],"parent":doc["parent"],"members":members
                })
            });
        }
        "brand-foundation" => (
            &[
                "colors_ref",
                "typography_ref",
                "logo_ref",
                "iconography_ref",
                "voice_ref",
            ],
            &["id"],
        ),
        "option-plan" => (&["pool_decision"], &["id", "entity", "effective_from"]),
        "legal-action-item" => (
            &["entity", "owner", "filing", "depends_on"],
            &["id", "status", "due_date"],
        ),
        "statutory-contribution" => (
            &["subdivision"],
            &[
                "id",
                "kind",
                "jurisdiction",
                "assessment_currency",
                "effective_year",
            ],
        ),
        "market-sizing" => (&["icps"], &["id", "as_of"]),
        "gtm-strategy" => (
            &["market_sizing", "competitive_landscape"],
            &["id", "as_of"],
        ),
        "cohort" => (
            &["product", "retention_decimals"],
            &["id", "period", "size"],
        ),
        "tax-profile" => {
            let schedules: Vec<_> = doc["contribution_schedules"]
                .as_array()?
                .iter()
                .map(|s| {
                    select(
                        s,
                        &[
                            "employer",
                            "jurisdiction",
                            "assessment_currency",
                            "effective_year",
                            "rules",
                        ],
                    )
                })
                .collect();
            return (!schedules.is_empty()).then(|| {
                json!({
                    "id": doc["id"],
                    "entity": doc["entity"],
                    "contribution_schedules": schedules,
                })
            });
        }
        "financial-model" => {
            let lines: Vec<_> = doc["revenue_breakdown"]
                .as_array()?
                .iter()
                .map(|line| {
                    json!({
                        "stream": line["stream"],
                        "amount": select(&line["amount"], &["minor", "scale", "currency"]),
                    })
                })
                .collect();
            return (!lines.is_empty()).then(|| {
                json!({
                    "id": doc["id"],
                    "entity": doc["entity"],
                    "period": select(&doc["period"], &["start", "end"]),
                    "revenue_breakdown": lines,
                })
            });
        }
        _ => return None,
    };
    let mut fields = select(doc, links);
    if fields.is_empty() {
        return None;
    }
    fields.extend(select(doc, context));
    Some(Value::Object(fields))
}

pub(crate) fn operating_records(root: &Path, period: Option<&str>) -> Result<OperatingRecords> {
    let window = period
        .map(period_to_date_range)
        .transpose()?
        .map(|(start, end)| (start.to_string(), end.to_string()));
    let mut snapshot = Snapshot::load(root).map_err(|_| {
        ReportError::msg("Cannot read data-room records. Run corpospec validate on this company.")
    })?;
    let mut result = registers::project(&snapshot, window.as_ref())?;
    // Do not expose a participation rate below the anonymity floor when
    // this appendix is requested on its own, without the metrics section.
    if snapshot.has_survey_metrics() || snapshot.documents.contains_key("engagement-survey") {
        corpospec_validate::layers::metric_observation_coverage(snapshot.records())
            .map_err(ReportError::msg)?;
    }
    for spec in published_roots().filter(|r| r.is_operating_record() || PROJECTED.contains(&r.slug))
    {
        if snapshot.inventory.roots[spec.slug].invalid > 0 {
            return bail(format!(
                "Invalid {} record. Run corpospec validate before generating this data room.",
                spec.slug
            ));
        }
        let Some(mut docs) = snapshot.documents.remove(spec.slug) else {
            continue;
        };
        if PROJECTED.contains(&spec.slug) {
            docs = docs
                .iter()
                .filter_map(|doc| projection(spec.slug, doc))
                .collect();
        } else {
            for doc in &mut docs {
                if let Some(fields) = doc.as_object_mut() {
                    fields.remove("custom");
                    if spec.slug == "metric-observation"
                        && fields
                            .get("calculation")
                            .is_some_and(|c| c == "survey_response_rate")
                    {
                        fields.remove("evidence");
                    }
                }
            }
        }
        if let Some((lo, hi)) = &window {
            docs.retain_mut(|doc| in_window(spec.slug, doc, lo, hi));
        }
        // Keep the physical ledger in replay order even when IDs sort differently.
        if spec.slug == "stock-movement" {
            docs.sort_by(|a, b| {
                a["entity"]
                    .as_str()
                    .cmp(&b["entity"].as_str())
                    .then_with(|| a["date"].as_str().cmp(&b["date"].as_str()))
                    .then_with(|| a["sequence"].as_u64().cmp(&b["sequence"].as_u64()))
            });
        } else if spec.slug == "execution" {
            docs.sort_by(|a, b| a["completed_on"].as_str().cmp(&b["completed_on"].as_str()));
        }
        if !docs.is_empty() {
            result.insert(spec.slug, docs);
        }
    }
    // The local scope review is a singleton. Do not list the manifest's
    // link to a review whose effective date falls after the selected period.
    if window.is_some() && !result.contains_key("company-model") {
        result.remove("manifest");
    }
    Ok(result)
}

// Complete measured intervals and dated events belong to one window.
// Ongoing agreements follow overlap semantics. Undated catalogues remain
// visible as context. Filtering selects records, not historical revisions.
fn in_window(slug: &str, v: &mut Value, lo: &str, hi: &str) -> bool {
    let during = |stamp: &Value| stamp.as_str().is_some_and(|day| lo <= day && day <= hi);
    let active = |start: &Value, end: &Value| {
        start.as_str().is_none_or(|day| day <= hi) && end.as_str().is_none_or(|day| day >= lo)
    };
    // Revocation, withdrawal and retirement are exclusive. Test the first
    // date that could qualify, including any approval or activation delay.
    let effective = |start: &Value, approved: &Value, through: &Value, stop: &Value| {
        let first = lo
            .max(start.as_str().unwrap_or(lo))
            .max(approved.as_str().unwrap_or(lo));
        first <= hi
            && through.as_str().is_none_or(|day| first <= day)
            && stop.as_str().is_none_or(|day| first < day)
    };
    let complete = |v: &Value| during(&v["period_start"]) && during(&v["period_end"]);
    // All supported windows (year, quarter and month) lie in one calendar year.
    let in_year = |v: &Value| {
        v["effective_year"]
            .as_i64()
            .is_some_and(|year| lo.get(..4).and_then(|s| s.parse::<i64>().ok()) == Some(year))
    };
    match slug {
        "manifest" => v["created"].as_str().is_some_and(|day| day <= hi),
        "jurisdiction-de" => during(&v["handelsregister"]["first_registration"]),
        "consolidation" => v["members"].as_array_mut().is_some_and(|members| {
            members.retain(|m| during(&m["inclusion_date"]));
            !members.is_empty()
        }),
        "brand-foundation" => true,
        "option-plan" => v["effective_from"].as_str().is_some_and(|day| day <= hi),
        "legal-action-item" => v["due_date"].is_null() || during(&v["due_date"]),
        "tax-profile" => v["contribution_schedules"]
            .as_array_mut()
            .is_some_and(|schedules| {
                schedules.retain(in_year);
                !schedules.is_empty()
            }),
        "statutory-contribution" => in_year(v),
        "cohort" => during(&v["period"]),
        "financial-model" => during(&v["period"]["start"]) && during(&v["period"]["end"]),
        "metric-snapshot" => {
            if v["values"].is_array() {
                during(&v["recorded_at"])
            } else {
                during(&v["date"]) && (v["as_of"].is_null() || during(&v["as_of"]))
            }
        }
        "metric-observation" => during(&v["start"]) && during(&v["end"]),
        "impact-observation" => complete(v),
        "subscription" => {
            let has_period = v
                .get_mut("periods")
                .and_then(Value::as_array_mut)
                .is_some_and(|periods| {
                    periods.retain(|p| during(&p["start"]) && during(&p["end"]));
                    !periods.is_empty()
                });
            let has_decision = v
                .get_mut("events")
                .and_then(Value::as_array_mut)
                .is_some_and(|events| {
                    events.retain(|e| during(&e["effective_on"]));
                    !events.is_empty()
                });
            has_decision || has_period
        }
        "trade-order" => during(&v["ordered_on"]),
        "integration-run" => during(&v["finished_on"]),
        "stock-movement" => during(&v["date"]),
        "customer-return" => {
            // Include the preceding custody trail for a hold carried into
            // this period, while omitting later dispositions and requests.
            if !active(&v["opened_on"], &v["closed_on"]) {
                return false;
            }
            if let Some(events) = v.get_mut("events").and_then(Value::as_array_mut) {
                events.retain(|e| e["date"].as_str().is_some_and(|date| date <= hi));
            }
            if let Some(map) = v.as_object_mut() {
                if !map
                    .get("claim")
                    .and_then(|c| c["requested_on"].as_str())
                    .is_some_and(|date| date <= hi)
                {
                    map.remove("claim");
                }
                if !map
                    .get("closed_on")
                    .and_then(Value::as_str)
                    .is_some_and(|date| date <= hi)
                {
                    map.remove("closed_on");
                }
            }
            true
        }
        "execution" => during(&v["completed_on"]),
        "service-series" => {
            // Period reports show the booking or a dated session outcome.
            // Undated aggregate execution links stay in the full appendix.
            let booked = during(&v["booked_on"]);
            if !v["booked_on"].as_str().is_some_and(|date| date <= hi) {
                return false;
            }
            if let Some(bookings) = v.get_mut("bookings").and_then(Value::as_array_mut) {
                if booked {
                    for booking in bookings {
                        if let Some(row) = booking.as_object_mut() {
                            row.remove("execution");
                        }
                    }
                } else {
                    bookings.clear();
                }
            }
            if let Some(sessions) = v.get_mut("sessions").and_then(Value::as_array_mut) {
                sessions.retain_mut(|s| {
                    if !s["scheduled_on"].as_str().is_some_and(|date| date <= hi) {
                        return false;
                    }
                    let delivery = during(&s["delivery"]["recorded_on"]);
                    let cancellation = during(&s["cancellation"]["cancelled_on"]);
                    // If the date is still unknown, show a slot ending in
                    // this month without attributing a later delivery.
                    let ends_in_period = s["ends_at"]
                        .as_str()
                        .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                        .is_some_and(|stamp| {
                            let date = stamp.naive_utc().date().to_string();
                            lo <= date.as_str() && date.as_str() <= hi
                        });
                    let prior_cancel = s["cancellation"]["cancelled_on"]
                        .as_str()
                        .is_some_and(|d| d < lo);
                    if let Some(row) = s.as_object_mut() {
                        if !delivery {
                            row.remove("delivery");
                        }
                        if !cancellation {
                            row.remove("cancellation");
                        }
                    }
                    delivery || cancellation || (ends_in_period && !prior_cancel)
                });
                booked || !sessions.is_empty()
            } else {
                booked
            }
        }
        "payroll-batch" => during(&v["pay_date"]),
        "approval-decision" => during(&v["decided_on"]),
        "settlement" => during(&v["value_date"]),
        "publication" => {
            if let Some(values) = v.get_mut("measurements").and_then(Value::as_array_mut) {
                values.retain(complete);
            }
            let stamp = if v["published_on"].is_null() {
                &v["scheduled_for"]
            } else {
                &v["published_on"]
            };
            during(stamp)
        }
        "item-revision" => active(&v["effective_from"], &v["effective_to"]),
        "offer" => active(&v["valid_from"], &v["valid_to"]),
        "ownership-link" | "work-assignment" | "leave-policy" => {
            active(&v["effective_from"], &v["effective_through"])
        }
        "delegation" => effective(
            &v["effective_from"],
            &Value::Null,
            &v["effective_through"],
            &v["revoked_on"],
        ),
        "cash-account" => active(&v["opened"], &v["closed"]),
        "agreement-obligation" => active(&v["effective_from"], &v["closed_on"]),
        "brand-use" => effective(
            &v["valid_from"],
            &v["approved_on"],
            &v["valid_until"],
            &v["withdrawn_on"],
        ),
        "publication-outlet" => active(&v["opened_on"], &v["closed_on"]),
        "knowledge-term" => effective(
            &v["effective_from"],
            &Value::Null,
            &Value::Null,
            &v["retired_on"],
        ),
        "retention-action" => active(&v["triggered_on"], &v["completion"]["completed_on"]),
        "company-model" | "market-sizing" | "gtm-strategy" => {
            v["as_of"].as_str().is_some_and(|day| day <= hi)
        }
        "location" | "integration-binding" => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testenv::examples_root;
    use std::collections::BTreeSet;
    #[test]
    fn recurring_service_dates_separate_effective_decisions_and_completed_intervals() {
        let root = examples_root().join("acme");
        let records = operating_records(&root, Some("2026-03")).unwrap();
        let subs = &records["subscription"];
        assert_eq!(subs.len(), 3);
        for sub in subs {
            let decisions = sub["events"].as_array().unwrap();
            assert_eq!(decisions.len(), 1);
            assert_eq!(decisions[0]["action"], "activate");
            assert_eq!(sub["periods"][0]["recorded_on"], "2026-04-01");
        }
        let records = operating_records(&root, Some("2026-04")).unwrap();
        let decisions = &records["subscription"];
        assert_eq!(decisions.len(), 3);
        assert!(
            decisions.iter().all(
                |d| d["periods"] == json!([]) && d["events"][0]["effective_on"] == "2026-04-01"
            )
        );
        assert!(
            !operating_records(&root, Some("2026-05"))
                .unwrap()
                .contains_key("subscription")
        );
    }
    #[test]
    fn registered_operating_records_are_loaded_without_extensions() {
        let mut observed = BTreeSet::new();
        for company in [
            "acme",
            "forge",
            "creator-acme",
            "swim",
            "studio",
            "fieldwork",
            "roastery",
            "relay",
        ] {
            let groups = operating_records(&examples_root().join(company), None).unwrap();
            for (slug, docs) in groups {
                assert!(!docs.is_empty() && docs.iter().all(|d| d.get("custom").is_none()));
                observed.insert(slug);
            }
        }
        assert_eq!(
            observed,
            published_roots()
                .filter(|r| r.is_operating_record())
                .map(|r| r.slug)
                .chain(PROJECTED.iter().copied())
                .chain(registers::ROOTS.iter().copied())
                .collect()
        );
    }

    #[test]
    fn link_projections_require_opt_in_and_discard_other_fields() {
        for &slug in PROJECTED {
            let legacy = json!({
                "id":"some/record","custom":{"marker":1},"note":"private",
                "depends_on":[],"retention_decimals":null,"icps":[],
                "competitive_landscape":[],"contribution_schedules":[],
            });
            assert!(projection(slug, &legacy).is_none(), "{slug}");
        }
        let cohort = json!({"id":"metrics/cohorts/x","retention_decimals":0,"retention":[1]});
        assert_eq!(
            projection("cohort", &cohort).unwrap(),
            json!({
                "id":"metrics/cohorts/x", "retention_decimals":0,
            })
        );
        let statement = json!({
            "id":"financials/actuals/t","entity":"entity/x",
            "period":{"start":"2026-03-01","end":"2026-03-31","extra":"marker"},
            "custom":{"extra":"marker"},"balance_sheet":{"extra":"marker"},
            "revenue_breakdown":[{"stream":"creator/revenue-streams/x","extra":"marker",
                "amount":{"minor":1000,"currency":"USD","scale":2,"extra":"marker"}}],
        });
        let projected = projection("financial-model", &statement).unwrap();
        assert_eq!(projected["revenue_breakdown"][0]["amount"]["minor"], 1000);
        assert!(!projected.to_string().contains("marker"));
    }

    #[test]
    fn linked_schedules_filter_each_year_independently() {
        let mut profile = json!({"contribution_schedules":[
            {"effective_year":2025},{"effective_year":2026},{"effective_year":2027}
        ]});
        assert!(in_window(
            "tax-profile",
            &mut profile,
            "2026-04-01",
            "2026-04-30"
        ));
        assert_eq!(
            profile["contribution_schedules"],
            json!([{"effective_year":2026}])
        );
        assert!(!in_window(
            "tax-profile",
            &mut profile,
            "2025-01-01",
            "2025-12-31"
        ));
    }

    #[test]
    fn active_records_respect_approval_and_exclusive_stop_dates() {
        let selected = |slug: &str, v: &mut Value| in_window(slug, v, "2026-04-01", "2026-04-30");
        let mut term = json!({"effective_from":"2026-01-01","retired_on":"2026-04-01"});
        assert!(!selected("knowledge-term", &mut term));
        let mut grant = json!({"valid_from":"2026-01-01","approved_on":"2026-05-01"});
        assert!(!selected("brand-use", &mut grant));
        grant["approved_on"] = json!("2026-04-30");
        assert!(selected("brand-use", &mut grant));
        grant["withdrawn_on"] = json!("2026-04-30");
        assert!(!selected("brand-use", &mut grant));
        let mut delegation = json!({"effective_from":"2026-04-05","revoked_on":"2026-04-05"});
        assert!(!selected("delegation", &mut delegation));
    }

    #[test]
    fn return_window_stops_at_the_last_known_custody_event() {
        let root = examples_root().join("forge");
        let june = operating_records(&root, Some("2026-06")).unwrap();
        let mut v = june["customer-return"][0].clone();
        assert_eq!(v["events"].as_array().unwrap().len(), 3);
        assert!(in_window(
            "customer-return",
            &mut v,
            "2026-06-11",
            "2026-06-11"
        ));
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        assert!(v["closed_on"].is_null() && v["claim"].is_null());
        for month in ["2026-05", "2026-07"] {
            assert!(
                !operating_records(&root, Some(month))
                    .unwrap()
                    .contains_key("customer-return")
            );
        }
    }

    #[test]
    fn series_period_filters_registers_cancellations_and_late_results_individually() {
        let root = examples_root().join("swim");
        let march = operating_records(&root, Some("2026-03")).unwrap();
        let issuances = &march["service-series"];
        assert_eq!(issuances.len(), 2);
        assert!(issuances.iter().all(|v| v["sessions"] == json!([])));
        assert!(
            !serde_json::to_string(issuances)
                .unwrap()
                .contains("operations/executions/club")
        );
        let april = operating_records(&root, Some("2026-04")).unwrap();
        let classes = &april["service-series"];
        assert!(classes.iter().all(|v|v["sessions"].as_array().unwrap().len()==4 && v["bookings"]==json!([])));
        let april = serde_json::to_string(classes).unwrap();
        assert!(april.contains("2026-04-18-roster"));
        assert!(!april.contains("2026-05-16"));
        let mut row = json!({"booked_on":"2026-03-16","sessions":[{
            "scheduled_on":"2026-03-16","ends_at":"2026-05-01T00:15:00+01:00",
            "delivery":{"recorded_on":"2026-05-04","evidence":"evidence/withhold"}
        }]});
        assert!(in_window(
            "service-series",
            &mut row,
            "2026-04-01",
            "2026-04-30"
        ));
        assert_eq!(row["sessions"].as_array().unwrap().len(), 1);
        assert!(!row.to_string().contains("withhold"));
        let june = operating_records(&root, Some("2026-06")).unwrap();
        assert!(!june.contains_key("service-series"));
    }

    #[test]
    fn operating_records_respect_period_and_decimal_shapes() {
        let root = examples_root().join("forge");
        let april = operating_records(&root, Some("2026-04")).unwrap();
        assert_eq!(april["trade-order"].len(), 2);
        assert!(!april.contains_key("execution"));
        let may = operating_records(&root, Some("2026-05")).unwrap();
        assert_eq!(may["execution"].len(), 4);
        assert_eq!(may["stock-movement"][0]["kind"], "opening");
        assert_eq!(may["stock-movement"][1]["kind"], "receive");
        assert_eq!(may["stock-movement"][2]["kind"], "consume");
        assert!(!may.contains_key("trade-order"));
        assert_eq!(may["metric-observation"][0]["value"]["units"], 965);
        assert_eq!(may["metric-observation"][0]["value"]["scale"], 1);
    }
}
