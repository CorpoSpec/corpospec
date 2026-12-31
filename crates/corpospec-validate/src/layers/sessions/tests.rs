use super::*;
use serde_json::json;
use std::collections::BTreeMap;

const ADULT: &str = "operations/service-series/spring-adult.yaml";
const JUNIOR: &str = "operations/service-series/spring-junior.yaml";
const BILL: &str = "financials/subledger/invoices-issued/spring-quay-trust.yaml";
const POOL: &str = "operations/locations/pool.yaml";
const PLAN: &str = "commercial/plans/six-lessons.yaml";
const CLUB: &str = "operations/executions/club.yaml";

type Files = BTreeMap<String, Value>;
fn files() -> Files {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/swim");
    let pattern = format!(
        "{}/**/*.yaml",
        glob::Pattern::escape(&root.to_string_lossy())
    );
    glob::glob(&pattern)
        .unwrap()
        .map(|p| {
            let p = p.unwrap();
            let path = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (
                path,
                serde_yaml::from_slice(&std::fs::read(p).unwrap()).unwrap(),
            )
        })
        .collect()
}
fn review(f: &Files, cutoff: &str) -> ValidationResult<Review> {
    reconstruct(f.iter().map(|(p, v)| (p.as_str(), v)), cutoff, None)
}
fn rejects(f: &Files, why: &str) {
    // Scope and cutoff select results, not which records are validated.
    let error = review(f, "2026-03-01").unwrap_err().to_string();
    assert!(error.contains(why), "{error} (expected {why})");
    let records = f
        .iter()
        .filter_map(|(path, value)| {
            Some(Record {
                slug: schema_for_path(path)?,
                path,
                value,
            })
        })
        .collect::<Vec<_>>();
    let mut errors = vec![];
    validate(&records, &mut errors);
    assert_eq!(errors, vec![format!("Layer 4: {error}")]);
}

#[test]
fn booking_requires_one_issued_line_for_the_correct_customer_entity_product_and_place_count() {
    let base = files();
    assert!(review(&base, "2026-05-16").unwrap().passed);
    for (path, pointer, value, why) in [
        (
            ADULT,
            "/bookings/0/customer",
            json!("commercial/customers/learning-club"),
            "customer disagrees",
        ),
        (ADULT, "/bookings/0/line", json!(0), "one-based"),
        (ADULT, "/bookings/0/line", json!(2), "one-based"),
        (BILL, "/status", json!("draft"), "issued non-credit"),
        (BILL, "/status", json!("credit_noted"), "issued non-credit"),
        (BILL, "/status", json!("void"), "issued non-credit"),
        (BILL, "/issued_at", json!("2026-03-17"), "issued non-credit"),
        (
            BILL,
            "/lines/0/quantity",
            json!(4.9),
            "positive whole number",
        ),
        (BILL, "/lines/0/quantity", json!(4), "each booked place"),
        (BILL, "/lines/0/quantity", json!(7), "exceed capacity"),
        (
            BILL,
            "/lines/0/product",
            json!("commercial/customers/learning-club"),
            "declared type",
        ),
        (
            ADULT,
            "/limits/capacity_dimension",
            json!("lessons_per_place"),
            "distinct capacity",
        ),
        (ADULT, "/sessions_per_place", json!(7), "unique matching"),
        (PLAN, "/effective_to", json!("2026-03-15"), "in force"),
        (PLAN, "/status", json!("draft"), "in force"),
        (
            ADULT,
            "/limits/capacity_dimension",
            json!("  "),
            "distinct capacity",
        ),
        (
            CLUB,
            "/accepted/units",
            json!(4),
            "matching service delivery",
        ),
        (
            CLUB,
            "/completed_on",
            json!("2026-05-09"),
            "cover all completed",
        ),
    ] {
        let mut f = base.clone();
        *f.get_mut(path)
            .unwrap()
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("{pointer}")) = value;
        rejects(&f, why);
    }
}

