use super::*;
use serde_json::json;
use std::path::Path;

type Files = BTreeMap<String, Value>;
const SUB: &str = "commercial/subscriptions/havel-druck.yaml";
const MUR: &str = "commercial/subscriptions/mur-atelier.yaml";
const SIHL: &str = "commercial/subscriptions/sihl-form.yaml";
const AGREEMENT: &str = "legal/contracts/agreements/havel-druck.yaml";
const OBS: &str = "metrics/observations/havel-druck-march.yaml";
const INVOICE: &str = "financials/subledger/invoices-issued/havel-druck-march.yaml";

fn files() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
    let mut files = Files::new();
    for dir in [
        "commercial/subscriptions",
        "commercial/customers",
        "commercial/plans",
        "financials/subledger/invoices-issued",
        "financials/accruals",
        "legal/contracts/agreements",
        "integrations/sources",
        "integrations/bindings",
        "integrations/runs",
        "metrics/observations",
        "metrics/definitions",
        "product",
        "entity",
    ] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let file = entry.unwrap().path();
            if !file.is_file() {
                continue;
            }
            let key = file
                .strip_prefix(&root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            if schemas::schema_for_path(&key).is_some() {
                files.insert(
                    key,
                    serde_yaml::from_slice(&std::fs::read(file).unwrap()).unwrap(),
                );
            }
        }
    }
    files
}

fn replay(f: &Files, end: &str, known: &str) -> ValidationResult<Vec<Account>> {
    review(
        f.iter().map(|(p, v)| (p.as_str(), v)),
        "2026-03-01",
        end,
        known,
    )
}
fn rejects(f: &Files, why: &str) {
    let error = replay(f, "2026-03-31", "2026-04-01")
        .unwrap_err()
        .to_string();
    assert!(error.contains(why), "{error} should contain {why}");
    let rows: Vec<_> = f
        .iter()
        .map(|(path, value)| Record {
            path,
            value,
            slug: schemas::schema_for_path(path).unwrap(),
        })
        .collect();
    let mut errors = vec![];
    validate(&rows, &mut errors);
    assert!(errors.iter().any(|e| e.contains(why)), "{errors:?}");
}

#[test]
fn trial_converts_then_closing_terms_and_readings_use_independent_clocks() {
    let f = files();
    let early = replay(&f, "2026-03-31", "2026-03-31").unwrap();
    let close = replay(&f, "2026-03-31", "2026-04-01").unwrap();
    for (before, after) in early.iter().zip(&close) {
        assert_eq!(before.active_days, 31);
        assert!(before.periods.is_empty());
        assert_eq!((after.billed_days, after.observed_days), (31, 31));
        assert_eq!(after.changes, after.decisions.len());
        assert_eq!(after.state, State::Active);
    }
    let april = replay(&f, "2026-04-01", "2026-04-01").unwrap();
    assert_eq!(
        april.iter().map(|a| a.state).collect::<Vec<_>>(),
        [State::Active, State::Paused, State::Cancelled]
    );
    assert_eq!(april[0].active_days, 32);
    assert_eq!(april[1].active_days, 31);
    assert!(april[1].rate.is_none() && april[2].rate.is_none());
    assert!(replay(&f, "2026-04-02", "2026-04-01").is_err());
    assert!(replay(&f, "2026-04-31", "2026-05-01").is_err());
}

#[test]
fn contradictory_scope_closed_contracts_and_wrong_evidence_are_rejected() {
    let base = files();
    for (path, pointer, value, why) in [
        (
            SUB,
            "/events/0/recorded_on",
            json!("2026-02-21"),
            "relies on",
        ),
        (
            SUB,
            "/events/0/evidence",
            json!("commercial/plans/berlin-pilot"),
            "decision evidence",
        ),
        (SUB, "/events/1/terms/units", json!(2), "flat subscription"),
        (SUB, "/periods/0/invoice_line", json!(0), "invoice line"),
        (
            SUB,
            "/periods/0/recorded_on",
            json!("2026-03-29"),
            "uninterrupted",
        ),
        (SUB, "/events/2/action", json!("resume"), "renew or close"),
        (
            AGREEMENT,
            "/status",
            json!("terminated"),
            "closed agreement",
        ),
        (AGREEMENT, "/type", json!("nda"), "customer agreement"),
        (
            AGREEMENT,
            "/type",
            json!("employment"),
            "customer agreement",
        ),
        (
            INVOICE,
            "/status",
            json!("credit_noted"),
            "invoice evidence",
        ),
        (
            OBS,
            "/evidence",
            json!(["financials/subledger/invoices-issued/havel-druck-march"]),
            "support activity",
        ),
        (
            OBS,
            "/evidence",
            json!(["integrations/runs/mur-atelier-march"]),
            "support activity",
        ),
    ] {
        let mut f = base.clone();
        *f.get_mut(path).unwrap().pointer_mut(pointer).unwrap() = value;
        rejects(&f, why);
    }
    for dim in ["subscription", "entity", "product", "contract", "customer"] {
        let mut f = base.clone();
        f.get_mut(OBS).unwrap()["dimensions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":dim,"value":"entity/other"}));
        rejects(
            &f,
            if dim == "customer" {
                "unambiguous"
            } else {
                "selected customer"
            },
        );
    }
    let mut f = base.clone();
    let agreement = f.get_mut(AGREEMENT).unwrap();
    agreement["status"] = json!("terminated");
    agreement["auto_renewal"] = json!(true);
    agreement["expiration_date"] = json!("2026-02-28");
    rejects(&f, "follows the agreement");
}

