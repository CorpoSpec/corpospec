//! Exercise the public inventory command with Forge's actual movement chain
//! and separate, disposable count sheets. Never edit a checked-out example.
use assert_cmd::Command;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const SHOP: &str = "operations/locations/shop";
const DISPATCH: &str = "operations/locations/dispatch";
const OWNER: &str = "entity/company";
const DAY: &str = "2026-05-24";
const OBSERVATION: &str = "metrics/observations/sleeves-dispatch";
const SLEEVE: &str = "FF-0507";
const RING: &str = "WR-0418";
const MARKER: &str = "private-marker";

fn forge() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join("forge")
}

fn stock(dir: &Path) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "stock", "--corpospec-dir"]).arg(dir);
    cmd
}

fn ledger(date: &str) -> Command {
    let mut cmd = stock(&forge());
    cmd.args(["--as-of", date]);
    cmd
}

fn report(cmd: &mut Command, code: i32) -> Value {
    let run = cmd.args(["--format", "json"]).assert().code(code);
    let output = run.get_output();
    for stream in [&output.stdout, &output.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains(MARKER));
    }
    serde_json::from_slice(&output.stdout).unwrap()
}

fn invalid(cmd: &mut Command) {
    let run = cmd.args(["--format", "json"]).assert().failure();
    assert!(run.get_output().stdout.is_empty());
    assert!(!String::from_utf8_lossy(&run.get_output().stderr).contains(MARKER));
}

fn position<'a>(doc: &'a Value, location: &str, lot: &str) -> &'a Value {
    let mut rows = doc["positions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["location"] == location && r["lot"] == lot);
    let row = rows
        .next()
        .unwrap_or_else(|| panic!("missing {location} {lot}"));
    assert!(rows.next().is_none(), "duplicated {location} {lot}");
    row
}

fn sheet() -> Value {
    json!({
        "format_version":1,"entity":OWNER,"location":DISPATCH,"counted_on":DAY,
        "scope":"full","evidence":"inventory/private-marker",
        "lines":[{"item":"product/revisions/m42","lot":SLEEVE,
            "quantity":{"units":36,"scale":0,"unit":"piece"}}]
    })
}

fn counted(dir: &TempDir, day: &str, sheet: &Value) -> Command {
    let path = dir.path().join("count.json");
    fs::write(&path, serde_json::to_vec(sheet).unwrap()).unwrap();
    let mut cmd = ledger(day);
    cmd.arg("--counts").arg(path);
    cmd
}

#[test]
fn forge_cutoffs_preserve_both_legs_of_the_same_transfer_and_exclude_future_shipments() {
    let consumed = report(&mut ledger("2026-05-07"), 0);
    assert_eq!(consumed["positions"].as_array().unwrap().len(), 2);
    assert_eq!(position(&consumed, SHOP, "SB-5A")["book"], "0");
    assert_eq!(position(&consumed, DISPATCH, RING)["book"], "120");

    let transferred = report(&mut ledger("2026-05-08"), 0);
    let shop = position(&transferred, SHOP, SLEEVE);
    let bin = position(&transferred, DISPATCH, SLEEVE);
    assert_eq!(shop["book"], "0");
    assert_eq!(bin["book"], "396");
    let debit = &shop["movements"][1];
    let credit = &bin["movements"][0];
    assert_eq!(debit["id"], "operations/stock-movements/transfer");
    assert_eq!(credit["id"], debit["id"]);
    assert_eq!(debit["sequence"], 2);
    assert_eq!(debit["delta"], "-396");
    assert_eq!(credit["delta"], "396");
    assert_eq!(debit["balance"], "0");
    assert_eq!(credit["balance"], "396");

    let shipped = report(ledger("2026-05-21").arg("--check"), 1);
    assert_eq!(shipped["status"], "book_only");
    assert_eq!(shipped["basis"], "ledger");
    assert_eq!(position(&shipped, DISPATCH, RING)["book"], "0");
    let remaining = position(&shipped, DISPATCH, SLEEVE);
    assert_eq!(remaining["book"], "36");
    assert_eq!(remaining["movements"][1]["delta"], "-360");
    assert_eq!(remaining["finding"], "unchecked");
}