#[test]
fn unpaid_and_free_visits_are_valid_but_credits_cannot_back_a_booking() {
    let mut f = files();
    f.remove("financials/subledger/bank-transactions/spring-quay-trust.yaml");
    let invoice = f.get_mut(BILL).unwrap();
    invoice["status"] = json!("issued");
    invoice.as_object_mut().unwrap().remove("payments");
    assert!(review(&f, "2026-05-16").unwrap().passed);

    let set_price = |f: &mut Files, price: i32| {
        let invoice = f.get_mut(BILL).unwrap();
        invoice["lines"][0]["unit_price"] = json!(price);
        invoice["lines"][0]["total_net"] = json!(5 * price);
        invoice["total_net"] = json!(5 * price);
        invoice["total_gross"] = json!(5 * price);
    };
    set_price(&mut f, 0);
    assert!(review(&f, "2026-05-16").unwrap().passed);
    set_price(&mut f, -120);
    rejects(&f, "issued non-credit");

    // A mixed invoice has a positive total but its first line credits a service.
    let invoice = f.get_mut(BILL).unwrap();
    let mut sale = invoice["lines"][0].clone();
    sale["unit_price"] = json!(240);
    sale["total_net"] = json!(1200);
    invoice["lines"].as_array_mut().unwrap().push(sale);
    invoice["total_net"] = json!(600);
    invoice["total_gross"] = json!(600);
    rejects(&f, "credit line");
    f.get_mut(ADULT).unwrap()["bookings"][0]["line"] = json!(2);
    assert!(review(&f, "2026-05-16").unwrap().passed);
    f.get_mut(BILL).unwrap()["lines"][0]["unit_price"] = json!(-360);
    f.get_mut(BILL).unwrap()["lines"][0]["total_net"] = json!(-1800);
    f.get_mut(BILL).unwrap()["total_net"] = json!(-600);
    f.get_mut(BILL).unwrap()["total_gross"] = json!(-600);
    rejects(&f, "issued non-credit");
}

#[test]
fn booking_and_execution_must_select_the_same_line_even_for_identical_products() {
    let mut f = files();
    let order = f.get_mut("market/orders/club.yaml").unwrap();
    order["status"] = json!("open");
    let mut reserve = order["lines"][0].clone();
    reserve["line"] = json!("reserve");
    order["lines"].as_array_mut().unwrap().push(reserve);
    order["net"]["minor"] = json!(120000);
    let invoice = f
        .get_mut("financials/subledger/invoices-issued/spring-learning-club.yaml")
        .unwrap();
    let second = invoice["lines"][0].clone();
    invoice["lines"].as_array_mut().unwrap().push(second);
    invoice["total_net"] = json!(1200);
    invoice["total_gross"] = json!(1200);
    invoice["payments"][0]["amount"] = json!(1200);
    f.get_mut("financials/subledger/bank-transactions/spring-learning-club.yaml")
        .unwrap()["amount"] = json!(1200);

    assert!(review(&f, "2026-05-16").unwrap().passed);
    f.get_mut(JUNIOR).unwrap()["bookings"][1]["line"] = json!(2);
    rejects(&f, "same order line");
    f.get_mut(CLUB).unwrap()["line"] = json!("reserve");
    assert!(review(&f, "2026-05-16").unwrap().passed);
    f.get_mut(JUNIOR).unwrap()["bookings"][1]["line"] = json!(1);
    rejects(&f, "same order line");
}

#[test]
fn aliases_cannot_multiply_capacity_or_move_an_invoice_between_entities() {
    let mut f = files();
    f.get_mut(BILL).unwrap()["id"] = json!("financials/invoices/alias");
    let b = json!({"invoice":"financials/invoices/alias","line":1,"customer":"commercial/customers/quay-trust"});
    f.get_mut(ADULT).unwrap()["bookings"][0] = b;
    assert!(review(&f, "2026-05-16").unwrap().passed);
    let mut f2 = f.clone();
    f2.get_mut(JUNIOR).unwrap()["bookings"][0]["execution"] = json!("operations/executions/club");
    rejects(&f2, "matching service delivery");
    let mut f2 = f.clone();
    f2.get_mut("commercial/customers/guardian-17.yaml").unwrap()["id"] =
        json!("financials/invoices/alias");
    rejects(&f2, "unambiguous");
    let mut f2 = f.clone();
    f2.get_mut(ADULT).unwrap()["bookings"].as_array_mut().unwrap().push(json!({
        "invoice":BILL.strip_suffix(".yaml").unwrap(),"line":1,"customer":"commercial/customers/quay-trust"
    }));
    rejects(&f2, "multiple bookings");
    f.insert(
        "entity/company-other.yaml".into(),
        json!({"id":"entity/other"}),
    );
    for path in [POOL, BILL, PLAN, CLUB] {
        let mut f2 = f.clone();
        f2.get_mut(path).unwrap()["entity"] = json!("entity/other");
        rejects(&f2, "different entity");
    }
    let empty = reconstruct(
        f.iter().map(|(p, v)| (p.as_str(), v)),
        "2026-05-16",
        Some("entity/company-other"),
    )
    .unwrap();
    assert!(!empty.passed && empty.series.is_empty());
    assert_eq!(empty.entity.as_deref(), Some("entity/other"));
    f.get_mut("people/team/dev-lark.yaml").unwrap()["employer"] = json!("entity/other");
    rejects(&f, "operator");
}

