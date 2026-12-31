//! Public examples and disposable variants only.
use assert_cmd::Command;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn example(name: &str) -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join(name)
}

fn review(company: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "readiness", "--as-of", day, "--corpospec-dir"])
        .arg(company);
    cmd
}

fn private(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for marker in [
        "people/team/",
        "people/roles/",
        "@",
        "Raj Patel",
        "Datadog",
        "aws rds",
        "security/dr/tests",
        "do-not-share",
    ] {
        assert!(!text.contains(marker), "private data in report");
    }
}
fn gated(cmd: &mut Command, passed: bool) -> Value {
    let result = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!passed));
    let out = result.get_output();
    private(&out.stdout);
    private(&out.stderr);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["passed"], passed);
    v
}

fn row<'a>(v: &'a Value, path: &str) -> &'a Value {
    v["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == path)
        .unwrap()
}

const ARTICLE: &str = "knowledge/artefacts/run-creation-review";
const RESTORE: &str = "operations/runbooks/postgres-failover";

#[test]
fn current_article_leads_to_an_overdue_drill_and_a_separate_draft() {
    let root = example("acme");
    let due = gated(review(&root, "2026-07-01").args(["--from", ARTICLE]), true);
    assert_eq!(row(&due, RESTORE)["timing"], "due_today");
    let report = gated(review(&root, "2026-07-15").args(["--from", ARTICLE]), false);
    assert_eq!(row(&report, ARTICLE)["timing"], "current");
    assert_eq!(row(&report, RESTORE)["timing"], "overdue");
    assert!(
        report["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["field"] == "references[3]" && e["target"] == RESTORE)
    );
    assert!(!report.to_string().contains("customer-comms"));
    let api = gated(
        review(&root, "2026-07-15").args(["--from", "operations/services/api.yaml"]),
        false,
    );
    assert_eq!(
        row(&api, "operations/runbooks/customer-comms")["status"],
        "draft"
    );
    assert_eq!(
        row(&api, "operations/dr/postgres-prod")["test"]["outcome"],
        "passed_with_observations"
    );
    assert_eq!(
        api["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["path"] == RESTORE)
            .count(),
        1
    );
}

#[test]
fn review_dates_respect_independent_company_scope() {
    for (name, day, passed) in [
        ("studio", "2026-06-30", true),
        ("fieldwork", "2026-07-01", false),
        ("forge", "2026-05-01", true),
        ("roastery", "2026-08-17", false),
        ("roastery", "2026-08-18", true),
        ("relay", "2026-06-05", true),
        ("swim", "2026-12-18", false),
        ("creator-acme", "2026-12-18", false),
    ] {
        let v = gated(&mut review(&example(name), day), passed);
        if name == "creator-acme" {
            assert_eq!(v["records"].as_array().unwrap().len(), 0);
        }
        if name == "swim" {
            let r = row(&v, "operations/runbooks/roster-mismatch");
            assert_eq!(r["execution"]["date"], "2026-04-18");
            assert_eq!(r["drilled"], "2026-03-28");
            assert_eq!(r["timing"], "overdue");
        }
        if name == "roastery" && !passed {
            assert!(!v.to_string().contains("2026-08-18"));
        }
    }
}

fn copy(src: &Path, dest: &Path) {
    fs::create_dir_all(dest).unwrap();
    for file in fs::read_dir(src).unwrap() {
        let file = file.unwrap();
        let kind = file.file_type().unwrap();
        let out = dest.join(file.file_name());
        if kind.is_dir() {
            copy(&file.path(), &out);
        } else {
            assert!(kind.is_file());
            fs::copy(file.path(), out).unwrap();
        }
    }
}

fn mutate(root: &Path, file: &str, modify: impl FnOnce(&mut Value)) {
    let path = root.join(format!("{file}.yaml"));
    let mut value: Value = serde_yaml::from_slice(&fs::read(&path).unwrap()).unwrap();
    modify(&mut value);
    fs::write(&path, serde_yaml::to_string(&value).unwrap()).unwrap();
}

fn rejected(cmd: &mut Command) {
    let result = cmd.args(["--format", "json"]).assert().failure();
    assert!(result.get_output().stdout.is_empty());
    private(&result.get_output().stderr);
}

#[test]
fn unchanged_text_does_not_staff_a_role_and_incident_work_does_not_renew_a_drill() {
    const RUN: &str = "operations/runbooks/duplicate-receipts";
    const SERVICE: &str = "operations/services/settlement-queue";
    let tmp = tempfile::tempdir().unwrap();
    let company = tmp.path();
    copy(&example("relay"), company);
    let select =
        |date: &str, passed| gated(review(company, date).args(["--from", SERVICE]), passed);
    mutate(company, RUN, |r| {
        r["owner"] = "people/roles/platform".into();
        r["next_drill_due"] = "2026-05-01".into();
    });
    let pre = select("2026-05-01", true);
    assert!(row(&pre, RUN)["execution"].is_null());
    let post = select("2026-05-14", false);
    assert_eq!(row(&post, RUN)["execution"]["outcome"], "passed");
    assert_eq!(row(&post, RUN)["timing"], "overdue");
    mutate(company, "people/team/joa-tarn", |p| {
        p["status"] = "departed".into();
        p["end_date"] = "2026-04-30".into();
    });
    select("2026-04-30", true);
    assert_eq!(
        row(&select("2026-05-01", false), RUN)["owner"],
        "unconfirmed"
    );
    mutate(company, "people/team/ira-fen", |p| {
        p["role"] = "people/roles/platform".into()
    });
    select("2026-05-01", true);
    mutate(company, "people/team/ira-fen", |p| {
        p["status"] = "on-leave".into()
    });
    select("2026-05-01", false);
    mutate(company, "people/team/ira-fen", |p| {
        p["status"] = "active".into();
        p["start_date"] = "2026-04-29".into();
    });
    assert_eq!(
        row(&select("2026-05-01", true), RUN)["owner"],
        "later_start"
    );
    mutate(company, "people/team/nora-kest", |p| {
        p["status"] = "on-leave".into()
    });
    let uncovered = select("2026-05-01", false);
    assert!(
        row(&uncovered, "operations/sops/settle-returns")["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["code"] == "role")
    );
}

#[test]
fn each_task_needs_one_declared_lane_and_its_role_must_cover_the_service_entity() {
    const PROCESS: &str = "operations/processes/sleeve-lot";
    const PLAN: &str = "operations/bcp/inspection-outage";
    const ROLE: &str = "people/roles/materials-planner";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy(&example("forge"), root);
    let scope = |pass| gated(review(root, "2026-05-13").args(["--from", PLAN]), pass);
    let finding = |code: &str| {
        let report = scope(false);
        assert!(
            row(&report, PROCESS)["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["code"] == code),
            "{report}"
        );
    };
    mutate(root, PROCESS, |v| {
        v["nodes"][1]["lane"] = "do-not-share".into()
    });
    finding("node_lane");
    mutate(root, PROCESS, |v| {
        let lane = v["lanes"][0].clone();
        v["nodes"][1]["lane"] = lane["id"].clone();
        v["lanes"].as_array_mut().unwrap().push(lane);
    });
    finding("lane_id");
    mutate(root, PROCESS, |v| {
        v["lanes"].as_array_mut().unwrap().pop();
    });

    fs::copy(
        root.join("entity/company.yaml"),
        root.join("entity/partner.yaml"),
    )
    .unwrap();
    mutate(root, "entity/partner", |v| {
        v["id"] = "entity/partner".into();
        v["legal_name"] = "Independent example".into();
    });
    mutate(root, ROLE, |v| {
        v["custom"] = serde_json::json!({"employment_entity":"entity/partner"});
    });
    finding("lane");
    mutate(root, ROLE, |v| {
        v["custom"]["employment_entity"] = "entity/company".into()
    });
    scope(true);
}

#[test]
fn evidence_needs_visible_instructions_and_a_usable_body_reference() {
    const SOP: &str = "operations/sops/dispatch";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy(&example("forge"), root);
    let scope = |pass| gated(review(root, "2026-05-13").args(["--from", SOP]), pass);
    mutate(root, SOP, |v| {
        v["steps"][0]["acceptance_criterion"] = "\u{200b}\n\u{2800}".into();
    });
    assert_eq!(
        row(&scope(false), SOP)["findings"][0]["code"],
        "instructions"
    );
    mutate(root, SOP, |v| {
        v["steps"][0]["acceptance_criterion"] = "Inspect the count.\nConfirm the lot.".into();
    });
    scope(true);

    let acme = root.join("copy");
    copy(&example("acme"), &acme);
    mutate(&acme, ARTICLE, |v| v["body_ref"] = "evidence/..".into());
    let report = gated(review(&acme, "2026-05-13").args(["--from", ARTICLE]), false);
    assert_eq!(row(&report, ARTICLE)["findings"][0]["code"], "body");
}

#[test]
fn step_order_uses_typed_ordinals_and_rejects_ambiguous_numbers() {
    const SOP: &str = "operations/sops/dispatch";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy(&example("forge"), root);
    for (index, ordinal) in [(0, Value::from(2.0)), (2, Value::from(i64::MAX))] {
        mutate(root, SOP, |v| v["steps"][index]["ordinal"] = ordinal);
        let report = gated(review(root, "2026-05-13").args(["--from", SOP]), false);
        assert_eq!(row(&report, SOP)["findings"][0]["code"], "steps");
        mutate(root, SOP, |v| {
            v["steps"][index]["ordinal"] = (index + 1).into()
        });
    }
    gated(review(root, "2026-05-13").args(["--from", SOP]), true);
}

#[test]
fn failed_tests_cannot_hide_behind_order_or_future_and_pre_revision_tests() {
    const PLAN: &str = "operations/bcp/inspection-outage";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    copy(&example("forge"), root);
    let scope = |date: &str, pass| gated(review(root, date).args(["--from", PLAN]), pass);
    mutate(root, PLAN, |v| {
        let mut failure = v["tests"][0].clone();
        failure["objectives_met"] = false.into();
        let mut future = v["tests"][0].clone();
        future["conducted_on"] = "2026-06-15".into();
        let tests = v["tests"].as_array_mut().unwrap();
        tests.insert(0, failure);
        tests.insert(0, future);
    });
    let report = scope("2026-06-14", false);
    assert_eq!(row(&report, PLAN)["test"]["outcome"], "failed");
    assert!(!report.to_string().contains("2026-06-15"));
    scope("2026-06-15", true);
    mutate(root, PLAN, |v| v["effective_from"] = "2026-06-16".into());
    assert!(row(&scope("2026-06-17", false), PLAN)["test"].is_null());
    mutate(root, "operations/sops/dispatch", |v| {
        v["status"] = "retired".into()
    });
    let process = gated(
        review(root, "2026-06-17").args(["--from", "operations/processes/sleeve-lot"]),
        false,
    );
    assert_eq!(process["links"].as_array().unwrap().len(), 6);
    assert_eq!(process["records"].as_array().unwrap().len(), 4);
}

#[test]
fn aliases_privacy_and_fail_closed_guards() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("relay");
    copy(&example("relay"), &root);
    const RUN: &str = "operations/runbooks/duplicate-receipts";
    let html = tmp.path().join("private.html");
    mutate(&root, RUN, |r| {
        r["steps"][0]["command"] = "do-not-share </script>".into();
        r["recent_executions"][0]["notes"] = "do-not-share".into();
    });
    fs::rename(
        root.join(format!("{RUN}.yaml")),
        root.join("operations/runbooks/local.yaml"),
    )
    .unwrap();
    let output = gated(
        review(&root, "2026-12-18")
            .args(["--from", RUN, "--html"])
            .arg(&html),
        false,
    );
    let source = fs::read_to_string(&html).unwrap();
    let payload = source
        .split_once("<script type=\"application/json\" id=\"data\">")
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    private(payload.as_bytes());
    assert_eq!(serde_json::from_str::<Value>(payload).unwrap(), output);
    assert_eq!(output["from"], "operations/runbooks/local");
    assert!(source.contains("default-src 'none'") && !source.contains("innerHTML"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&html).unwrap().permissions().mode() & 0o077, 0);
    }
    rejected(review(&root, "2026-01-01").arg("--html").arg(&html));
    assert_eq!(fs::read_to_string(html).unwrap(), source);
    let text = review(&root, "2026-12-18")
        .args(["--from", RUN])
        .assert()
        .success();
    private(&text.get_output().stdout);
    assert!(
        String::from_utf8_lossy(&text.get_output().stdout).contains("Drill overdue  2026-12-17")
    );
    for key in ["../outside", "do-not-share", "people/team/ira-fen"] {
        rejected(review(&root, "2026-06-15").args(["--from", key]));
    }
    rejected(&mut review(&root, "2026-02-29"));
    rejected(&mut review(&root, "0000-01-01"));
    fs::create_dir(root.join("notes")).unwrap();
    fs::write(root.join("notes/local.yaml"), format!("id: {RUN}\n")).unwrap();
    rejected(&mut review(&root, "2026-06-15"));
}

#[test]
fn invalid_extensions_and_linked_outside_files_cannot_disappear() {
    let tmp = tempfile::tempdir().unwrap();
    copy(&example("studio"), tmp.path());
    let src = tmp.path().join("operations/sops/drawing-release.yaml");
    fs::rename(&src, src.with_extension("yml")).unwrap();
    rejected(&mut review(tmp.path(), "2026-04-20"));
    #[cfg(unix)]
    {
        fs::rename(src.with_extension("yml"), &src).unwrap();
        std::os::unix::fs::symlink(&src, tmp.path().join("operations/sops/another.yaml")).unwrap();
        rejected(&mut review(tmp.path(), "2026-04-20"));
    }
}