#[test]
fn a_full_count_covers_the_exact_bin_and_may_omit_an_exhausted_lot() {
    let dir = tempdir().unwrap();
    let html = dir.path().join("review.html");
    let out = report(
        counted(&dir, DAY, &sheet())
            .args([
                "--entity",
                OWNER,
                "--location",
                DISPATCH,
                "--check",
                "--html",
            ])
            .arg(&html),
        0,
    );
    assert_eq!(out["status"], "matched");
    assert_eq!(out["basis"], "full_count");
    assert_eq!(out["entity"], OWNER);
    assert_eq!(out["location"], DISPATCH);
    assert_eq!(out["as_of"], DAY);
    let row = position(&out, DISPATCH, SLEEVE);
    assert_eq!(row["counted"], "36");
    assert_eq!(row["difference"], "0");
    assert_eq!(row["finding"], "matched");
    let body = fs::read_to_string(&html).unwrap();
    assert!(!body.contains(MARKER));
    assert!(body.contains(SLEEVE));
    fs::write(&html, "keep").unwrap();
    invalid(counted(&dir, DAY, &sheet()).arg("--html").arg(&html));
    assert_eq!(fs::read_to_string(&html).unwrap(), "keep");

    // Dispatch is a child of shop. The parent filter must not claim its stock.
    let shop = report(ledger(DAY).args(["--location", SHOP]), 0);
    let rows = shop["positions"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|r| r["location"] == SHOP && r["book"] == "0")
    );
}

#[test]
fn an_explicit_zero_needs_movement_history_and_an_empty_sheet_never_passes() {
    let dir = tempdir().unwrap();
    let mut doc = sheet();
    doc["location"] = json!(SHOP);
    doc["lines"][0]["quantity"]["units"] = json!(0);
    let out = report(counted(&dir, DAY, &doc).arg("--check"), 0);
    assert_eq!(out["status"], "matched");
    assert_eq!(position(&out, SHOP, SLEEVE)["finding"], "matched");
    assert_eq!(position(&out, SHOP, "SB-5A")["finding"], "unchecked");

    let before = "2026-04-30";
    doc["counted_on"] = json!(before);
    let held = report(counted(&dir, before, &doc).arg("--check"), 1);
    assert_eq!(held["status"], "differences");
    assert_eq!(position(&held, SHOP, SLEEVE)["finding"], "unexpected");
    doc["counted_on"] = json!(DAY);
    doc["lines"] = json!([]);
    invalid(counted(&dir, DAY, &doc).arg("--check"));

    // The same item also cannot be counted before its revision is effective.
    let mut inactive = sheet();
    inactive["counted_on"] = json!("2025-12-31");
    invalid(&mut counted(&dir, "2025-12-31", &inactive));
}

#[test]
fn a_missing_live_lot_and_an_equal_surplus_in_another_lot_cannot_cancel() {
    let dir = tempdir().unwrap();
    let mut doc = sheet();
    doc["lines"][0]["lot"] = json!("OTHER");
    let out = report(counted(&dir, DAY, &doc).arg("--check"), 1);
    assert_eq!(out["status"], "differences");
    let missing = position(&out, DISPATCH, SLEEVE);
    assert_eq!(missing["finding"], "missing");
    assert!(missing["counted"].is_null());
    let unexpected = position(&out, DISPATCH, "OTHER");
    assert_eq!(unexpected["finding"], "unexpected");
    assert!(unexpected["book"].is_null());
}

#[test]
fn counted_minus_book_is_exact_to_nine_decimal_places_in_both_directions() {
    let dir = tempdir().unwrap();
    for (units, difference) in [
        (35_999_999_999_i64, "-0.000000001"),
        (36_000_000_001, "0.000000001"),
    ] {
        let mut doc = sheet();
        doc["lines"][0]["quantity"] = json!({"units":units,"scale":9,"unit":"piece"});
        let out = report(counted(&dir, DAY, &doc).arg("--check"), 1);
        assert_eq!(out["status"], "differences");
        let row = position(&out, DISPATCH, SLEEVE);
        assert_eq!(row["finding"], "difference");
        assert_eq!(row["difference"], difference);
    }
}