#[test]
fn a_late_termination_cannot_restore_an_expired_agreement() {
    let mut f = files();
    let events = &mut f.get_mut(SIHL).unwrap()["events"];
    events[0]["terms"]["renew_on"] = json!("2026-08-01");
    events[1]["recorded_on"] = json!("2026-04-05");
    let early = replay(&f, "2026-04-02", "2026-04-03").unwrap();
    assert_eq!(early[2].state, State::Expired);
    assert_eq!(early[2].active_days, 31);
    assert_eq!(early[2].decisions.len(), 1);
    let late = replay(&f, "2026-04-02", "2026-04-05").unwrap();
    assert_eq!(late[2].state, State::Cancelled);
    assert_eq!(late[2].active_days, 31);
}

#[test]
fn amendment_changes_the_rate_and_pause_does_not_extend_billing_terms() {
    let mut f = files();
    let sub = f.get_mut(MUR).unwrap();
    let mut amend = sub["events"][0].clone();
    amend["effective_on"] = json!("2026-04-12");
    amend["recorded_on"] = json!("2026-04-15");
    amend["action"] = json!("amend");
    amend["terms"]["basis"] = json!("contract");
    amend["terms"]["unit_price"]["minor"] = json!(120000);
    let events = sub["events"].as_array_mut().unwrap();
    events.push(
        json!({"effective_on":"2026-04-10","recorded_on":"2026-04-05","action":"resume",
        "evidence":"legal/contracts/agreements/mur-atelier"}),
    );
    events.push(amend);
    let before = replay(&f, "2026-04-13", "2026-04-13").unwrap();
    assert_eq!(before[1].active_days, 35);
    assert_eq!(before[1].rate.as_ref().unwrap().unit_price.minor, 100000);
    let corrected = replay(&f, "2026-04-13", "2026-04-15").unwrap();
    assert_eq!(corrected[1].active_days, 35);
    assert_eq!(corrected[1].rate.as_ref().unwrap().unit_price.minor, 120000);
    let expired = replay(&f, "2026-05-02", "2026-05-02").unwrap();
    assert_eq!(expired[1].state, State::Expired);
    assert_eq!(expired[1].active_days, 52);
}

#[test]
fn a_copy_cannot_reuse_readings_or_lines_even_outside_the_window() {
    for field in ["observation", "invoice"] {
        let mut f = files();
        let mut sub = f[SUB].clone();
        sub["id"] = json!("commercial/subscriptions/second");
        let period = sub["periods"][0].as_object_mut().unwrap();
        period.remove(field);
        if field == "invoice" {
            period.remove("invoice_line");
        }
        f.insert("commercial/subscriptions/second.yaml".to_owned(), sub);
        rejects(&f, "two service periods");
        assert!(replay(&f, "2026-03-02", "2026-03-02").is_err());
    }
}

#[test]
fn month_end_cycles_stay_anchored_across_a_leap_day() {
    let f = files();
    let sub = Subscription::deserialize(&f[SUB]).unwrap();
    let term = sub.events[1].terms.as_ref().unwrap();
    let seg = Segment {
        start: date("2024-01-31").unwrap(),
        stop: date("2024-05-31").unwrap(),
        terms: term,
        recorded: date("2024-01-30").unwrap(),
        months: 1,
    };
    for (start, end, ok) in [
        ("2024-01-31", "2024-02-28", true),
        ("2024-02-29", "2024-03-30", true),
        ("2024-02-29", "2024-03-28", false),
        ("2024-03-29", "2024-04-28", false),
        ("2024-03-31", "2024-04-29", true),
    ] {
        assert_eq!(
            seg.covers_cycle(date(start).unwrap(), date(end).unwrap()),
            ok
        );
    }
}