#[test]
fn reservations_exclude_concurrent_operators_and_resources_even_across_offsets() {
    let mut f = files();
    // Starts at 09:39 in the local +01:00 timetable, one minute early.
    f.get_mut(ADULT).unwrap()["sessions"][0]["starts_at"] = json!("2026-04-04T08:39:00Z");
    rejects(&f, "overlaps");
    f.get_mut(ADULT).unwrap()["sessions"][0]["starts_at"] = json!("2026-04-04T08:40:00Z");
    assert!(review(&f, "2026-05-16").unwrap().passed);
    f.get_mut(ADULT).unwrap()["sessions"][0]["starts_at"] = json!("2026-04-04T08:39:00Z");
    f.insert(
        "operations/locations/other.yaml".into(),
        json!({"entity":"entity/company","id":"operations/locations/second"}),
    );
    f.get_mut(ADULT).unwrap()["location"] = json!("operations/locations/other");
    assert!(review(&f, "2026-05-16").unwrap().passed);
    f.get_mut(ADULT).unwrap()["sessions"][0]["operator"] = json!("people/team/mara-bay");
    rejects(&f, "overlaps");
}

#[test]
fn release_precedes_new_reservations_but_does_not_erase_a_prior_conflict() {
    let mut f = files();
    let adult = &mut f.get_mut(ADULT).unwrap()["sessions"][2];
    adult["starts_at"] = json!("2026-04-18T09:00:00+01:00");
    adult["ends_at"] = json!("2026-04-18T09:40:00+01:00");
    rejects(&f, "overlaps");
    f.get_mut(ADULT).unwrap()["sessions"][2]["scheduled_on"] = json!("2026-04-18");
    assert!(review(&f, "2026-05-16").unwrap().passed);
}

#[test]
fn reject_duplicate_places_misdated_evidence_and_unearned_or_reused_replacements() {
    let base = files();
    for (pointer, value, why) in [
        (
            "/sessions/0/delivery/register",
            json!([1, 2, 3, 4, 5, 5]),
            "each booked place",
        ),
        (
            "/sessions/0/delivery/register",
            json!([0, 2, 3, 4, 5, 6]),
            "each booked place",
        ),
        (
            "/sessions/0/delivery/attended",
            json!(7),
            "attendance exceeds",
        ),
        (
            "/sessions/0/delivery/recorded_on",
            json!("2026-04-03"),
            "register evidence",
        ),
        (
            "/sessions/0/delivery/evidence",
            json!("evidence/registers/junior-2026-04-11"),
            "register evidence",
        ),
        ("/sessions/0/scheduled_on", json!("2026-03-01"), "in order"),
        (
            "/sessions/0/starts_at",
            json!("2026-04-04T09:40:00+01:00"),
            "positive interval",
        ),
        (
            "/sessions/0/ends_at",
            json!("2026-04-04T09:40:00-00:00"),
            "known offset",
        ),
        ("/sessions/1/key", json!(1), "distinct"),
        (
            "/sessions/2/cancellation/cancelled_on",
            json!("2026-04-17"),
            "incident",
        ),
        (
            "/sessions/2/cancellation/cancelled_on",
            json!("2026-04-19"),
            "excludes delivery",
        ),
        ("/sessions/6/replaces", json!(4), "replace a cancelled"),
        ("/sessions/6/replaces", json!(7), "higher key"),
        (
            "/sessions/6/scheduled_on",
            json!("2026-04-17"),
            "replace a cancelled",
        ),
    ] {
        let mut f = base.clone();
        *f.get_mut(JUNIOR).unwrap().pointer_mut(pointer).unwrap() = value;
        rejects(&f, why);
    }
    let mut f = base.clone();
    f.get_mut(JUNIOR).unwrap()["sessions"][2]["delivery"] =
        base[JUNIOR]["sessions"][4]["delivery"].clone();
    rejects(&f, "excludes delivery");
    let mut f = base.clone();
    let mut copy = base[JUNIOR]["sessions"][6].clone();
    copy["key"] = json!(8);
    copy.as_object_mut().unwrap().remove("delivery");
    f.get_mut(JUNIOR).unwrap()["sessions"]
        .as_array_mut()
        .unwrap()
        .push(copy);
    rejects(&f, "replace a cancelled");
}

