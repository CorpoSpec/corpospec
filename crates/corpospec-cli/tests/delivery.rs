//! Exercise the public delivery evidence in isolation. Keep all mutations
//! in a temporary directory, including filenames that differ from record ids.
use assert_cmd::{Command, cargo::cargo_bin};
use serde_json::Value;
use std::{fs, path::Path};
use tempfile::TempDir;

fn fixture(company: &str, paths: &[&str]) -> TempDir {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(company);
    let temp = tempfile::tempdir().unwrap();
    for path in paths {
        let to = temp.path().join(path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(source.join(path), to).unwrap();
    }
    temp
}

fn replace(dir: &TempDir, path: &str, before: &str, after: &str) {
    let path = dir.path().join(path);
    let source = fs::read_to_string(&path).unwrap();
    assert_eq!(source.matches(before).count(), 1);
    fs::write(path, source.replace(before, after)).unwrap();
}

fn run(dir: &TempDir, args: &[&str], code: i32) -> Value {
    let result = Command::new(cargo_bin!("corpospec"))
        .args(args)
        .args(["--format", "json", "--corpospec-dir"])
        .arg(dir.path())
        .assert()
        .code(code);
    serde_json::from_slice(&result.get_output().stdout).unwrap()
}

const CHECK: &[&str] = &["validate", "--layer", "4"];

#[test]
fn earlier_product_inventory_blocks_the_acme_build_even_when_the_link_resolves() {
    let sbom = "legal/security/sbom/server-1.8.0.yaml";
    let dir = fixture(
        "acme",
        &[
            "manifest.yaml",
            "operations/services/api.yaml",
            "people/team/raj-patel.yaml",
            "operations/releases/server-1-8-0.yaml",
            "product/overview.yaml",
            sbom,
        ],
    );
    let plan = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/flows/lifecycle/release.json"
    );
    let build = &["lifecycle", "--plan", plan, "--require", "build"];
    assert_eq!(run(&dir, CHECK, 0)["total_errors"], 0);
    let stages = &run(&dir, build, 0)["stages"];
    assert_eq!(stages[1]["status"], "observed");
    assert_eq!(stages[2]["status"], "missing");
    replace(
        &dir,
        sbom,
        "subject_version: 1.8.0",
        "subject_version: 1.7.0",
    );
    assert_eq!(run(&dir, CHECK, 1)["total_errors"], 1);
    let stages = &run(&dir, build, 1)["stages"];
    assert_eq!(stages[1]["status"], "missing");
    assert!(stages[1]["checks"].as_array().unwrap().iter().any(|entry| {
        entry["failed_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field == "subject_version")
    }));
}

#[test]
fn swapped_host_agreements_and_a_later_experiment_flag_are_rejected() {
    let east = "commercial/customers/copper-yard.yaml";
    let west = "commercial/customers/reed-quay.yaml";
    let dir = fixture(
        "relay",
        &[
            east,
            west,
            "legal/contracts/agreements/copper-yard.yaml",
            "legal/contracts/agreements/reed-quay.yaml",
        ],
    );
    assert_eq!(run(&dir, CHECK, 0)["total_errors"], 0);
    let copper = "legal/contracts/agreements/copper-yard";
    let reed = "legal/contracts/agreements/reed-quay";
    replace(&dir, east, copper, reed);
    replace(&dir, west, reed, copper);
    assert_eq!(run(&dir, CHECK, 1)["total_errors"], 2);

    let test = "operations/experiments/checkout-flow-v2.yaml";
    let dir = fixture(
        "acme",
        &[
            test,
            "operations/feature-flags/checkout-flow-v2.yaml",
            "operations/feature-flags/ai-suggestions-inline.yaml",
        ],
    );
    assert_eq!(run(&dir, CHECK, 0)["total_errors"], 0);
    replace(
        &dir,
        test,
        "operations/feature-flags/checkout-flow-v2",
        "operations/feature-flags/ai-suggestions-inline",
    );
    assert_eq!(run(&dir, CHECK, 1)["total_errors"], 1);
}
