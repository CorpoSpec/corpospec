use super::*;

fn rows<'a>(result: &'a Value, list: &str, slug: &str) -> Vec<&'a Value> {
    result[list]
        .as_array()
        .expect("transition queue")
        .iter()
        .filter(|item| item["schema"] == slug)
        .collect()
}

#[test]
fn swim_counts_unserved_visits_until_the_replacement_is_recorded() {
    let dir = overlay("swim");
    let run = |day| command(dir.path(), day);
    checked(&mut run("2026-04-16"), true);
    let last = checked(&mut run("2026-05-09"), false);
    let due = rows(&last, "work", "service-series");
    assert_eq!(due.len(), 1);
    assert_eq!(due[0]["id"], "operations/service-series/spring-junior");
    assert_eq!(due[0]["quantity"], json!({"value":"6", "unit":"visit"}));
    let recorded_later = checked(run("2026-05-16").args(["--known-on", "2026-05-09"]), false);
    assert_eq!(recorded_later["work"], last["work"]);
    let done = checked(&mut run("2026-05-16"), true);
    assert_eq!(done["work"], json!([]));
    assert_eq!(done["manual_review"], json!([]));
    let series = dir
        .path()
        .join("operations/service-series/spring-junior.yaml");
    edit(series.clone(), |v| {
        v["sessions"][6]["delivery"]["recorded_on"] = json!("2026-05-20")
    });
    checked(&mut run("2026-05-19"), false);
    checked(&mut run("2026-05-20"), true);
    fs::rename(&series, series.with_extension("yml")).unwrap();
    let invalid = run("2026-05-20")
        .args(["--format", "json"])
        .assert()
        .failure();
    assert!(invalid.get_output().stdout.is_empty());
}

