//! The same close must reproduce from local records in both analytical views.
use assert_cmd::{Command, cargo::cargo_bin};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/relay")
}

fn company() -> TempDir {
    fn copy(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let target = dst.join(entry.file_name());
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                copy(&entry.path(), &target);
            } else if kind.is_file() {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(&example(), dir.path());
    dir
}

fn edit(dir: &Path, record: &str, change: impl FnOnce(&mut Value)) {
    let file = dir.join(record).with_extension("yaml");
    let mut value: Value = serde_yaml::from_slice(&fs::read(&file).unwrap()).unwrap();
    change(&mut value);
    fs::write(file, value.to_string()).unwrap();
}

fn fees(dir: &Path, code: i32) -> Value {
    let result = Command::new(cargo_bin!("corpospec"))
        .args(["flow", "run"])
        .arg(example().join("../flows/relay.json"))
        .args(["--format", "json", "--corpospec-dir"])
        .arg(dir)
        .assert()
        .code(code);
    serde_json::from_slice(&result.get_output().stdout).unwrap()
}

#[test]
fn booked_delivered_invoiced_and_received_fees_reproduce_per_host() {
    let report = fees(&example(), 0);
    let run = &report["runs"][0];
    let amounts = &run["periods"][0]["balances"];
    assert_eq!(report["facts"].as_array().unwrap().len(), 29);
    assert_eq!(run["checks"].as_array().unwrap().len(), 15);
    for (host, amount) in [("copper-yard", 1140), ("reed-quay", 570)] {
        for source in ["booking-fees", "delivery-fees", "invoice", "cash"] {
            assert_eq!(amounts[format!("{source}-{host}")], amount);
        }
    }
    assert_eq!(amounts["receipts"], 1710);
    assert_eq!(amounts["captured"], 12000);
    assert_eq!(amounts["refunded"], 600);
    assert_eq!(amounts["refund-rate"], 5);
}

#[test]
fn a_matching_total_alone_cannot_cover_wrong_receipts_or_changed_evidence() {
    let dir = company();
    for (host, amount) in [("copper-yard", 570), ("reed-quay", 1140)] {
        edit(
            dir.path(),
            &format!("financials/subledger/bank-transactions/may-{host}"),
            |v| v["amount"] = amount.into(),
        );
    }
    let report = fees(dir.path(), 1);
    let run = &report["runs"][0];
    assert_eq!(run["periods"][0]["balances"]["receipts"], 1710);
    assert_eq!(
        run["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["passed"] == false)
            .count(),
        2
    );

    for (record, field, amount, failed) in [
        (
            "commercial/plans/day-hire",
            "/brackets/0/unit_price",
            14,
            "booking-fees-reed-quay",
        ),
        (
            "operations/executions/may-copper-yard",
            "/accepted/units",
            80,
            "delivery-fees-copper-yard",
        ),
        (
            "financials/subledger/invoices-issued/may-reed-quay",
            "/total_gross",
            3800,
            "invoice-reed-quay",
        ),
        (
            "metrics/observations/may-host-payouts",
            "/value/units",
            9689,
            "fees-from-settlements",
        ),
        (
            "metrics/observations/may-refunded-base",
            "/value/units",
            500,
            "refunded",
        ),
        (
            "metrics/observations/may-captured-bookings-copper-yard",
            "/value/units",
            110,
            "refund-rate",
        ),
        (
            "metrics/observations/may-platform-fees",
            "/value/scale",
            2,
            "whole-unit-scales",
        ),
    ] {
        let dir = company();
        edit(dir.path(), record, |v| {
            *v.pointer_mut(field).unwrap() = amount.into()
        });
        assert!(
            fees(dir.path(), 1)["runs"][0]["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["stock"] == failed && c["passed"] == false),
            "{record}"
        );
    }
}

fn consistency(dir: &Path, day: &str) -> assert_cmd::assert::Assert {
    Command::new(cargo_bin!("corpospec"))
        .args([
            "consistency",
            "--as-of",
            day,
            "--format",
            "json",
            "--corpospec-dir",
        ])
        .arg(dir)
        .assert()
}

fn warnings(dir: &Path, day: &str) -> Value {
    let out = consistency(dir, day).success();
    let report: Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(report["checks_run"], 1);
    assert_eq!(report["errors"], 0);
    report["warnings"].clone()
}

#[test]
fn scoped_readings_cover_a_definition_once_and_only_when_recorded() {
    // Both hosts measure the same metric and month. The May observations
    // became available on June 3, not at month-end or the deposit date.
    assert_eq!(warnings(&example(), "2026-06-02"), 8);
    assert_eq!(warnings(&example(), "2026-06-03"), 0);
    let dir = company();
    let root = dir.path();
    let metric = "metrics/definitions/platform-fees";
    let file = root.join("metrics/observations/may-platform-fees.yaml");
    fs::remove_file(file).unwrap();
    assert_eq!(warnings(root, "2026-06-03"), 1);
    let snapshots = root.join("metrics/snapshots");
    fs::create_dir_all(&snapshots).unwrap();
    let mut batch = json!({"id":"metrics/snapshots/a", "recorded_at":"2026-06-03", "period":"2026-06", "values":[
        {"metric":metric,"value":null}, {"metric":"metrics/definitions/captured-bookings","value":120}
    ]});
    fs::write(snapshots.join("a.yaml"), batch.to_string()).unwrap();
    assert_eq!(warnings(root, "2026-06-03"), 1);
    // A real duplicate among the legacy snapshots remains an input error.
    batch["id"] = "metrics/snapshots/b".into();
    fs::write(snapshots.join("b.yaml"), batch.to_string()).unwrap();
    consistency(root, "2026-06-03").failure().stdout("");
}

#[test]
fn observation_aliases_resolve_only_to_an_unambiguous_local_metric() {
    let dir = company();
    let names = dir.path().join("metrics/definitions");
    fs::rename(names.join("platform-fees.yaml"), names.join("alias.yaml")).unwrap();
    edit(dir.path(), "metrics/observations/may-platform-fees", |v| {
        v["metric"] = "metrics/definitions/alias".into()
    });
    assert_eq!(warnings(dir.path(), "2026-06-03"), 0);
    // Another metric now claims the same name as a previously valid path.
    edit(dir.path(), "metrics/definitions/host-payouts", |v| {
        v["id"] = "metrics/definitions/alias".into()
    });
    consistency(dir.path(), "2026-06-03").failure().stdout("");
}

#[test]
fn legacy_snapshots_use_the_canonical_metric_with_or_without_scoped_readings() {
    let dir = company();
    let root = dir.path();
    let metric = "metrics/definitions/platform-fees";
    let alias = "metrics/definitions/platform-filename";
    fs::rename(
        root.join(format!("{metric}.yaml")),
        root.join(format!("{alias}.yaml")),
    )
    .unwrap();
    let snapshots = root.join("metrics/snapshots");
    fs::create_dir_all(&snapshots).unwrap();
    let batch = json!({"id":"metrics/snapshots/old", "recorded_at":"2026-06-02", "period":"2026-06",
        "values":[{"metric":alias,"value":1710}]});
    fs::write(snapshots.join("old.yaml"), batch.to_string()).unwrap();

    for scoped in [true, false] {
        if !scoped {
            fs::remove_dir_all(root.join("metrics/observations")).unwrap();
        }
        assert_eq!(warnings(root, "2026-06-01"), 8);
        assert_eq!(warnings(root, "2026-06-02"), 7);
        assert_eq!(warnings(root, "2026-06-03"), if scoped { 0 } else { 7 });

        // A single-reading snapshot can refer to the ID and share its
        // closing date with a batch that uses the filename.
        let single = snapshots.join("duplicate.yaml");
        fs::write(
            &single,
            json!({"metric":metric,"date":"2026-06-02","value":1710}).to_string(),
        )
        .unwrap();
        consistency(root, "2026-06-02")
            .failure()
            .stdout("")
            .stderr(predicates::str::contains("Duplicate metric observation"));
        fs::remove_file(single).unwrap();
    }
}

#[test]
fn untyped_ids_cannot_shadow_coverage_inputs() {
    let dir = company();
    let root = dir.path();
    edit(root, "metrics/definitions/platform-fees", |v| {
        v["id"] = "metrics/definitions/alternate".into()
    });
    fs::create_dir_all(root.join("notes")).unwrap();
    let file = root.join("notes/local.yaml");
    fs::write(&file, "id: notes/local\n").unwrap();
    assert_eq!(warnings(root, "2026-06-03"), 0);
    fs::write(&file, "id: metrics/definitions/platform-fees\n").unwrap();
    consistency(root, "2026-06-03").failure().stdout("");
}

#[test]
fn bad_observations_never_produce_a_partial_coverage_report() {
    for (field, changed) in [
        ("/recorded_on", json!("2026-05-30")),
        ("/start", json!("2026-02-29")),
        ("/metric", json!("metrics/definitions/absent")),
        ("/value/units", Value::Null),
        ("/value/unit", json!("count")),
        ("/evidence", json!(["operations/executions/absent"])),
        ("/evidence", json!(["commercial/plans/day-hire"])),
    ] {
        let dir = company();
        edit(dir.path(), "metrics/observations/may-platform-fees", |v| {
            *v.pointer_mut(field).unwrap() = changed
        });
        consistency(dir.path(), "2026-06-03").failure().stdout("");
    }
    let dir = company();
    edit(
        dir.path(),
        "metrics/observations/may-captured-bookings-reed-quay",
        |v| v["dimensions"][0]["value"] = "copper-yard".into(),
    );
    consistency(dir.path(), "2026-06-03").failure().stdout("");
}
