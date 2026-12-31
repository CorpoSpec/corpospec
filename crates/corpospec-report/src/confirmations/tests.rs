use super::*;
use serde_json::json;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
fn fixture<T: DeserializeOwned + JsonSchema>(file: &str) -> T {
    read(&examples().join("flows/confirmations").join(file)).unwrap()
}

#[test]
fn signed_magnitudes_preserve_scale_and_zero() {
    for (n, scale, result) in [
        (i64::MIN, 9, "-9223372036.854775808"),
        (-1, 2, "-0.01"),
        (0, 0, "0"),
        (0, 9, "0.000000000"),
        (123, 0, "123"),
    ] {
        assert_eq!(
            inventory::display(&json!({"units":n,"scale":scale})).unwrap(),
            result
        );
    }
    for value in [
        json!({"units":1,"scale":10}),
        json!({"units":1.1,"scale":0}),
    ] {
        assert!(inventory::display(&value).is_err());
    }
}

#[test]
fn plan_requires_matching_scope_and_successful_arithmetic_even_with_agreement() {
    let policy = fixture::<Policy>("fieldwork/policy.json");
    let bundle = fixture::<Bundle>("fieldwork/evidence.json");
    let date = "2026-04-07";
    let (mut plan, snapshot) = measures::review(
        &examples(),
        "fieldwork",
        &examples().join("flows/measures/fieldwork.json"),
    )
    .unwrap();
    let selected = Selection::plan(&plan, &policy, date).unwrap();
    assert_eq!(selected.ids.len(), 1);
    let (good, _) = review(&snapshot, &selected, &policy, Some(&bundle), date).unwrap();
    assert_eq!(good.readings[0].value, "6.0");
    good.enforce().unwrap();

    plan.passed = false;
    let selected = Selection::plan(&plan, &policy, date).unwrap();
    let (bad, _) = review(&snapshot, &selected, &policy, Some(&bundle), date).unwrap();
    assert_eq!(bad.confirmed, 1);
    assert_eq!(bad.source_checks, Some(false));
    assert!(bad.enforce().is_err());
    for name in ["start", "end", "as_of", "entity"] {
        let mut adjusted = policy.clone();
        let mut day = date;
        match name {
            "start" => adjusted.start = "2026-01-02".into(),
            "end" => adjusted.end = "2026-04-01".into(),
            "as_of" => day = "2026-04-08",
            _ => adjusted.entities = vec!["entity/other".into()],
        }
        assert!(Selection::plan(&plan, &adjusted, day).is_err());
    }
}

#[test]
fn individual_reading_has_no_aggregate_verdict_and_extra_events_fail_the_review() {
    let snapshot = Snapshot::load(&examples().join("acme")).unwrap();
    let policy = fixture::<Policy>("acme/policy.json");
    let bundle = fixture::<Bundle>("acme/evidence.json");
    let id = String::from("metrics/observations/havel-druck-march");
    assert!(Selection::records(&[]).is_err());
    assert!(Selection::records(&[id.clone(), id.clone()]).is_err());
    let selected = Selection::records(&[id]).unwrap();
    let (report, _) = review(&snapshot, &selected, &policy, Some(&bundle), "2026-04-01").unwrap();
    assert_eq!(report.confirmed, 1);
    assert_eq!(report.source_checks, None);
    assert_eq!(report.unexpected.len(), 2);
    assert!(report.enforce().is_err());
    let (empty, _) = review(&snapshot, &selected, &policy, None, "2026-04-01").unwrap();
    assert!(empty.enforce().is_err());
    assert_eq!(empty.readings[0].state, "unconfirmed");
}

#[test]
fn canonical_ids_and_recording_cutoffs_are_required() {
    let snapshot = Snapshot::load(&examples().join("relay")).unwrap();
    let mut policy = fixture::<Policy>("relay/policy.json");
    let first = snapshot
        .records()
        .find(|(path, _)| supported(path))
        .unwrap()
        .1;
    let id = first["id"].as_str().unwrap();
    let selected = Selection::records(&[id.to_owned()]).unwrap();
    assert!(review(&snapshot, &selected, &policy, None, "2026-06-02").is_err());
    assert!(review(&snapshot, &selected, &policy, None, "2026-06-03").is_ok());
    for wrong in [
        format!("{id}.yaml"),
        "entity/company".to_owned(),
        "metrics/observations/unknown".to_owned(),
    ] {
        let wrong = Selection::records(&[wrong]).unwrap();
        assert!(review(&snapshot, &wrong, &policy, None, "2026-06-04").is_err());
    }
    policy.entities = vec!["entity/other".into()];
    assert!(review(&snapshot, &selected, &policy, None, "2026-06-04").is_err());
}