#[test]
fn a_second_postponement_consumes_only_one_visit_and_late_evidence_does_not_leak() {
    let mut f = files();
    let rows = f.get_mut(JUNIOR).unwrap()["sessions"]
        .as_array_mut()
        .unwrap();
    let mut postponed = rows[6].clone();
    postponed["key"] = json!(7);
    postponed["starts_at"] = json!("2026-05-10T09:00:00+01:00");
    postponed["ends_at"] = json!("2026-05-10T09:40:00+01:00");
    postponed.as_object_mut().unwrap().remove("delivery");
    postponed["cancellation"] =
        json!({"cancelled_on":"2026-05-10","evidence":"evidence/closures/cancel"});
    rows[6]["key"] = json!(8);
    rows[6]["replaces"] = json!(7);
    rows[6]["scheduled_on"] = json!("2026-05-10");
    rows[6]["delivery"]["recorded_on"] = json!("2026-05-18");
    rows.push(postponed);
    rows.reverse();
    let prev = review(&f, "2026-05-09").unwrap();
    assert_eq!(prev.series[1].sessions.len(), 7);
    assert_eq!(
        prev.series[1].sessions.last().unwrap().state,
        State::Scheduled
    );
    let late = review(&f, "2026-05-17").unwrap();
    assert!(!late.passed);
    let last = late.series[1].sessions.last().unwrap();
    assert_eq!((last.state, last.attended), (State::AwaitingEvidence, None));
    let final_ = review(&f, "2026-05-18").unwrap();
    assert!(final_.passed);
    assert_eq!(final_.totals.cancelled_sessions, 2);
    assert_eq!(final_.totals.delivered_sessions, 12);
    assert_eq!(final_.totals.replacements_delivered, 1);
    assert!(review(&f, "2026-02-29").is_err());
}

#[test]
fn operator_employment_dates_and_incident_offsets_use_the_review_clock() {
    let mut f = files();
    let coach = "people/team/dev-lark.yaml";
    f.get_mut(coach).unwrap()["end_date"] = json!("2026-05-08");
    rejects(&f, "operator service dates");
    f.get_mut(coach).unwrap()["end_date"] = json!("2026-05-09");
    let incident = "operations/incidents/2026-04-18-roster.yaml";
    f.get_mut(incident).unwrap()["detected_at"] = json!("2026-04-18T23:45:00-03:00");
    rejects(&f, "earlier cancellation");
    f.get_mut(incident).unwrap()["detected_at"] = json!("2026-04-19T00:15:00+02:00");
    assert!(review(&f, "2026-05-16").unwrap().passed);
}

#[test]
fn omitting_the_employer_cannot_override_a_delivered_operators_service_dates() {
    for (field, value) in [
        ("status", json!("planned")),
        ("status", json!("departed")),
        ("start_date", json!("2026-04-05")),
        ("end_date", json!("2026-05-01")),
    ] {
        let mut f = files();
        let operator = f.get_mut("people/team/dev-lark.yaml").unwrap();
        operator["employer"] = Value::Null;
        operator[field] = value;
        rejects(&f, "operator service dates");
    }
}

#[test]
fn a_booking_without_a_timetable_is_open_and_zero_attendees_are_observed() {
    let mut f = files();
    f.get_mut(ADULT).unwrap()["sessions"] = json!([]);
    let report = review(&f, "2026-05-16").unwrap();
    assert_eq!(report.totals.outstanding_visits, 30);
    assert!(!report.passed);
    let mut f = files();
    f.get_mut(ADULT).unwrap()["sessions"][1]["delivery"]["attended"] = json!(0);
    let report = review(&f, "2026-05-16").unwrap();
    assert_eq!(report.series[0].sessions[1].attended, Some(0));
    assert_eq!(report.totals.absent, 6);
    assert!(report.passed);
}