#[test]
fn a_sample_or_point_observation_never_certifies_an_entire_bin() {
    let dir = tempdir().unwrap();
    let date = "2026-05-20";
    let mut doc = sheet();
    doc["counted_on"] = json!(date);
    doc["lines"][0]["quantity"]["units"] = json!(396);
    let full = report(counted(&dir, date, &doc).arg("--check"), 1);
    assert_eq!(position(&full, DISPATCH, RING)["finding"], "missing");

    let mut complete = doc.clone();
    complete["lines"].as_array_mut().unwrap().push(json!({
        "item":"product/revisions/wr80","lot":RING,
        "quantity":{"units":1200,"scale":1,"unit":"piece"}
    }));
    let checked = report(counted(&dir, date, &complete).arg("--check"), 0);
    assert_eq!(position(&checked, DISPATCH, RING)["counted"], "120");

    doc["scope"] = json!("sample");
    let sample = report(counted(&dir, date, &doc).arg("--check"), 1);
    assert_eq!(sample["basis"], "sample");
    assert_eq!(sample["status"], "sample_matched");

    let observed = report(
        ledger(DAY).args(["--observation", OBSERVATION, "--check"]),
        1,
    );
    assert_eq!(observed["basis"], "observation");
    assert_eq!(observed["status"], "sample_matched");
    let row = position(&observed, DISPATCH, SLEEVE);
    assert_eq!(row["book"], "36");
    assert_eq!(row["counted"], "36");
    assert_eq!(row["movements"][0]["date"], "2026-05-08");
    assert_eq!(row["movements"][1]["date"], "2026-05-21");
    invalid(ledger("2026-05-25").args(["--observation", OBSERVATION]));
    invalid(ledger(DAY).args(["--observation", "metrics/observations/ff-0507"]));
    invalid(counted(&dir, DAY, &sheet()).args(["--observation", OBSERVATION]));
}

#[test]
fn malformed_counts_and_mismatched_selection_are_rejected_before_output() {
    let dir = tempdir().unwrap();
    let mut duplicate = sheet();
    let row = duplicate["lines"][0].clone();
    duplicate["lines"].as_array_mut().unwrap().push(row);
    invalid(&mut counted(&dir, DAY, &duplicate));
    let mut extra = sheet();
    extra["undocumented"] = json!(MARKER);
    invalid(&mut counted(&dir, DAY, &extra));
    let path = dir.path().join("duplicate.json");
    let raw = sheet()
        .to_string()
        .replacen('{', r#"{"scope":"sample","#, 1);
    fs::write(&path, raw).unwrap();
    invalid(ledger(DAY).arg("--counts").arg(path));

    for (pointer, value) in [
        ("/format_version", json!(2)),
        ("/scope", json!("partial")),
        ("/counted_on", json!("2026-05-23")),
        ("/counted_on", json!("2026-02-29")),
        ("/entity", json!("entity/missing")),
        ("/location", json!("operations/locations/missing")),
        ("/evidence", json!("")),
        ("/lines/0/lot", json!("bad\u{1b}")),
        ("/lines/0/quantity/scale", json!(10)),
        ("/lines/0/quantity/units", json!(-1)),
        ("/lines/0/quantity/units", json!(9_007_199_254_740_992_i64)),
        ("/lines/0/quantity/units", json!(36.0)),
        ("/lines/0/quantity/unit", json!("kg")),
    ] {
        let mut doc = sheet();
        *doc.pointer_mut(pointer).unwrap() = value;
        invalid(&mut counted(&dir, DAY, &doc));
    }
    invalid(counted(&dir, DAY, &sheet()).args(["--location", SHOP]));
    invalid(ledger(DAY).args(["--entity", "entity/missing"]));
    invalid(ledger(DAY).args(["--location", "operations/locations/missing"]));
}

#[test]
fn positional_json_arrays_and_nonprinting_evidence_cannot_certify_counts() {
    let dir = tempdir().unwrap();
    let doc = sheet();
    // Structs may decode from positionally ordered sequences even though the
    // exchange format requires named fields at every level.
    let positional = json!([1, DAY, "full", OWNER, DISPATCH, MARKER, doc["lines"]]);
    invalid(counted(&dir, DAY, &positional).arg("--check"));
    for (pointer, value) in [
        (
            "/lines/0",
            json!(["product/revisions/m42", SLEEVE, doc["lines"][0]["quantity"]]),
        ),
        ("/lines/0/quantity", json!([36, 0, "piece"])),
        ("/evidence", json!("  \u{0}  ")),
        ("/evidence", json!("\u{200b}\u{200c}")),
    ] {
        let mut bad = sheet();
        *bad.pointer_mut(pointer).unwrap() = value;
        invalid(counted(&dir, DAY, &bad).arg("--check"));
    }
}

#[test]
fn no_activity_and_bad_cutoffs_cannot_pass_a_stock_check() {
    invalid(&mut stock(&forge()));
    for day in ["2026-02-29", "2026-5-8", "2026-05-08T00:00:00Z"] {
        invalid(&mut ledger(day));
    }
    let report = report(ledger("2026-04-30").arg("--check"), 1);
    assert_eq!(report["status"], "no_activity");
    assert_eq!(report["positions"], json!([]));
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn a_different_observed_quantity_is_a_variance_but_evidence_for_another_lot_is_invalid() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let file = root.join(format!("{OBSERVATION}.yaml"));
    let raw = fs::read_to_string(&file).unwrap();
    fs::write(&file, raw.replace("units: 36", "units: 37")).unwrap();
    let args = ["--as-of", DAY, "--observation", OBSERVATION];
    let result = report(stock(&root).args(args), 0);
    assert_eq!(result["basis"], "observation");
    assert_eq!(result["status"], "differences");
    assert_eq!(position(&result, DISPATCH, SLEEVE)["difference"], "1");
    fs::write(
        &file,
        raw.replace("stock-movements/sleeves", "stock-movements/rings"),
    )
    .unwrap();
    invalid(stock(&root).args(args));
}

#[test]
fn invalid_stock_records_block_partial_reports_even_at_an_earlier_cutoff() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let file = root.join("operations/stock-movements/transfer.yaml");
    let raw = fs::read_to_string(&file).unwrap();
    for (from, to) in [
        ("sequence: 2", "sequence: 1"),
        ("units: 396", "units: 359"),
        ("kind: transfer", "kind: private-marker"),
        ("2026-05-08", "2026-02-29"),
    ] {
        assert!(raw.contains(from));
        fs::write(&file, raw.replacen(from, to, 1)).unwrap();
        invalid(stock(&root).args(["--as-of", "2026-05-01"]));
    }
}

