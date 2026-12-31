use super::{Row, errors, json};
use serde_json::Value;

fn pipeline() -> Vec<Row> {
    vec![
        (
            "customer",
            "commercial/customers/loom.yaml",
            json!({
                "id":"market/customers/mill","status":"active","onboarded_at":"2026-03-15"
            }),
        ),
        (
            "opportunity",
            "commercial/opportunities/hall.yaml",
            json!({
                "id":"market/deals/mill","account":"commercial/customers/loom","stage":"closed_won",
                "created_at":"2026-02-20","close_date":"2026-03-01","closed_at":"2026-03-12",
                "probability":1,"amount":96000
            }),
        ),
        (
            "lead",
            "commercial/leads/mill.yaml",
            json!({
                "stage":"converted","created_at":"2026-02-10","converted_opportunity":"market/deals/mill"
            }),
        ),
        (
            "opportunity",
            "commercial/opportunities/new.yaml",
            json!({
                "id":"market/deals/second","account":"market/customers/mill","stage":"proposal","source":"expansion",
                "created_at":"2026-05-01","close_date":"2026-06-15","probability":0.45,"amount":24000
            }),
        ),
    ]
}

fn rejects(rows: &[Row], changes: &[(usize, &str, Value)]) {
    assert!(errors(rows).is_empty(), "{:?}", errors(rows));
    for (i, key, invalid) in changes {
        let mut bad = rows.to_vec();
        bad[*i].2[*key] = invalid.clone();
        let found = errors(&bad);
        assert!(
            found.iter().any(|e| e.contains(rows[*i].1)),
            "{i} {key} {invalid}: {found:?}"
        );
    }
}

#[test]
fn current_stage_and_actuals_must_agree_without_inventing_a_close() {
    let mut rows = pipeline();
    rejects(
        &rows,
        &[
            (0, "churned_at", json!("2026-03-14")),
            (1, "probability", json!(0.999)),
            (1, "loss_reason", json!("price")),
            (1, "closed_at", json!("2026-02-19")),
            (2, "created_at", json!("2026-02-21")),
            (3, "closed_at", json!("2026-05-01")),
            (3, "close_date", json!("2026-04-30")),
            (3, "amount", json!(-1)),
            (3, "probability", json!(-0.1)),
            (3, "probability", json!(1.1)),
            (3, "loss_reason", json!("no_budget")),
        ],
    );
    // Imported wins may lack the closure date. Targets and later closes differ.
    rows[1].2.as_object_mut().unwrap().remove("closed_at");
    rows[3].2["stage"] = json!("closed_lost");
    rows[3].2["loss_reason"] = json!("price");
    rows[3].2["probability"] = json!(0);
    rejects(&rows, &[(3, "probability", json!(1))]);
    rows[3].2["stage"] = json!("disqualified");
    rows[3].2["loss_reason"] = Value::Null;
    assert!(errors(&rows).is_empty());
}

#[test]
fn conversion_links_allow_aliases_and_multiple_contacts_but_never_shadowed_evidence() {
    let mut rows = pipeline();
    let mut second = rows[2].2.clone();
    second["converted_opportunity"] = json!("commercial/opportunities/hall");
    rows.push(("lead", "commercial/leads/second.yaml", second));
    rejects(
        &rows,
        &[
            (1, "account", json!("commercial/customers")),
            (1, "account", json!("market/deals/second")),
            (2, "converted_opportunity", json!("market/customers/mill")),
        ],
    );
    for (claim, path) in [
        ("commercial/opportunities/hall", rows[4].1),
        ("commercial/customers/loom", rows[1].1),
    ] {
        let mut shadowed = rows.clone();
        shadowed.push((
            "customer",
            "commercial/customers/other.yaml",
            json!({"id":claim}),
        ));
        for _ in 0..2 {
            assert!(errors(&shadowed).iter().any(|e| e.contains(path)));
            shadowed.reverse();
        }
    }
    rows[3].2["account"] = json!("partner:market/buyer");
    assert!(errors(&rows).is_empty());
}

