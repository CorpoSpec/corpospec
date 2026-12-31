//! Public registers and disposable mutations. No real minutes or party data.
use assert_cmd::Command;
use corpospec_validate::yaml::Budget;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const FORGE: &str = "knowledge/meetings/2026-03-26-release";
const ACME: &str = "knowledge/meetings/2026-04-29-run-creation";

fn copy(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for file in fs::read_dir(src).unwrap() {
        let file = file.unwrap();
        let target = dst.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            copy(&file.path(), &target);
        } else {
            fs::copy(file.path(), target).unwrap();
        }
    }
}

fn company(name: &str) -> TempDir {
    let dir = tempdir().unwrap();
    let examples = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    );
    copy(&examples.join(name), dir.path());
    dir
}

fn read(root: &Path, stem: &str) -> Value {
    Budget::default()
        .parse(&fs::read(root.join(format!("{stem}.yaml"))).unwrap())
        .unwrap()
}

fn write(root: &Path, stem: &str, v: &Value) {
    fs::write(
        root.join(format!("{stem}.yaml")),
        serde_json::to_string(v).unwrap(),
    )
    .unwrap();
}

fn review(root: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "meetings", "--as-of", day, "--corpospec-dir"])
        .arg(root);
    cmd
}

fn private(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for marker in [
        "people/",
        "knowledge/",
        "entity/",
        "governance/",
        "leena",
        "do-not-share",
        "@",
    ] {
        assert!(!text.contains(marker), "source metadata exposed");
    }
}

fn checked(cmd: &mut Command, passes: bool) -> Value {
    let result = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!passes));
    let out = result.get_output();
    private(&out.stdout);
    private(&out.stderr);
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["passed"], passes);
    r
}

fn invalid(cmd: &mut Command) {
    let result = cmd.arg("--format=json").assert().failure();
    assert!(result.get_output().stdout.is_empty());
    private(&result.get_output().stderr);
}

#[test]
fn deadlines_are_inclusive_and_late_work_closes_only_on_its_completion_day() {
    let dir = company("forge");
    let root = dir.path();
    let mut v = read(root, FORGE);
    v["minutes_approved_on"] = json!("2026-03-27");
    v["action_items"][0]["completed"] = json!(true);
    v["action_items"][0]["completed_on"] = json!("2026-07-05");
    write(root, FORGE, &v);
    for (day, status, pass) in [
        ("2026-03-26", "upcoming", false),
        ("2026-03-27", "upcoming", true),
        ("2026-07-03", "due", true),
        ("2026-07-04", "overdue", false),
        ("2026-07-05", "completed_late", true),
    ] {
        let r = checked(&mut review(root, day), pass);
        let a = &r["meetings"][0]["actions"][0];
        assert_eq!(a["status"], status);
        let done = day == "2026-07-05";
        assert_eq!(r["actions"]["open"], usize::from(!done));
        assert_eq!(r["actions"]["late"], usize::from(done));
        assert_eq!(r["actions"]["completed"], usize::from(done));
        assert_eq!(a["owner_in_service"].is_null(), done);
        assert_eq!(r.to_string().contains("2026-07-05"), done);
    }
    v["action_items"][0]["completed_on"] = Value::Null;
    write(root, FORGE, &v);
    let r = checked(&mut review(root, "2026-07-03"), false);
    assert_eq!(r["actions"]["due"], 1);
    assert_eq!(r["meetings"][0]["actions"][0]["undated_completion"], true);
}