#[test]
fn full_count_cannot_ignore_an_opening_with_a_noncanonical_filename() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let moves = root.join("operations/stock-movements");
    let extra = fs::read_to_string(moves.join("opening.yaml"))
        .unwrap()
        .replace("movements/opening", "movements/extra")
        .replace("sequence: 1", "sequence: 3")
        .replace(RING, "FRESH");
    let file = dir.path().join("sheet.json");
    let mut full = sheet();
    full["lines"].as_array_mut().unwrap().push(json!({
        "item":"product/revisions/wr80","lot":RING,
        "quantity":{"units":0,"scale":0,"unit":"piece"}
    }));
    fs::write(&file, serde_json::to_vec(&full).unwrap()).unwrap();
    let command = || {
        let mut cmd = stock(&root);
        cmd.args(["--as-of", DAY, "--check", "--counts"]).arg(&file);
        cmd
    };
    fs::write(root.join("local.yml"), "message: company-specific data").unwrap();
    assert_eq!(report(&mut command(), 0)["status"], "matched");
    for name in ["extra.yml", "extra.YAML", "extra.YmL"] {
        let input = moves.join(name);
        fs::write(&input, &extra).unwrap();
        invalid(&mut command());
        fs::remove_file(input).unwrap();
    }
    fs::write(moves.join("extra.yaml"), extra).unwrap();
    let comparison = report(&mut command(), 1);
    assert_eq!(comparison["status"], "differences");
    assert_eq!(position(&comparison, DISPATCH, "FRESH")["book"], "120");
}

#[test]
fn a_piece_count_is_not_an_area_volume_or_weight_measurement() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let file = root.join("metrics/definitions/sleeves-dispatch.yaml");
    let raw = fs::read_to_string(&file).unwrap();
    for family in ["weight", "area", "volume"] {
        fs::write(
            &file,
            raw.replace("unit: units", &format!("unit: {family}")),
        )
        .unwrap();
        invalid(stock(&root).args(["--as-of", DAY, "--observation", OBSERVATION]));
    }
}

