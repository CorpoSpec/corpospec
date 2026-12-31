use assert_cmd::Command;
use serde_json::{Value, json};
use std::{fs, path::Path};
use tempfile::TempDir;

fn fixture(files: &[&str]) -> TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
    for path in ["manifest"].into_iter().chain(files.iter().copied()) {
        let file = format!("{path}.yaml");
        let dst = tmp.path().join(&file);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(root.join(&file), dst).unwrap();
    }
    tmp
}

fn put(dir: &Path, file: &str, doc: &Value) {
    let path = dir.join(format!("{file}.yaml"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, doc.to_string()).unwrap();
}

fn command(root: &Path) -> Command {
    let mut c = Command::cargo_bin("corpospec").unwrap();
    c.args(["consistency", "--corpospec-dir"]).arg(root);
    c
}

fn review(root: &Path, day: &str) -> Value {
    let output = command(root)
        .args([
            "--as-of",
            day,
            "--metric-freshness",
            "--deny-errors",
            "--format",
            "json",
        ])
        .assert()
        .success();
    serde_json::from_slice(&output.get_output().stdout).unwrap()
}

#[test]
fn restatement_and_nulls_do_not_reset_the_observation_clock() {
    let tmp = fixture(&["metrics/definitions/mrr"]);
    let dir = tmp.path();
    let metric = "metrics/definitions/mrr";
    fs::rename(
        dir.join("metrics/definitions/mrr.yaml"),
        dir.join("metrics/definitions/monthly.yaml"),
    )
    .unwrap();
    put(
        dir,
        "metrics/snapshots/old",
        &json!({
            "id":"metrics/snapshots/old","recorded_at":"2024-01-31","period":"2024-01",
            "restated_on":"2024-03-01","restated_reason":"private calculation",
            "values":[{"metric":"metrics/definitions/monthly","value":12}]
        }),
    );
    put(
        dir,
        "metrics/snapshots/missing",
        &json!({
            "id":"metrics/snapshots/missing","recorded_at":"2024-03-01","period":"2024-03",
            "values":[{"metric":metric,"value":null}]
        }),
    );
    let before = review(dir, "2024-02-29");
    assert_eq!(before["metric_freshness"]["unavailable_metrics"], 1);
    assert_eq!(before["warnings"], 1);
    assert_eq!(before["violations"][0]["check"], "metric_snapshot_coverage");
    let late = review(dir, "2024-03-01");
    assert_eq!(late["metric_freshness"]["stale_scopes"], 1);
    assert_eq!(late["warnings"], 1);
    assert_eq!(late["violations"][0]["check"], "metric_freshness");
    assert!(
        late["violations"][0]["description"]
            .as_str()
            .unwrap()
            .contains(metric)
    );
    assert!(!late.to_string().contains("private calculation"));
    let ordinary = command(dir)
        .args(["--as-of", "2024-03-01", "--format", "json"])
        .assert()
        .success();
    let ordinary: Value = serde_json::from_slice(&ordinary.get_output().stdout).unwrap();
    assert!(ordinary.get("metric_freshness").is_none());
    assert_eq!(ordinary["warnings"], 0);
    put(
        dir,
        "metrics/snapshots/march",
        &json!({"metric":metric,"date":"2024-03-02","as_of":"2024-03-31","value":0}),
    );
    assert_eq!(
        review(dir, "2024-03-30")["metric_freshness"]["stale_scopes"],
        1
    );
    assert_eq!(
        review(dir, "2024-04-30")["metric_freshness"]["current_scopes"],
        1
    );
    assert_eq!(
        review(dir, "2024-05-01")["metric_freshness"]["stale_scopes"],
        1
    );
    put(
        dir,
        "metrics/snapshots/duplicate",
        &json!({"metric":metric,"date":"2024-01-31","value":0}),
    );
    command(dir)
        .args(["--metric-freshness", "--as-of", "2024-05-01"])
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn a_recent_customer_reading_cannot_cover_another_customer_or_use_future_evidence() {
    let tmp = fixture(&[
        "entity/company",
        "metrics/definitions/workflow-runs",
        "knowledge/meetings/2026-04-29-run-creation",
    ]);
    let dir = tmp.path();
    let add =
        |name: &str, entity: &str, customer: &str, end: &str, recorded: &str, reverse: bool| {
            let file = format!("metrics/observations/{name}");
            let mut dims = [
                json!({"name":"location","value":"restricted-marker"}),
                json!({"name":"customer","value":customer}),
            ];
            if reverse {
                dims.reverse();
            }
            put(
                dir,
                &file,
                &json!({
                    "id":file,"entity":entity,"metric":"metrics/definitions/workflow-runs",
                    "start":end,"end":end,"recorded_on":recorded,"dimensions":dims,
                    "value":{"units":100,"scale":0,"unit":"count"},
                    "evidence":["knowledge/meetings/2026-04-29-run-creation"]
                }),
            );
        };
    add(
        "a",
        "entity/company",
        "one",
        "2026-04-30",
        "2026-05-01",
        false,
    );
    add(
        "b",
        "entity/acme-corp",
        "two",
        "2026-04-30",
        "2026-05-01",
        true,
    );
    add(
        "c",
        "entity/acme-corp",
        "one",
        "2026-05-31",
        "2026-06-02",
        true,
    );
    add(
        "d",
        "entity/acme-corp",
        "three",
        "2026-06-30",
        "2026-07-01",
        false,
    );
    let april = review(dir, "2026-04-30");
    assert_eq!(april["metric_freshness"]["unavailable_metrics"], 1);
    let may = review(dir, "2026-05-31");
    assert_eq!(may["metric_freshness"]["current_scopes"], 2);
    let june = review(dir, "2026-06-01");
    assert_eq!(june["metric_freshness"]["stale_scopes"], 2);
    assert_eq!(june["warnings"], 1);
    let known = review(dir, "2026-06-02");
    assert_eq!(known["metric_freshness"]["current_scopes"], 1);
    assert_eq!(known["metric_freshness"]["stale_scopes"], 1);
    assert_eq!(known["status"], "attention");
    assert!(!known.to_string().contains("restricted-marker"));
    assert_eq!(
        review(dir, "2026-07-01")["metric_freshness"]["current_scopes"],
        1
    );
}

#[test]
fn currency_and_legacy_snapshots_have_independent_timelines() {
    let tmp = fixture(&[
        "entity/company",
        "metrics/definitions/mrr",
        "knowledge/meetings/2026-04-29-run-creation",
    ]);
    let dir = tmp.path();
    for (currency, end) in [("USD", "2026-04-30"), ("EUR", "2026-05-31")] {
        let file = format!("metrics/observations/{}", currency.to_lowercase());
        put(
            dir,
            &file,
            &json!({
                "id":file,"entity":"entity/company","metric":"metrics/definitions/mrr",
                "start":end,"end":end,"recorded_on":end,"currency":currency,
                "value":{"units":0,"scale":2,"unit":"currency"},
                "evidence":["knowledge/meetings/2026-04-29-run-creation"]
            }),
        );
    }
    put(
        dir,
        "metrics/snapshots/legacy",
        &json!({
            "metric":"metrics/definitions/mrr","date":"2026-05-31","value":0
        }),
    );
    let result = review(dir, "2026-06-01");
    let summary = &result["metric_freshness"];
    assert_eq!(summary["current_scopes"], 2);
    assert_eq!(summary["stale_scopes"], 1);
    assert_eq!(summary["stale_metrics"], 1);
    assert_eq!(result["warnings"], 1);
    put(
        dir,
        "metrics/snapshots/unknown",
        &json!({
            "metric":"metrics/definitions/missing","date":"2026-05-31","value":0
        }),
    );
    command(dir)
        .args(["--metric-freshness", "--as-of", "2026-06-01"])
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn survey_freshness_is_private_and_needs_an_explicit_review_day() {
    let tmp = fixture(&[
        "entity/company",
        "people/engagement/january-handoffs",
        "metrics/definitions/survey-response",
        "metrics/observations/january-response",
    ]);
    let dir = tmp.path();
    command(dir).arg("--metric-freshness").assert().failure();
    let default = command(dir)
        .args(["--as-of", "2026-01-30"])
        .assert()
        .success();
    assert!(!String::from_utf8_lossy(&default.get_output().stdout).contains("survey-response"));
    command(dir)
        .args(["--metric-freshness", "--as-of", "2026-02-29"])
        .assert()
        .failure()
        .stdout("");
    assert_eq!(
        review(dir, "2026-01-30")["metric_freshness"]["unavailable_metrics"],
        1
    );
    assert_eq!(
        review(dir, "2026-01-31")["metric_freshness"]["current_scopes"],
        1
    );
    assert_eq!(
        review(dir, "2026-02-28")["metric_freshness"]["current_scopes"],
        1
    );
    assert_eq!(
        review(dir, "2026-03-01")["metric_freshness"]["stale_scopes"],
        1
    );
    for format in ["text", "json", "yaml"] {
        for day in ["2026-01-30", "2026-03-01"] {
            let result = command(dir)
                .args(["--as-of", day, "--metric-freshness", "--format", format])
                .assert()
                .success();
            let public = String::from_utf8_lossy(&result.get_output().stdout);
            assert!(public.contains("known scopes"));
            for marker in [
                "survey-response",
                "january-handoffs",
                "entity/acme-corp",
                "78.95",
                "7895",
                "2026-01-26",
            ] {
                assert!(!public.contains(marker), "private marker {marker}");
            }
        }
    }
}