#[test]
fn unknown_weights_do_not_become_zero_and_proxies_need_review() {
    let dir = company("forge");
    let root = dir.path();
    let mut v = read(root, FORGE);
    v["minutes_approved_on"] = json!("2026-03-26");
    let run = |value: &Value, pass| {
        write(root, FORGE, value);
        checked(&mut review(root, "2026-06-07"), pass)
    };
    // Units apply separately to each motion, even on the same day.
    let mut second = v["resolutions"][0].clone();
    second["id"] = json!("second");
    v["resolutions"].as_array_mut().unwrap().push(second);
    let record = &run(&v, true)["meetings"][0];
    assert_eq!(record["motions"][1]["comparison"], "within_present_units");
    assert_eq!(record["attendance"]["present_units"], "3");
    v["attendees"][1]["attended"] = json!(false);
    let proxy = run(&v, false);
    assert_eq!(
        proxy["meetings"][0]["motions"][0]["comparison"],
        "check_proxy"
    );
    assert_eq!(proxy["meetings"][0]["attendance"]["present_units"], "2");
    assert_eq!(proxy["meetings"][0]["attendance"]["listed_units"], "3");
    v["attendees"][1]["attended"] = json!(true);
    v["attendees"][1]["voting_units"] = Value::Null;
    let unknown = run(&v, true);
    assert!(unknown["meetings"][0]["attendance"]["present_units"].is_null());
    assert_eq!(
        unknown["meetings"][0]["motions"][0]["comparison"],
        "unknown_weights"
    );
    v["resolutions"][0]["outcome"] = json!("failed");
    let check = run(&v, false);
    assert_eq!(
        check["meetings"][0]["motions"][0]["recorded_outcome"],
        "failed"
    );
    assert_eq!(
        check["meetings"][0]["motions"][0]["matches_simple_majority"],
        false
    );
    v["resolutions"][0]["outcome"] = json!("deferred");
    assert!(run(&v, true)["meetings"][0]["motions"][0]["matches_simple_majority"].is_null());
    v["attendees"][0]["attended"] = json!(false);
    assert_eq!(
        run(&v, false)["meetings"][0]["attendance"]["chair_present"],
        false
    );
}

#[test]
fn written_consent_distinguishes_approval_from_an_unknown_tally_basis() {
    let dir = company("forge");
    let root = dir.path();
    let mut v = read(root, FORGE);
    v["format"] = json!("written_consent");
    v["duration_minutes"] = json!(0);
    v["attendees"] = json!([]);
    v["minutes_approved_on"] = json!("2026-03-27");
    write(root, FORGE, &v);
    let before = checked(&mut review(root, "2026-03-26"), false);
    assert!(before["meetings"][0]["minutes_approved_on"].is_null());
    let after = checked(&mut review(root, "2026-03-27"), false);
    assert_eq!(after["meetings"][0]["attendance"]["present"], 0);
    assert!(after["meetings"][0]["attendance"]["present_units"].is_null());
    assert_eq!(
        after["meetings"][0]["motions"][0]["comparison"],
        "unknown_weights"
    );
    // Written consent does not require physical presence. A claimed vote
    // without any participation record still needs review.
    v["resolutions"] = json!([]);
    write(root, FORGE, &v);
    checked(&mut review(root, "2026-03-27"), true);
    v["format"] = json!("inperson");
    v["duration_minutes"] = json!(30);
    write(root, FORGE, &v);
    checked(&mut review(root, "2026-03-27"), false);
}

#[test]
fn ownership_is_current_while_open_and_external_attendees_are_not_assumed_staff() {
    let dir = company("acme");
    let root = dir.path();
    let mut v = read(root, ACME);
    v["action_items"][1]["owner"] = json!("people/team/niko-stein");
    write(root, ACME, &v);
    let current = checked(
        review(root, "2026-04-30").args(["--entity", "entity/company"]),
        false,
    );
    assert_eq!(
        current["meetings"][0]["actions"][1]["owner_in_service"],
        false
    );
    let closed = checked(
        review(root, "2026-05-01").args(["--entity", "entity/acme-corp"]),
        true,
    );
    assert!(closed["meetings"][0]["actions"][1]["owner_in_service"].is_null());
    let other = checked(
        review(root, "2026-05-01").args(["--entity", "entity/acme-eu-gmbh"]),
        false,
    );
    assert!(other["meetings"].as_array().unwrap().is_empty());
    invalid(review(root, "2026-05-01").args(["--entity", "people/team/do-not-share"]));
    invalid(&mut review(root, "2026-02-29"));
}