#[test]
fn shared_recognition_requires_a_shared_scope_and_declared_pipeline_targets_must_match() {
    let base = files();
    for (field, id, why) in [
        (
            "counterparty",
            "commercial/customers/havel-druck",
            "recognition counterparty",
        ),
        (
            "source_document",
            "legal/contracts/agreements/mur-atelier",
            "recognition source",
        ),
        (
            "source_document",
            "financials/subledger/invoices-issued/mur-atelier-march",
            "recognition source",
        ),
    ] {
        let mut f = base.clone();
        f.get_mut("financials/accruals/berlin-pilot.yaml").unwrap()[field] = json!(id);
        rejects(&f, why);
    }
    let mut f = base;
    f.get_mut("integrations/sources/workflow-runs.yaml")
        .unwrap()["pipeline"]["mappings"][0]["target"] = json!("metrics/definitions/mrr");
    rejects(&f, "support activity");
}

#[test]
fn a_sales_delivery_can_only_corroborate_its_own_customer_and_product() {
    let mut f = files();
    f.get_mut("metrics/definitions/workflow-runs.yaml")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("source");
    f.get_mut(OBS).unwrap()["evidence"] = json!(["operations/executions/club"]);
    let order = "market/orders/club.yaml";
    let item = "product/revisions/junior.yaml";
    for path in [order, item, "operations/executions/club.yaml"] {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/swim")
            .join(path);
        let mut v: Value = serde_yaml::from_slice(&std::fs::read(file).unwrap()).unwrap();
        v["entity"] = json!("entity/acme-corp");
        f.insert(path.to_owned(), v);
    }
    f.get_mut("operations/executions/club.yaml").unwrap()["completed_on"] = json!("2026-03-31");
    f.get_mut(item).unwrap()["product"] = json!("product/overview");
    f.get_mut(order).unwrap()["party"] = json!("commercial/customers/havel-druck");
    replay(&f, "2026-03-31", "2026-04-01").unwrap();
    f.get_mut(order).unwrap()["party"] = json!("commercial/customers/mur-atelier");
    rejects(&f, "support activity");
    f.get_mut(order).unwrap()["party"] = json!("commercial/customers/havel-druck");
    f.get_mut(order).unwrap()["side"] = json!("buy");
    rejects(&f, "support activity");
}

#[test]
fn keep_earlier_trials_and_reactivations_out_of_paid_account_bounds() {
    let path = "commercial/customers/havel-druck.yaml";
    let mut f = files();
    f.get_mut(path).unwrap()["churned_at"] = json!("2026-03-20");
    replay(&f, "2026-03-31", "2026-04-01").unwrap();
    for state in ["churned", "archived", "terminated"] {
        f.get_mut(path).unwrap()["status"] = json!(state);
        rejects(&f, "customer churn");
    }
    f.get_mut(path).unwrap()["churned_at"] = json!("2026-04-30");
    replay(&f, "2026-03-31", "2026-04-01").unwrap();
    f.get_mut(path).unwrap()["onboarded_at"] = json!("2026-03-02");
    rejects(&f, "customer onboarding");
}

#[test]
fn a_positive_line_on_a_credit_cannot_support_billing_or_recognition() {
    let mut f = files();
    let invoice = f.get_mut(INVOICE).unwrap();
    invoice["status"] = json!("issued");
    let mut offset = invoice["lines"][0].clone();
    offset["quantity"] = json!(-2);
    offset["total_net"] = json!(-2000);
    invoice["lines"].as_array_mut().unwrap().push(offset);
    invoice["total_net"] = json!(-1000);
    invoice["total_gross"] = json!(-1000);
    invoice["payments"] = json!([]);
    rejects(&f, "non-credit");
    for name in [MUR, SIHL] {
        f.get_mut(name).unwrap()["periods"][0]["recognition"] = Value::Null;
    }
    let period = &mut f.get_mut(SUB).unwrap()["periods"][0];
    period["invoice"] = Value::Null;
    period["invoice_line"] = Value::Null;
    f.get_mut("financials/accruals/berlin-pilot.yaml").unwrap()["source_document"] =
        json!("financials/subledger/invoices-issued/havel-druck-march");
    rejects(&f, "recognition source");
}