#[test]
fn customer_returns_preserve_the_sale_and_separate_physical_counts_from_usable_stock() {
    let dir = tempdir().unwrap();
    let mut count = sheet();
    for (day, physical, held, usable, received, released, lost) in [
        ("2026-05-24", 36, 0, 36, 0, 0, 0),
        ("2026-06-08", 36, 0, 36, 0, 0, 0),
        ("2026-06-10", 41, 5, 36, 5, 0, 0),
        ("2026-06-11", 41, 1, 40, 5, 4, 0),
        ("2026-06-12", 40, 0, 40, 5, 4, 1),
    ] {
        count["counted_on"] = json!(day);
        count["lines"][0]["quantity"]["units"] = json!(physical);
        let doc = report(counted(&dir, day, &count).arg("--check"), 0);
        let row = position(&doc, DISPATCH, SLEEVE);
        assert_eq!(row["book"], physical.to_string());
        assert_eq!(row["held"], held.to_string());
        assert_eq!(row["usable"], usable.to_string());
        assert_eq!(row["movements"][1]["delta"], "-360");
        if day < "2026-06-08" {
            assert_eq!(doc["returns"], json!([]));
            continue;
        }
        let case = &doc["returns"][0];
        assert_eq!(case["received"], received.to_string());
        assert_eq!(case["released"], released.to_string());
        assert_eq!(case["written_off"], lost.to_string());
        assert_eq!(case["held"], held.to_string());
        if day < "2026-06-12" {
            assert!(case["closed_on"].is_null() && case["claim"].is_null());
        } else {
            assert_eq!(case["closed_on"], day);
            assert_eq!(case["claim"]["kind"], "credit");
            assert_eq!(case["claim"]["amount"]["minor"], 6800);
        }
    }
    count["counted_on"] = json!("2026-06-10");
    count["lines"][0]["quantity"]["units"] = json!(36);
    let doc = report(counted(&dir, "2026-06-10", &count).arg("--check"), 1);
    assert_eq!(position(&doc, DISPATCH, SLEEVE)["difference"], "-5");
    assert_eq!(
        report(ledger("2026-06-12").args(["--location", SHOP]), 0)["returns"],
        json!([])
    );
}

#[test]
fn return_records_cannot_hide_behind_noncanonical_files_or_a_past_count() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let case = root.join("operations/returns/cedar-bend.yaml");
    let raw = fs::read_to_string(&case).unwrap();
    let out = dir.path().join("audit.html");
    for (from, to) in [
        ("kind: receive", "kind: release"),
        ("lot: FF-0507", "lot: WRONG"),
        ("units: 5", "units: 4"),
        ("minor: 6800", "minor: 34001"),
        ("2026-06-08", "2026-05-01"),
    ] {
        assert!(raw.contains(from));
        fs::write(&case, raw.replacen(from, to, 1)).unwrap();
        invalid(stock(&root).args(["--as-of", DAY, "--html"]).arg(&out));
        assert!(!out.exists());
    }
    fs::write(&case, raw).unwrap();
    fs::rename(&case, case.with_extension("yml")).unwrap();
    invalid(stock(&root).args(["--as-of", DAY]));
}

#[test]
fn stock_exports_a_case_summary_without_personal_or_opaque_evidence_fields() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("company");
    copy(&forge(), &root);
    let case = root.join("operations/returns/cedar-bend.yaml");
    let raw = fs::read_to_string(&case).unwrap();
    fs::write(
        &case,
        raw.replace("Cedar Bend reported", "private-marker reported")
            .replace("evidence/forge/", "evidence/private-marker/"),
    )
    .unwrap();
    let output = dir.path().join("case.html");
    let doc = report(
        stock(&root)
            .args(["--as-of", "2026-06-12", "--html"])
            .arg(&output),
        0,
    );
    let item = &doc["returns"][0];
    assert!(item.get("owner").is_none());
    assert!(item["claim"].get("evidence").is_none());
    let html = fs::read_to_string(output).unwrap();
    assert!(!html.contains(MARKER));
    let display = stock(&root)
        .args(["--as-of", "2026-06-12"])
        .assert()
        .success();
    let text = String::from_utf8_lossy(&display.get_output().stdout);
    assert!(text.contains("Held 0 pieces   Usable 40 pieces"));
    assert!(text.contains("Credit requested 2026-06-12 USD 68"));
    assert!(!text.contains(MARKER));
}