#[test]
fn contradictory_records_fail_company_validation_before_projection_or_cutoff_filtering() {
    let dir = company("forge");
    let root = dir.path();
    let mut original = read(root, FORGE);
    original["minutes_approved_on"] = Value::Null;
    original["action_items"][0]["completed_on"] = Value::Null;
    for (path, value) in [
        ("/duration_minutes", json!(-1)),
        ("/minutes_approved_on", json!("2026-03-25")),
        ("/retention_until", json!("2026-03-25")),
        ("/action_items/0/due_date", json!("2026-03-25")),
        ("/action_items/0/completed_on", json!("2026-03-27")),
        ("/attendees/0/voting_units", json!(-1)),
        ("/resolutions/0/votes_for", json!(-1)),
        ("/resolutions/0/votes_against", json!(0.0000000001)),
        ("/resolutions/0/abstentions", json!(0.000000001)),
        ("/action_items/0/description", json!("\u{200b}")),
        ("/resolutions/0/id", json!(" ")),
    ] {
        let mut v = original.clone();
        *v.pointer_mut(path).unwrap() = value;
        write(root, FORGE, &v);
        let output = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
            .args(["validate", "--format", "json", "--corpospec-dir"])
            .arg(root)
            .assert()
            .failure();
        assert!(
            String::from_utf8_lossy(&output.get_output().stdout).contains("Layer 4"),
            "{path}"
        );
        invalid(&mut review(root, "2026-01-01"));
    }
    let mut old = original.clone();
    old["action_items"][0]["completed"] = true.into();
    old["action_items"][0]["completed_on"] = "2026-03-25".into();
    write(root, FORGE, &old);
    invalid(&mut review(root, "2026-07-01"));
    for field in ["action_items", "resolutions"] {
        let mut copy = original.clone();
        let same = copy[field][0].clone();
        copy[field].as_array_mut().unwrap().push(same);
        write(root, FORGE, &copy);
        invalid(&mut review(root, "2026-07-01"));
    }
}

#[test]
fn canonical_people_count_once_and_serializers_withhold_source_paths_and_text() {
    let dir = company("forge");
    let root = dir.path();
    let mut v = read(root, FORGE);
    let alias = "people/team/do-not-share";
    fs::rename(
        root.join("people/team/maren-rowick.yaml"),
        root.join(format!("{alias}.yaml")),
    )
    .unwrap();
    v["chair"] = json!(alias);
    v["title"] = json!("do-not-share");
    v["agenda"] = json!(["do-not-share"]);
    v["resolutions"][0]["motion"] = json!("do-not-share");
    v["resolutions"][0]["id"] = json!("do-not-share");
    v["action_items"][0]["id"] = json!("do-not-share");
    v["action_items"][0]["description"] = json!("do-not-share");
    v["minutes_ref"] = json!("evidence/do-not-share.pdf");
    write(root, FORGE, &v);
    let renamed = root.join("knowledge/meetings/do-not-share.yaml");
    fs::rename(root.join(format!("{FORGE}.yaml")), &renamed).unwrap();
    for format in ["text", "json", "yaml"] {
        let result = review(root, "2026-04-01")
            .args(["--format", format])
            .assert()
            .success();
        private(&result.get_output().stdout);
        private(&result.get_output().stderr);
    }
    let report = checked(&mut review(root, "2026-04-01"), false);
    assert_eq!(report["meetings"][0]["attendance"]["chair_present"], true);
    let mut second = v["attendees"][0].clone();
    second["person"] = json!(alias);
    v["attendees"].as_array_mut().unwrap().push(second);
    fs::write(renamed, serde_json::to_string(&v).unwrap()).unwrap();
    invalid(&mut review(root, "2026-04-01"));
}

#[test]
fn nonstandard_filenames_and_local_shadow_documents_cannot_hide_work() {
    let dir = company("relay");
    let root = dir.path();
    let stem = "knowledge/meetings/2026-06-03-settlement";
    let path = root.join(format!("{stem}.yaml"));
    let other = path.with_extension("yml");
    fs::rename(&path, &other).unwrap();
    invalid(&mut review(root, "2026-06-04"));
    fs::rename(other, path).unwrap();
    fs::create_dir_all(root.join("local")).unwrap();
    write(root, "local/do-not-share", &json!({"id":stem}));
    invalid(&mut review(root, "2026-06-04"));
}
