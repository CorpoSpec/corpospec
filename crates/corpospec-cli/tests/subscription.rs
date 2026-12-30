use corpospec_ontology::flow::Flow;
use std::process::Command;

#[test]
fn cli_compare_reports_the_same_runs_and_signed_differences() {
    let source = include_str!("../../../examples/flows/subscription.json");
    let model: Flow = serde_json::from_str(source).expect("subscription program");
    let bin = assert_cmd::cargo::cargo_bin!("corpospec");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/flows/subscription.json");
    let result = Command::new(bin)
        .args(["flow", "compare"])
        .arg(path)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        report["runs"],
        serde_json::to_value(model.run().unwrap()).unwrap()
    );
    assert_eq!(report["baseline"], "normal");
    assert_eq!(report["alternatives"][0]["delta"]["cash"], -39_000);
    assert_eq!(report["alternatives"][1]["delta"]["delivered"], -74);
    assert_eq!(report["alternatives"][1]["delta"]["closed"], 1);
}