#[test]
fn forge_separates_receipt_inspection_and_a_requested_remedy_in_both_outputs() {
    let dir = overlay("forge");
    let run = |day: &str| command(dir.path(), day);
    for (day, count, phrase) in [
        ("08", "5", "receipt"),
        ("10", "5", "disposition"),
        ("11", "1", "disposition"),
    ] {
        let report = checked(&mut run(&format!("2026-06-{day}")), false);
        assert_eq!(report["manual_review"], json!([]));
        let work = report["work"].as_array().unwrap();
        assert_eq!(work.len(), 1);
        assert_eq!(work[0]["quantity"], json!({"value":count, "unit":"piece"}));
        assert!(work[0]["reason"].as_str().unwrap().contains(phrase));
    }
    let html = dir.path().join("review.html");
    let claim = checked(run("2026-06-12").arg("--html").arg(&html), false);
    assert_eq!(claim["work"], json!([]));
    let manual = rows(&claim, "manual_review", "customer-return");
    assert_eq!(manual.len(), 1);
    assert_eq!(manual[0]["date"], "2026-06-12");
    assert!(manual[0].get("quantity").is_none());
    let page = fs::read_to_string(html).unwrap();
    let data = page
        .split_once(r#"<script id="data" type="application/json">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert_eq!(serde_json::from_str::<Value>(data).unwrap(), claim);
    for raw in [
        "FF-0507",
        "ff-0608",
        "people/team/",
        "6800",
        "credit-request",
        "from one shipping carton",
    ] {
        assert!(!page.contains(raw), "{raw}");
    }
    let path = dir.path().join("operations/returns/cedar-bend.yaml");
    edit(path.clone(), |v| {
        v["claim"]["kind"] = json!("refund");
        let rows = v["events"].as_array_mut().unwrap();
        let mut second = rows[0].clone();
        rows[0]["quantity"]["units"] = json!(2);
        second["date"] = json!("2026-06-11");
        second["quantity"]["units"] = json!(3);
        second["evidence"] = json!("evidence/returns/second-intake");
        rows[1]["sequence"] = json!(2);
        rows.insert(1, second);
    });
    let partial = checked(&mut run("2026-06-10"), false);
    let split = rows(&partial, "work", "customer-return");
    assert_eq!(split.len(), 2);
    for (reason, count) in [("receipt", "3"), ("disposition", "2")] {
        assert!(
            split.iter().any(|r| r["quantity"]["value"] == count
                && r["reason"].as_str().unwrap().contains(reason))
        );
    }
    let later = checked(&mut run("2026-07-01"), false);
    assert_eq!(later["work"], json!([]));
    assert!(
        later["manual_review"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("Refund requested")
    );
    // The physical close is conclusive when no remedy was requested.
    edit(path, |v| {
        v.as_object_mut().unwrap().remove("claim");
    });
    checked(&mut run("2026-06-12"), true);
}

#[test]
fn acme_replays_effective_rights_and_signed_appointments_per_employer() {
    let dir = overlay("acme");
    let run = |day: &str, company: &str| {
        let mut c = command(dir.path(), day);
        c.args(["--entity", company]);
        checked(&mut c, false)
    };
    let parent = "entity/company";
    let trial = run("2026-02-20", parent);
    let subs = rows(&trial, "work", "subscription");
    assert_eq!(subs.len(), 1);
    assert!(subs[0]["reason"].as_str().unwrap().contains("trial"));
    let current = run("2026-03-31", parent);
    assert_eq!(rows(&current, "work", "subscription").len(), 3);
    assert!(
        rows(&current, "work", "contract")
            .iter()
            .any(|r| r["id"] == "legal/contracts/agreements/mur-atelier"
                && r["entity"] == "entity/acme-corp")
    );
    assert_eq!(rows(&current, "work", "workforce-entry").len(), 1);
    assert_eq!(rows(&current, "work", "work-assignment").len(), 1);
    let april = run("2026-04-01", parent);
    let access = rows(&april, "work", "subscription");
    assert_eq!(access.len(), 1);
    assert_eq!(access[0]["id"], "commercial/subscriptions/havel-druck");
    assert_eq!(
        rows(&april, "manual_review", "subscription")[0]["id"],
        "commercial/subscriptions/mur-atelier"
    );
    let expired = run("2026-05-01", parent);
    for list in ["work", "manual_review"] {
        assert!(rows(&expired, list, "subscription").is_empty());
    }
    let berlin = "entity/company-eu-gmbh";
    let approved = run("2026-03-23", berlin);
    assert!(rows(&approved, "work", "workforce-entry").is_empty());
    assert!(rows(&approved, "work", "employment-contract").is_empty());
    let signed = run("2026-03-24", berlin);
    let entry = rows(&signed, "work", "workforce-entry");
    assert_eq!(entry.len(), 1);
    assert_eq!(entry[0]["date"], "2026-03-24");
    assert!(entry[0]["reason"].as_str().unwrap().contains("start"));
    assert!(rows(&signed, "work", "subscription").is_empty());
    assert!(
        !rows(&signed, "work", "contract")
            .iter()
            .any(|r| r["id"] == "legal/contracts/agreements/mur-atelier")
    );
    let active = run("2026-09-30", berlin);
    assert_eq!(rows(&active, "work", "workforce-entry").len(), 1);
    for raw in [
        "people/team/",
        "evidence/",
        "sample-import",
        "funding_ref",
        "pii_class",
        "termination_document",
    ] {
        assert!(!active.to_string().contains(raw), "{raw}");
    }
    let ended = run("2026-10-01", berlin);
    for slug in ["workforce-entry", "work-assignment", "employment-contract"] {
        assert!(rows(&ended, "work", slug).is_empty());
    }
    // A standalone signed contract and an assignment can exist without an entry.
    fs::remove_file(dir.path().join("people/hiring/entries/berlin-pilot.yaml")).unwrap();
    let legacy = run("2026-04-01", berlin);
    for slug in ["work-assignment", "employment-contract"] {
        assert_eq!(rows(&legacy, "work", slug).len(), 1);
    }
}

#[test]
fn board_snapshots_and_revoked_delegations_have_different_boundaries() {
    let dir = overlay("fieldwork");
    let run = |day| checked(&mut command(dir.path(), day), false);
    let early = run("2026-03-30");
    assert!(rows(&early, "manual_review", "board").is_empty());
    assert_eq!(rows(&early, "work", "delegation").len(), 1);
    let dated = run("2026-03-31");
    assert_eq!(rows(&dated, "manual_review", "board").len(), 1);
    let board = dir.path().join("governance/board/trustees.yaml");
    edit(board.clone(), |v| {
        v.as_object_mut().unwrap().remove("as_of");
    });
    let older = run("2026-03-30");
    assert!(
        rows(&older, "manual_review", "board")[0]["reason"]
            .as_str()
            .unwrap()
            .contains("undated")
    );
    edit(board, |v| {
        for member in v["members"].as_array_mut().unwrap() {
            member["term_end_date"] = json!("2026-06-30");
        }
    });
    edit(
        dir.path()
            .join("governance/delegations/survey-payments.yaml"),
        |v| v["revoked_on"] = json!("2026-06-30"),
    );
    let final_day = run("2026-06-30");
    assert_eq!(rows(&final_day, "manual_review", "board").len(), 1);
    assert!(rows(&final_day, "work", "delegation").is_empty());
    assert!(rows(&run("2026-07-01"), "manual_review", "board").is_empty());
    edit(dir.path().join("governance/board/trustees.yaml"), |v| {
        v["members"][0]["term_end_date"] = json!("2021-01-01");
    });
    assert!(
        rows(&run("2026-07-01"), "manual_review", "board")[0]["reason"]
            .as_str()
            .unwrap()
            .contains("before appointment")
    );
}

#[test]
fn a_later_signature_cannot_close_a_handoff_retroactively() {
    let dir = overlay("acme");
    let root = dir.path();
    let original = root.join("people/contracts/platform-operations.yaml");
    let replacement = root.join("people/contracts/replacement.yaml");
    fs::copy(&original, &replacement).unwrap();
    edit(original, |v| {
        v["status"] = json!("superseded");
        v["superseded_by"] = json!("people/contracts/replacement");
    });
    edit(replacement, |v| {
        v["id"] = json!("people/contracts/replacement");
        v["status"] = json!("signed");
        v["signed_date"] = json!("2026-07-14");
        v["start_date"] = json!("2026-07-01");
        v.as_object_mut().unwrap().remove("probation_end");
    });
    let run = |day| {
        checked(
            command(root, day).args(["--entity", "entity/company"]),
            false,
        )
    };
    let gap = run("2026-07-01");
    assert_eq!(
        rows(&gap, "manual_review", "employment-contract")[0]["id"],
        "people/contracts/platform-operations"
    );
    assert!(!gap.to_string().contains("people/contracts/replacement"));
    let known = run("2026-07-14");
    assert!(rows(&known, "manual_review", "employment-contract").is_empty());
    assert_eq!(
        rows(&known, "work", "employment-contract")[0]["id"],
        "people/contracts/replacement"
    );
}
