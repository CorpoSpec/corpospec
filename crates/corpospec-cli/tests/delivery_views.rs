//! The saved review is exactly the private CLI projection, even for an open gap.
use assert_cmd::Command;
use serde_json::Value;
use std::{fs, path::PathBuf};
use tempfile::tempdir;

#[test]
fn offline_delivery_views_keep_their_scope_and_never_overwrite_an_earlier_review() {
    let root = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    );
    for (name, company, day, code) in [
        ("workforce", "acme", "2026-01-26", 1),
        ("workforce", "acme", "2026-04-07", 0),
        ("sessions", "swim", "2026-05-09", 1),
        ("sessions", "swim", "2026-05-18", 0),
        ("sessions", "forge", "2026-05-01", 1),
    ] {
        let dir = tempdir().unwrap();
        let file = dir.path().join("report.html");
        let run = |day: &str| {
            let mut c = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
            c.args(["report", name, "--corpospec-dir"])
                .arg(root.join(company))
                .args(["--as-of", day, "--check", "--format", "json", "--html"])
                .arg(&file);
            c
        };
        run("2026-02-29").assert().failure();
        assert!(!file.exists());
        let response = run(day).assert().code(code);
        let body: Value = serde_json::from_slice(&response.get_output().stdout).unwrap();
        let page = fs::read_to_string(&file).unwrap();
        let data = page
            .split_once("id=\"data\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert_eq!(serde_json::from_str::<Value>(data).unwrap(), body);
        for private in [
            "people/team/",
            "evidence/",
            "commercial/customers/",
            "invoice_number",
            "payroll/",
        ] {
            assert!(!page.contains(private));
        }
        let failure = run("2026-08-01").assert().failure();
        assert!(failure.get_output().stdout.is_empty());
        assert_eq!(fs::read_to_string(file).unwrap(), page);
    }
}
