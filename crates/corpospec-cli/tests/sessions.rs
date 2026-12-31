use assert_cmd::Command;
use serde_json::{Value, json};
use std::path::Path;

fn report(company: &str, day: &str, pass: bool) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(company);
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    command
        .args(["report", "sessions", "--corpospec-dir"])
        .arg(dir)
        .args(["--as-of", day, "--check", "--format", "json"]);
    let output = command.assert().code(if pass { 0 } else { 1 });
    let raw = std::str::from_utf8(&output.get_output().stdout).unwrap();
    for forbidden in [
        "people/team",
        "commercial/customers",
        "evidence/",
        "register",
        "guardian",
        "swim/",
    ] {
        assert!(!raw.contains(forbidden), "{forbidden}");
    }
    let body: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(body["passed"], pass);
    body
}

#[test]
fn sessions_separate_bookings_delivery_and_attendance_without_identifying_learners() {
    let result = report("swim", "2026-05-18", true);
    let totals = &result["totals"];
    assert_eq!(totals["delivered_sessions"], 12);
    assert_eq!(totals["cancelled_sessions"], 1);
    assert_eq!(totals["replacements_delivered"], 1);
    assert_eq!(totals["booked_places"], 11);
    assert_eq!(totals["capacity_at_delivery"], 72);
    assert_eq!(totals["booked_visits"], 66);
    assert_eq!(totals["delivered_visits"], 66);
    assert_eq!(totals["attended"], 64);
    assert_eq!(totals["absent"], 2);
    assert_eq!(totals["outstanding_visits"], 0);
    let series = result["series"].as_array().unwrap();
    assert_eq!(series.len(), 2);
    assert_eq!(series[0]["totals"]["attended"], 29);
    assert_eq!(series[1]["totals"]["attended"], 35);
    let prior = report("swim", "2026-05-09", false);
    assert_eq!(prior["totals"]["delivered_sessions"], 11);
    assert_eq!(prior["totals"]["outstanding_visits"], 6);
    assert_eq!(prior["totals"]["replacements_delivered"], 0);
    let paused = report("swim", "2026-04-18", false);
    assert_eq!(paused["totals"]["delivered_sessions"], 5);
    assert_eq!(paused["totals"]["cancelled_sessions"], 1);
    assert_eq!(paused["series"][1]["sessions"].as_array().unwrap().len(), 6);
    for empty in [
        report("swim", "2026-02-28", false),
        report("forge", "2026-05-18", false),
    ] {
        assert_eq!(empty["series"], json!([]));
        assert_eq!(empty["totals"]["booked_visits"], 0);
    }
}