#[test]
fn incomplete_contacts_do_not_need_scores_or_outcome_dates() {
    let mut enquiry = [(
        "lead",
        "commercial/leads/enquiry.yaml",
        json!({
            "stage":"inquiry","created_at":"2026-03-15"
        }),
    )];
    rejects(
        &enquiry,
        &[
            (0, "last_contacted_at", json!("2026-03-16")),
            (0, "stage", json!("disqualified")),
            (0, "stage", json!("converted")),
            (0, "qualification_score", json!(101)),
        ],
    );
    enquiry[0].2["stage"] = json!("contacted");
    enquiry[0].2["last_contacted_at"] = json!("2026-03-15");
    rejects(&enquiry, &[(0, "last_contacted_at", json!("2026-03-14"))]);
}

fn health() -> Vec<Row> {
    vec![
        (
            "customer",
            "commercial/customers/acme.yaml",
            json!({
                "id":"market/buyer","onboarded_at":"2024-02-29"
            }),
        ),
        (
            "customer-health",
            "commercial/health/start.yaml",
            json!({
                "id":"market/score/first","customer":"market/buyer","captured_at":"2024-02-29",
                "renewal_date":"2024-03-15","days_to_renewal":15,
                "composite_score":80.1,"components":[{"key":"usage","weight":1,"score":80.1}]
            }),
        ),
        (
            "customer-health",
            "commercial/health/march.yaml",
            json!({
                "id":"market/score/latest","customer":"commercial/customers/acme","captured_at":"2024-03-30",
                "renewal_date":"2024-03-15","days_to_renewal":-15,
                "band":"red","renewal_likelihood":"likely",
                "trend_snapshots":["commercial/health/start"],
                "composite_score":80.2,"components":[{"key":"usage","weight":1,"score":80.2,"trend_30d":0.1}]
            }),
        ),
    ]
}

#[test]
fn check_exact_30_day_changes_only_against_explicit_comparable_readings() {
    let mut rows = health();
    rejects(
        &rows,
        &[
            (1, "customer", json!("commercial/customers/missing")),
            (
                2,
                "trend_snapshots",
                json!(["commercial/health/start", "market/score/first"]),
            ),
            (2, "trend_snapshots", json!(["market/score/latest"])),
            (
                2,
                "components",
                json!([{"key":"usage","weight":1,"score":80.2,"trend_30d":0.100000001}]),
            ),
            (
                2,
                "components",
                json!([{"key":"usage","weight":1,"score":80.2,"trend_30d":-20}]),
            ),
        ],
    );
    rows[2].2["components"][0]["trend_30d"] = json!(-1.25);
    rows[1].2["captured_at"] = json!("2024-03-01");
    rows[1].2["days_to_renewal"] = json!(14);
    assert!(errors(&rows).is_empty()); // 29 days cannot verify a 30-day claim.
    rows[0].2["onboarded_at"] = json!("2024-03-02");
    assert!(errors(&rows).iter().any(|e| e.contains(rows[1].1)));
}

#[test]
fn dated_health_cannot_draw_on_another_account_or_a_future_incident() {
    let mut rows = health();
    rows.push((
        "customer",
        "commercial/customers/other.yaml",
        json!({"id":"market/other","onboarded_at":"2020-01-01"}),
    ));
    rows.push((
        "incident",
        "operations/incidents/slow.yaml",
        json!({
            "id":"operations/incidents/latency","detected_at":"2024-04-04","impact_started_at":"2024-03-30"
        }),
    ));
    rows[2].2["signals"] = json!([{"source_ref":"operations/incidents/latency"}]);
    rejects(&rows, &[(2, "customer", json!("market/other"))]);
    // Date-only evidence cannot disambiguate a near-midnight timestamp.
    rows[4].2["impact_started_at"] = json!("2024-03-31T00:12:00Z");
    assert!(errors(&rows).is_empty());
    rows[4].2["impact_started_at"] = json!("2024-04-01T04:30:00Z");
    assert!(errors(&rows).iter().any(|e| e.contains(rows[2].1)));
}
