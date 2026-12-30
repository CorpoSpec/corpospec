//! Exercise the public marketplace plan with a fictional succession exercise.
use assert_cmd::Command;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn copy_tree(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        let target = destination.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            assert!(
                kind.is_file() && !target.exists(),
                "unexpected overlay at {target:?}"
            );
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn cli() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
}

#[test]
fn transfer_requires_both_retirement_evidence_and_a_transition_record() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let plans = examples.join("flows/lifecycle");
    let work = tempfile::tempdir().unwrap();
    let data = work.path().join(".corpospec");
    let baseline = work.path().join("complete");
    copy_tree(&examples.join("relay"), &data);
    copy_tree(&plans.join("transition"), &data);

    let result = cli()
        .arg("validate")
        .arg(work.path())
        .args(["--format", "json"])
        .assert()
        .success();
    let report: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    let layers = report["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 7);
    for (index, layer) in layers.iter().enumerate() {
        assert_eq!(layer["layer"], index + 1);
        assert_eq!(layer["passed"], true, "{layer}");
    }

    let inspect = || {
        let mut command = cli();
        command
            .arg("lifecycle")
            .arg(work.path())
            .arg("--plan")
            .arg(plans.join("marketplace.json"))
            .args([
                "--as-of",
                "2026-06-05",
                "--format",
                "json",
                "--require",
                "transfer",
            ]);
        command
    };
    let ready = inspect().assert().success();
    let assessment: Value = serde_json::from_slice(&ready.get_output().stdout).unwrap();
    assert_eq!(assessment["invalid"], 0);
    assert_eq!(assessment["unmapped"], 0);
    let stages = assessment["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 10);
    assert!(stages.iter().all(|stage| stage["status"] == "observed"));
    copy_tree(&data, &baseline);

    // Remove one item at a time from the disposable copy. The same day and
    // baseline keep changes in risk freshness out of these regressions.
    for (missing, expected) in [
        ("product/lifecycle.yaml", json!(["retire", "transfer"])),
        (
            "legal/retention/pilot-exports.yaml",
            json!(["retire", "transfer"]),
        ),
        (
            "entity/lifecycle/company/2026-06-05-acquisition.yaml",
            json!(["transfer"]),
        ),
    ] {
        let removed = work.path().join("withheld.yaml");
        fs::rename(data.join(missing), &removed).unwrap();
        let failed = inspect().arg("--baseline").arg(&baseline).assert().code(1);
        let change: Value = serde_json::from_slice(&failed.get_output().stdout).unwrap();
        assert_eq!(change["invalid"], 0);
        assert_eq!(change["regressions"], expected, "{missing}");
        let stages = change["stages"].as_array().unwrap();
        let stage = |id: &str| stages.iter().find(|s| s["id"] == id).unwrap();
        let transfer = stage("transfer");
        if missing.starts_with("entity/") {
            assert_eq!(stage("retire")["status"], "observed");
            assert_eq!(transfer["status"], "missing");
            assert_eq!(transfer["checks"][0]["selected"], 0);
        } else {
            assert_eq!(stage("retire")["status"], "missing");
            assert_eq!(transfer["status"], "blocked");
            assert_eq!(transfer["blocked_by"], json!(["retire"]));
            assert_eq!(transfer["checks"][0]["matched"], 1);
        }
        fs::rename(&removed, data.join(missing)).unwrap();
    }
}
