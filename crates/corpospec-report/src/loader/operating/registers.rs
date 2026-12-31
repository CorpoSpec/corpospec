//! Additional data-room registers. Keep a positive list at every object
//! boundary. Counts and presence flags replace connector and file locations.
use super::{OperatingRecords, Result, Snapshot, Value, bail, json, select};
use chrono::{DateTime, Utc};

pub(super) const ROOTS: &[&str] = &[
    "workforce-entry",
    "bank-account",
    "cash-position",
    "board",
    "control",
    "privacy-classification",
    "integration",
    "sponsorship",
    "video",
    "brand-voice",
    "brand-asset-catalog",
    "brand-iconography",
    "brand-photography",
    "product-lifecycle",
    "product-aso",
    "product-localization",
    "product-platform-config",
    "product-feature-flags",
];

fn rows(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn columns(v: &Value, fields: &[&str]) -> Value {
    Value::Array(
        rows(v)
            .iter()
            .map(|r| Value::Object(select(r, fields)))
            .collect(),
    )
}

// String-valued settings can contain deployment details.
fn flag(value: &Value) -> Value {
    if value.is_boolean() || value.is_number() {
        value.clone()
    } else if value.is_null() {
        json!("unset")
    } else {
        json!("text withheld")
    }
}

fn register(slug: &str, doc: &Value) -> Option<Value> {
    let mut result = Value::Object(select(doc, &["id", "entity", "product"]));
    let out = result.as_object_mut()?;
    let mut keep = |fields: &[&str]| out.extend(select(doc, fields));
    match slug {
        "board" => {
            keep(&["name", "as_of"]);
            result["members"] = columns(&doc["members"], &["role", "appointed", "term_end_date"]);
        }
        "control" => keep(&["control_id", "catalog", "title", "status", "last_assessed"]),
        "privacy-classification" => {
            keep(&[
                "as_of",
                "coppa",
                "gdpr_kids",
                "gdpr_k_minimum_age",
                "app_store_content_rating",
                "admob_category_filter",
                "policy",
                "related_decisions",
            ]);
            let gate = &doc["age_gate"];
            if gate.is_object() {
                result["age_gate"] = Value::Object(select(
                    gate,
                    &["minimum_age", "gated_surfaces", "failure_behaviour"],
                ));
                // Each method permits different details. The schema allows
                // extra keys on individual alternatives, so never copy a
                // sibling's fields or a provider's free-form label.
                let method = &gate["verification"];
                let mut summary = Value::Object(select(method, &["kind"]));
                let detail = match method["kind"].as_str() {
                    Some("third-party-estimation") => Some("provider"),
                    Some("parental-consent") => Some("flow"),
                    _ => None,
                };
                if let Some(key) = detail {
                    summary[key] =
                        json!(method[key].as_str().is_some_and(|s| !s.trim().is_empty()));
                }
                result["age_gate"]["verification"] = summary;
            }
        }
        "integration" => {
            let count = rows(&doc["secret_bindings"]).len();
            let kind = &doc["typed_config"]["kind"];
            let endpoint = doc["input_port"]["endpoint"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty());
            if kind.is_null() && count == 0 && !endpoint {
                return None;
            }
            keep(&["name", "status"]);
            result["connector_kind"] = kind.clone();
            result["bindings"] = json!(count);
            result["endpoint"] = json!(endpoint);
        }
        "bank-account" => {
            result["accounts"] = columns(
                &doc["accounts"],
                &["name", "currency", "type", "status", "opened", "closed"],
            );
        }
        "cash-position" => {
            keep(&[
                "as_of",
                "generated_at",
                "runway_months_at_position",
                "trial_balance",
                "journal_entries",
            ]);
            result["total_by_currency"] =
                columns(&doc["total_by_currency"], &["amount", "currency"]);
            for key in ["total_reporting_currency", "restricted_cash_total"] {
                if doc[key].is_object() {
                    result[key] = Value::Object(select(&doc[key], &["amount", "currency"]));
                }
            }
        }
        "video" => {
            if doc["privacy_status"] != "public" || doc["upload_status"] != "processed" {
                return None;
            }
            let stamp = |v: &Value| DateTime::parse_from_rfc3339(v.as_str()?).ok();
            let published = stamp(&doc["published_at"])?;
            let observed = stamp(&doc["provenance"]["synced_at"])?;
            if observed < published {
                return None;
            }
            keep(&["channel", "title", "has_paid_product_placement"]);
            result["published_at"] = json!(published.with_timezone(&Utc).date_naive());
            result["synced_at"] = json!(observed.with_timezone(&Utc).date_naive());
            // Preserve all digits across Typst's JSON number conversion.
            result["view_count"] = json!(doc["statistics"]["view_count"].as_u64()?.to_string());
        }
        "sponsorship" => {
            keep(&["channel", "title", "status", "associated_revenue_stream"]);
            result["deal_value"] =
                Value::Object(select(&doc["deal_value"], &["amount", "currency"]));
            result["period"] = Value::Object(select(&doc["period"], &["type", "start", "end"]));
            result["linked_videos"] = json!(rows(&doc["associated_videos"]).len());
        }
        "brand-voice" => {
            result["dimensions"] = columns(&doc["dimensions"], &["name", "definition"]);
        }
        "brand-asset-catalog" => {
            result["assets"] = Value::Array(
                rows(&doc["assets"])
                    .iter()
                    .map(|asset| {
                        let mut a = Value::Object(select(asset, &["slug", "role"]));
                        a["kind"] = asset["kind"]["kind"].clone();
                        a["used_in"] = json!(rows(&asset["used_in"]).len());
                        a["file_ref"] = json!(asset["file_ref"].is_string());
                        a
                    })
                    .collect(),
            );
        }
        "brand-iconography" => {
            keep(&["name", "color_usage", "anti_patterns"]);
            result["grid"] = Value::Object(select(
                &doc["grid"],
                &["base_size_px", "padding_px", "keyline_shapes"],
            ));
            result["variants"] = columns(
                &doc["variants"],
                &[
                    "slug",
                    "name",
                    "weight",
                    "style",
                    "stroke_width_px",
                    "corner_radius_px",
                    "use_cases",
                ],
            );
            result["source_files"] = json!(rows(&doc["source_files"]).len());
        }
        "brand-photography" => {
            keep(&[
                "name",
                "style",
                "subject_matter",
                "color_treatment",
                "prohibited",
            ]);
            result["composition_rules"] =
                columns(&doc["composition_rules"], &["rule", "rationale"]);
            result["sample_assets"] = json!(rows(&doc["sample_assets"]).len());
        }
        "product-lifecycle" => {
            keep(&["mode", "wind_down_checklist"]);
            let mut milestones = Vec::new();
            for milestone in rows(&doc["milestones"]) {
                let mut m = Value::Object(select(milestone, &["name", "date", "description"]));
                m["flag_flips"] = Value::Array(
                    rows(&milestone["flag_flips"])
                        .iter()
                        .map(|f| json!({"flag":f["flag"],"to_value":flag(&f["to_value"])}))
                        .collect(),
                );
                m["integration_toggles"] = columns(
                    &milestone["integration_toggles"],
                    &["integration", "status"],
                );
                milestones.push(m);
            }
            result["milestones"] = Value::Array(milestones);
        }
        "product-feature-flags" => {
            result["flags"] = Value::Array(rows(&doc["flags"]).iter().map(|flag_row| {
                let mut f = Value::Object(select(flag_row,&["name","effective_date","consumers"]));
                f["current_value"] = flag(&flag_row["current_value"]);
                f["default_value"] = flag(&flag_row["default_value"]);
                f["kill_switch_for"] = json!(rows(&flag_row["kill_switch_for"]).len());
                if let Some(backend) = flag_row.get("backend").filter(|b| b.is_object()) {
                    f["backend"] = json!({"kind":backend["kind"],"table":backend["table"].is_string()});
                }
                f
            }).collect());
        }
        "product-aso" => {
            for key in ["app_store", "play_store"] {
                let listing = &doc[key];
                if listing.is_object() {
                    result[key] = Value::Object(select(
                        listing,
                        &[
                            "name",
                            "subtitle",
                            "short_description",
                            "full_description",
                            "category",
                            "keywords",
                            "age_rating",
                            "content_rating",
                            "territories",
                            "promotional_text",
                        ],
                    ));
                    result[key]["screenshots"] = json!(rows(&listing["screenshots"]).len());
                    result[key]["feature_graphic"] = json!(listing["feature_graphic"].is_string());
                }
            }
        }
        "product-localization" => {
            keep(&["default_language"]);
            result["locales"] = Value::Array(
                rows(&doc["locales"])
                    .iter()
                    .map(|locale| {
                        let mut l = Value::Object(select(
                            locale,
                            &[
                                "code",
                                "native_name",
                                "scope",
                                "rtl",
                                "completeness_pct",
                                "script",
                            ],
                        ));
                        l["source_path"] = json!(locale["source_path"].is_string());
                        l
                    })
                    .collect(),
            );
        }
        "product-platform-config" => {
            for key in ["ios", "android", "web"] {
                let cfg = &doc[key];
                if cfg.is_object() {
                    result[key] = Value::Object(select(cfg, &["splash_color"]));
                    for attr in ["adaptive_icons", "url_scheme"] {
                        if cfg[attr].is_string() {
                            result[key][attr] = json!(true);
                        }
                    }
                    for attr in ["deep_links", "universal_links"] {
                        result[key][attr] = json!(rows(&cfg[attr]).len());
                    }
                }
            }
        }
        _ => return None,
    }
    Some(result)
}

fn in_window(slug: &str, doc: &mut Value, lo: &str, hi: &str) -> bool {
    let through = |v: &Value| v.as_str().is_none_or(|s| s <= hi);
    let during = |v: &Value| v.as_str().is_some_and(|s| (lo..=hi).contains(&s));
    match slug {
        "cash-position" => during(&doc["as_of"]),
        "video" => during(&doc["synced_at"]),
        "sponsorship" => {
            let period = &doc["period"];
            during(&period["start"])
                && match period["end"].as_str() {
                    Some(end) => period["start"].as_str().is_some_and(|start| {
                        start <= end
                            && end <= hi
                            && (period["type"] == "duration"
                                || (period["type"] == "instant" && start == end))
                    }),
                    None => period["type"] == "instant",
                }
        }
        "board" => {
            if !through(&doc["as_of"]) {
                return false;
            }
            if let Some(members) = doc["members"].as_array_mut() {
                members.retain(|member| {
                    let appointed = member["appointed"].as_str();
                    let end = member["term_end_date"].as_str();
                    through(&member["appointed"])
                        && end.is_none_or(|last| {
                            last >= lo && appointed.is_none_or(|date| date <= last)
                        })
                });
            }
            true
        }
        "privacy-classification" => through(&doc["as_of"]),
        "control" => through(&doc["last_assessed"]),
        "product-lifecycle" => doc["milestones"].as_array_mut().is_some_and(|items| {
            items.retain(|m| during(&m["date"]));
            !items.is_empty()
        }),
        "product-feature-flags" => doc["flags"].as_array_mut().is_some_and(|items| {
            items.retain(|f| through(&f["effective_date"]));
            !items.is_empty()
        }),
        "bank-account" => doc["accounts"].as_array_mut().is_some_and(|items| {
            items.retain(|a| {
                through(&a["opened"]) && a["closed"].as_str().is_none_or(|end| end >= lo)
            });
            !items.is_empty()
        }),
        _ => true, // Undated registers describe current settings.
    }
}

// The private appendix counts starts by employer. One row per employer
// bounds the projection independently of the size of its checklist.
// Without a reporting period, show all recorded completions. Never
// synthesize a current readiness state for an undated PDF.
fn workforce(snapshot: &Snapshot, window: Option<&(String, String)>) -> Result<Vec<Value>> {
    use corpospec_validate::layers::workforce_entry::{Timing, review};
    use std::collections::BTreeMap;

    if !snapshot.documents.contains_key("workforce-entry") {
        return Ok(Vec::new());
    }
    let (lo, hi) = window.map_or(("0001-01-01", "9999-12-31"), |(lo, hi)| {
        (lo.as_str(), hi.as_str())
    });
    let review = review(snapshot.records(), hi, None).map_err(|_| {
        crate::error::ReportError::msg(
            "Check the appointment records before generating the data room.",
        )
    })?;
    let mut groups = BTreeMap::<String, [usize; 5]>::new();
    for row in review.entries {
        if !(lo..=hi).contains(&row.starts_on.to_string().as_str()) {
            continue;
        }
        let group = groups.entry(row.entity).or_default();
        group[0] += usize::from(row.requisition.is_some());
        group[1] += usize::from(row.requisition.is_none());
        group[2] += row.tasks.len();
        group[3] += row.completed;
        group[4] += row
            .tasks
            .iter()
            .filter(|t| t.timing == Timing::CompletedLate)
            .count();
    }
    Ok(groups
        .into_iter()
        .map(|(employer, [posted, direct, required, completed, late])| {
            json!({
                "id":employer,"requisition":posted,"direct":direct,"required":required,
                "completed":completed,"completed_late":late,"through":window.map(|(_,hi)|hi),
            })
        })
        .collect())
}

pub(super) fn project(
    snapshot: &Snapshot,
    window: Option<&(String, String)>,
) -> Result<OperatingRecords> {
    let mut result = OperatingRecords::new();
    for &slug in ROOTS {
        if snapshot.inventory.roots[slug].invalid > 0 {
            return bail(format!(
                "Invalid {slug} record. Run corpospec validate before generating this data room."
            ));
        }
    }
    let hires = workforce(snapshot, window)?;
    if !hires.is_empty() {
        result.insert("workforce-entry", hires);
    }
    for (path, doc) in snapshot.records() {
        let Some(spec) = corpospec_types::root_for_path(path) else {
            continue;
        };
        let slug = spec.slug;
        if !ROOTS.contains(&slug) {
            continue;
        }
        let Some(mut item) = register(slug, doc) else {
            continue;
        };
        if let Some((lo, hi)) = window
            && !in_window(slug, &mut item, lo, hi)
        {
            continue;
        }
        if slug == "cash-position" && !corpospec_validate::integrity::matches(doc) {
            return bail("Invalid cash-position content hash. Run corpospec validate.");
        }
        // Several product registers predate required IDs.
        if item["id"].is_null() {
            item["id"] = json!(path);
        }
        result.entry(slug).or_default().push(item);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_aggregated_without_personal_details_and_stop_at_the_cutoff() {
        let acme = Snapshot::load(&crate::testenv::examples_root().join("acme")).unwrap();
        let at = |lower: &str, upper: &str| {
            workforce(&acme, Some(&(lower.into(), upper.into()))).unwrap()
        };
        assert_eq!(
            at("2026-01-01", "2026-01-26"),
            vec![json!({
                "id":"entity/acme-corp","requisition":1,"direct":0,"required":4,"completed":2,"completed_late":0,"through":"2026-01-26"
            })]
        );
        assert!(at("2026-03-01", "2026-03-31").is_empty());
        assert_eq!(
            at("2026-04-01", "2026-04-30"),
            vec![json!({
                "id":"entity/acme-eu-gmbh","requisition":0,"direct":1,"required":2,"completed":2,"completed_late":0,"through":"2026-04-30"
            })]
        );
        let all = workforce(&acme, None).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0]["completed_late"], 1);
        assert_eq!(all[0]["completed"], 4);
    }

    #[test]
    fn association_and_snapshot_have_distinct_time_boundaries() {
        let included = |slug, doc: &mut Value| in_window(slug, doc, "2026-09-01", "2026-09-30");
        let mut campaign = json!({"period":{"type":"duration","start":"2026-09-01"}});
        assert!(!included("sponsorship", &mut campaign));
        campaign["period"]["end"] = json!("2026-09-30");
        assert!(included("sponsorship", &mut campaign));
        campaign["period"]["type"] = json!("instant");
        assert!(!included("sponsorship", &mut campaign));
        campaign["period"]["end"] = json!("2026-09-01");
        assert!(included("sponsorship", &mut campaign));
        campaign["period"]["end"] = Value::Null;
        assert!(included("sponsorship", &mut campaign));
        campaign["period"]["type"] = json!("duration");
        campaign["period"]["end"] = json!("2026-10-01");
        assert!(!included("sponsorship", &mut campaign));
        let mut video = json!({
            "privacy_status":"public", "upload_status":"processed",
            "published_at":"2026-09-01T10:00:00Z",
            "statistics":{"view_count":0},
            "provenance":{"synced_at":"2026-10-01T00:10:00+02:00"}
        });
        let mut snapshot = register("video", &video).unwrap();
        assert_eq!(snapshot["view_count"], "0");
        assert!(included("video", &mut snapshot));
        video["provenance"]["synced_at"] = json!("2026-09-30T23:59:59-01:00");
        assert!(!included("video", &mut register("video", &video).unwrap()));
        video["provenance"]["synced_at"] = json!("2026-08-31T23:59:59Z");
        assert!(register("video", &video).is_none());
    }

    #[test]
    fn future_board_seats_and_closed_accounts_do_not_enter_the_window() {
        let mut board = json!({"members":[
            {"appointed":"2026-03-31"},
            {"appointed":"2026-04-01"},
            {"appointed":"2025-01-01","term_end_date":"2026-02-28"},
            {"appointed":"2025-02-01","term_end_date":"2026-03-01"},
            {"appointed":"2026-03-12","term_end_date":"2026-03-10"}
        ]});
        assert!(in_window("board", &mut board, "2026-03-01", "2026-03-31"));
        assert_eq!(board["members"].as_array().unwrap().len(), 2);
        assert_eq!(board["members"][1]["term_end_date"], "2026-03-01");
        let mut bank = json!({"accounts":[{"opened":"2026-04-01"},{"closed":"2026-02-28"}]});
        assert!(!in_window(
            "bank-account",
            &mut bank,
            "2026-03-01",
            "2026-03-31"
        ));
    }
}
