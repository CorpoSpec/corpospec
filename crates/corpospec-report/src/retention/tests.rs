use super::*;
use crate::testenv::examples_root;
use corpospec_types::stewardship::RetentionHold;
use serde_json::json;

fn action() -> RetentionAction {
    serde_json::from_value(json!({
        "id":"privacy/retention-actions/receipts","entity":"entity/company",
        "schedule":"privacy/retention/receipts","asset":"operations/assets/ledger",
        "batch":"opaque-batch","triggered_on":"2026-04-10","due_on":"2027-04-10",
        "holds":[{"placed_on":"2027-04-08","reason":"Private reason","evidence":"evidence/start",
            "released_on":"2027-04-13","release_evidence":"evidence/end"}],
        "completion":{"completed_on":"2027-04-14","performed_by":"people/roles/operator",
            "disposition":"secure_wipe","evidence":"evidence/wipe"}
    }))
    .unwrap()
}

fn projected(a: &RetentionAction, cutoff: &str) -> Timing {
    Timing::project(a, day(cutoff).unwrap()).unwrap()
}

#[test]
fn future_events_do_not_change_a_previous_day() {
    let a = action();
    for (date, state, days, unheld) in [
        ("2027-04-07", State::Pending, 0, 0),
        ("2027-04-08", State::Held, 0, 0),
        ("2027-04-10", State::Held, 0, 0),
        ("2027-04-12", State::Held, 2, 0),
        ("2027-04-13", State::Due, 3, 0),
        ("2027-04-14", State::Completed, 4, 1),
        ("2028-04-15", State::Completed, 4, 1),
    ] {
        let t = projected(&a, date);
        assert_eq!(
            (t.state, t.days_after_due, t.unheld_days),
            (state, days, unheld),
            "{date}"
        );
        assert_eq!(
            t.passed(),
            matches!(state, State::Pending | State::Held),
            "{date}"
        );
        let mut earlier = a.clone();
        if date < "2027-04-14" {
            earlier.completion = None;
        }
        if date < "2027-04-13" {
            earlier.holds[0].released_on = None;
            earlier.holds[0].release_evidence = None;
        }
        if date < "2027-04-08" {
            earlier.holds.clear();
        }
        assert_eq!(t, projected(&earlier, date), "{date}");
        let raw = serde_json::to_string(&t).unwrap();
        for marker in [
            "evidence/",
            "Private reason",
            "people/roles/",
            "opaque-batch",
        ] {
            assert!(!raw.contains(marker));
        }
    }
}

fn hold(placed: &str, released: Option<&str>) -> RetentionHold {
    serde_json::from_value(
        json!({"placed_on":placed,"released_on":released,"reason":"Hold",
        "evidence":"evidence/placed","release_evidence":released.map(|_| "evidence/released")}),
    )
    .unwrap()
}

#[test]
fn late_or_overlapping_holds_do_not_reset_the_clock() {
    let mut a = action();
    a.completion = None;
    a.holds = vec![
        hold("2027-04-15", None),
        hold("2027-04-12", Some("2027-04-14")),
        hold("2027-04-11", Some("2027-04-13")),
        hold("2027-04-15", Some("2027-04-15")),
    ];
    let t = projected(&a, "2027-04-20");
    assert_eq!(t.state, State::Held);
    assert_eq!((t.days_after_due, t.unheld_days), (10, 2));
    assert_eq!(
        t.intervals
            .iter()
            .map(|r| (r.held, r.days))
            .collect::<Vec<_>>(),
        [(false, 1), (true, 3), (false, 1), (true, 5)]
    );
    assert!(
        t.intervals
            .windows(2)
            .all(|pair| pair[0].end == pair[1].start)
    );
    assert!(!t.passed());
    a.holds.reverse();
    assert_eq!(t, projected(&a, "2027-04-20"));
}

#[test]
fn completion_on_the_first_available_day_has_no_elapsed_unheld_days() {
    let mut a = action();
    a.completion.as_mut().unwrap().completed_on = IsoDate("2027-04-13".into());
    let t = projected(&a, "2027-05-01");
    assert_eq!(
        (t.state, t.days_after_due, t.unheld_days),
        (State::Completed, 3, 0)
    );
    assert!(t.passed());
    a.holds.clear();
    assert!(!projected(&a, "2027-05-01").passed());
    assert_eq!(projected(&a, "2027-04-10").state, State::Due);
}

#[test]
fn sdk_filters_before_trigger_and_requires_evidence_to_pass() {
    let root = examples_root();
    let review = |date, entity| Report::review(&root, "swim", date, entity);
    let absent = review("2026-04-09", None).unwrap();
    assert!(absent.actions.is_empty());
    assert!(absent.enforce().is_err());
    assert!(absent.text().contains("No actions triggered"));
    let triggered = review("2026-04-10", Some("entity/company")).unwrap();
    triggered.enforce().unwrap();
    let data = serde_json::to_value(&triggered).unwrap();
    assert_eq!(data["actions"][0]["state"], "pending");
    assert_eq!(data["actions"][0]["scheduled_disposition"], "secure_wipe");
    assert_eq!(data["actions"][0]["due_on"], "2027-04-10");
    assert!(!data.to_string().contains("guardian-17"));
    let text = triggered.text();
    assert!(text.contains("1 action\n"));
    assert!(text.contains("Scheduled secure wipe"));
    assert!(!text.contains("guardian-17"));
    assert!(review("2026-04-10", Some("entity/unknown")).is_err());
    for date in [
        "0000-01-01",
        "2026-4-10",
        "2027-02-29",
        "2027-04-10T00:00:00Z",
    ] {
        assert!(review(date, None).is_err());
    }
}
