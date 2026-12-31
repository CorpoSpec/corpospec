//! Public example and disposable synthetic positions, decisions and observations.
use assert_cmd::Command;
use corpospec_validate::{integrity::content_hash, yaml::Budget};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};

const PAYOUT: &str = "entity/equity/dividends/2026-10-interim";
const COMPANY: &str = "entity/company";
const PERSON: &str = "people/team/nia-coveley";
const HOLDER: &str = "entity/shareholders/nia-coveley";
const CLASS: &str = "entity/equity/stock-classes/member-units";
const VOTE: &str = "governance/resolutions/001-interim-distribution";
const TABLE: &str = "entity/equity/cap-tables/record";
const ISSUE: &str = "entity/equity/transactions/initial";
const REGISTER: &str = "entity/equity/share-registers/october";
const REVIEW: &str = "2026-11-01";

fn checkout() -> TempDir {
    fn copy(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for f in fs::read_dir(src).unwrap() {
            let f = f.unwrap();
            let target = dst.join(f.file_name());
            if f.file_type().unwrap().is_dir() {
                copy(&f.path(), &target);
            } else {
                fs::copy(f.path(), target).unwrap();
            }
        }
    }
    let dir = tempdir().unwrap();
    let examples = std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        PathBuf::from,
    );
    copy(&examples.join("roastery"), &dir.path().join(".corpospec"));
    dir
}

fn read(root: &Path, id: &str) -> Value {
    Budget::default()
        .parse(&fs::read(root.join(format!(".corpospec/{id}.yaml"))).unwrap())
        .unwrap()
}
fn save(path: &Path, v: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_string(v).unwrap()).unwrap();
}
fn put(root: &Path, id: &str, v: &Value) {
    save(&root.join(format!(".corpospec/{id}.yaml")), v);
}

fn snapshot(root: &Path, mut record: Value) {
    record["content_hash"] = json!(content_hash(&record).unwrap());
    put(root, record["id"].as_str().unwrap(), &record);
}

fn command(root: &Path, day: &str) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "distributions", "--as-of", day])
        .arg(root);
    cmd
}
fn checked(cmd: &mut Command, pass: bool) -> Value {
    let output = cmd
        .args(["--format", "json", "--check"])
        .assert()
        .code(i32::from(!pass));
    let report: Value = serde_json::from_slice(&output.get_output().stdout)
        .expect("expected report even on a hold");
    assert_eq!(report["passed"], pass);
    report
}
fn review(root: &Path, day: &str) -> Value {
    checked(&mut command(root, day), false)["distributions"][0].take()
}

fn invalid(root: &Path, id: &str, pointer: &str, wrong: Value, reason: &str) {
    let before = read(root, id);
    let mut data = before.clone();
    *data.pointer_mut(pointer).unwrap() = wrong;
    put(root, id, &data);
    let output = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
        .args(["validate", "--layer", "4", "--format", "json"])
        .arg(root)
        .assert()
        .failure();
    let errors = String::from_utf8_lossy(&output.get_output().stdout);
    assert!(
        errors.contains(reason),
        "{pointer} expected {reason} in {errors}"
    );
    command(root, REVIEW).assert().failure().stdout("");
    put(root, id, &before);
}

#[test]
fn public_declaration_dates_and_redacted_views() {
    let dir = checkout();
    let root = dir.path();
    let r = checked(&mut command(root, "2026-10-11"), false);
    assert_eq!(r["distributions"], json!([]));
    let d = review(root, "2026-10-12");
    assert_eq!(d["vote"], "recorded");
    assert_eq!(d["vote_date"], "2026-10-12");
    assert_eq!(d["ownership"], "before_record_date");
    assert_eq!(d["status_now"], "approved");
    assert_eq!(d["per_unit"], "20");
    assert_eq!(
        d["total"],
        json!({"units":"100","gross":"2000","withholding":"0","net":"2000"})
    );
    assert_eq!(d["dated_net"], "0");
    assert_eq!(d["confirmed_net"], "0");
    assert_eq!(d["recipients"][0]["current_units"], "matches");
    assert_eq!(d["recipients"][0]["timing"], "scheduled");
    let d = review(root, "2026-10-20");
    assert_eq!(d["ownership"], "no_snapshot");
    assert_eq!(d["recipients"][0]["timing"], "due_today");
    let file = root.join("review.html");
    let mut vote = read(root, VOTE);
    vote["items"][0]["notes"] = json!("PRIVATE </script><script>hidden</script>");
    put(root, VOTE, &vote);
    let r = checked(
        command(root, REVIEW)
            .args(["--entity", COMPANY, "--html"])
            .arg(&file),
        false,
    );
    assert_eq!(r["distributions"][0]["recipients"][0]["timing"], "overdue");
    let html = fs::read_to_string(&file).unwrap();
    let text = command(root, REVIEW).assert().success();
    let text = String::from_utf8_lossy(&text.get_output().stdout);
    for marker in ["PRIVATE", "nia-coveley", COMPANY, VOTE, PAYOUT, CLASS] {
        assert!(
            !html.contains(marker) && !r.to_string().contains(marker) && !text.contains(marker)
        );
    }
    assert!(html.contains("2000") && text.contains("Gross 2000"));
    command(root, REVIEW)
        .arg("--html")
        .arg(&file)
        .assert()
        .failure()
        .stdout("");
    assert_eq!(fs::read_to_string(file).unwrap(), html);
    command(root, "2026-11-31").assert().failure().stdout("");
    command(root, REVIEW)
        .args(["--entity", PERSON])
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn wrong_amounts_empty_lines_and_duplicated_parties_fail_validation() {
    let dir = checkout();
    let root = dir.path();
    invalid(
        root,
        PAYOUT,
        "/per_unit_amount",
        json!(20.000001),
        "positive distribution rate",
    );
    invalid(
        root,
        PAYOUT,
        "/total_net",
        json!(2000.000001),
        "sum all recipient",
    );
    invalid(
        root,
        PAYOUT,
        "/lines/0/withholding_tax",
        json!(-1),
        "nonnegative",
    );
    invalid(
        root,
        PAYOUT,
        "/lines/0/net_amount",
        json!(1900),
        "plus withholding",
    );
    invalid(root, PAYOUT, "/lines", json!([]), "at least one recipient");
    let mut d = read(root, PAYOUT);
    d["lines"] = json!([{"recipient":HOLDER,"units_held":51,"gross_amount":1020,"withholding_tax":0,"net_amount":1020,"paid":false},
        {"recipient":"people/team/ada-wrenlow","units_held":49,"gross_amount":980,"withholding_tax":0,"net_amount":980,"paid":false}]);
    d["status"] = json!("in_payment");
    d["lines"][0]["paid"] = json!(true);
    d["lines"][0]["paid_on"] = json!("2026-10-16");
    put(root, PAYOUT, &d);
    let r = review(root, REVIEW);
    assert_eq!(r["dated_net"], "1020");
    assert_eq!(r["confirmed_net"], "0");
    assert_eq!(r["recipients"][1]["current_units"], "unavailable");
    assert_eq!(r["recipients"][1]["timing"], "overdue");
    invalid(
        root,
        PAYOUT,
        "/lines/1/recipient",
        json!(PERSON),
        "same recipient party",
    );
}

fn paid(root: &Path) {
    let mut d = read(root, PAYOUT);
    d["status"] = json!("paid");
    d["lines"][0]["paid"] = json!(true);
    d["lines"][0]["paid_on"] = json!("2026-10-20");
    put(root, PAYOUT, &d);
}

#[test]
fn reject_unresolved_approvals_or_recipients_and_invalid_reporting_periods() {
    let dir = checkout();
    let root = dir.path();
    invalid(
        root,
        PAYOUT,
        "/approving_resolution",
        json!("remote:governance/resolutions/vote"),
        "one local record",
    );
    invalid(
        root,
        PAYOUT,
        "/lines/0/recipient",
        json!("remote:people/team/owner"),
        "one local record",
    );
    invalid(
        root,
        PAYOUT,
        "/lines/0/recipient",
        json!(VOTE),
        "one local record",
    );
    invalid(root, PAYOUT, "/source_fiscal_year", json!(0), "fiscal year");
}

#[test]
fn payment_markers_never_establish_receipt_or_rewrite_a_cutoff() {
    let dir = checkout();
    let root = dir.path();
    invalid(
        root,
        PAYOUT,
        "/payment_date",
        json!("2026-10-12"),
        "payment cannot be scheduled",
    );
    invalid(root, PAYOUT, "/status", json!("paid"), "paid flags");
    invalid(root, PAYOUT, "/lines/0/paid", json!(true), "paid flags");
    paid(root);
    invalid(
        root,
        PAYOUT,
        "/lines/0/paid_on",
        json!("2026-10-12"),
        "payment precedes",
    );
    invalid(root, PAYOUT, "/lines/0/paid", json!(false), "paid flags");
    invalid(root, PAYOUT, "/status", json!("cancelled"), "paid flags");
    let mut d = read(root, PAYOUT);
    d["lines"][0]["paid_on"] = json!("2026-10-25");
    put(root, PAYOUT, &d);
    let before = review(root, "2026-10-24");
    assert_eq!(before["dated_net"], "0");
    assert_eq!(before["recipients"][0]["timing"], "overdue");
    assert!(before["recipients"][0]["paid_on"].is_null());
    let after = review(root, "2026-10-25");
    assert_eq!(after["dated_net"], "2000");
    assert_eq!(after["confirmed_net"], "0");
    assert_eq!(after["recipients"][0]["timing"], "paid_late");
    d["lines"][0].as_object_mut().unwrap().remove("paid_on");
    put(root, PAYOUT, &d);
    let unknown = review(root, REVIEW);
    assert_eq!(unknown["dated_net"], "0");
    assert_eq!(unknown["recipients"][0]["timing"], "undated_claim");
}

fn second_issuer(root: &Path) -> &'static str {
    let other = "entity/company-other";
    let mut entity = read(root, COMPANY);
    entity["id"] = json!(other);
    entity["legal_name"] = json!("Example LLC");
    put(root, other, &entity);
    other
}

#[test]
fn issuer_holder_and_decision_scope_must_agree() {
    let dir = checkout();
    let root = dir.path();
    let other = second_issuer(root);
    assert_eq!(
        checked(command(root, REVIEW).args(["--entity", other]), false)["distributions"],
        json!([])
    );
    invalid(
        root,
        VOTE,
        "/entity",
        json!(other),
        "resolution of the distribution issuer",
    );
    invalid(
        root,
        CLASS,
        "/entity",
        json!(other),
        "stock class of the distribution issuer",
    );
    invalid(
        root,
        HOLDER,
        "/entity",
        json!(other),
        "shareholder of the distribution issuer",
    );
    invalid(
        root,
        HOLDER,
        "/onboarded_at",
        json!("2026-10-14"),
        "exclude the distribution record date",
    );
    invalid(root, VOTE, "/date", json!("2026-10-13"), "by declaration");
    invalid(
        root,
        VOTE,
        "/items/0/outcome",
        json!("rejected"),
        "recorded approval",
    );
    invalid(root, VOTE, "/decision_makers", json!([]), "decision makers");
    invalid(
        root,
        VOTE,
        "/decision_makers",
        json!([PERSON, PERSON]),
        "only once",
    );
    let mut v = read(root, VOTE);
    v["items"][0]["outcome"] = json!("deferred");
    v["items"]
        .as_array_mut()
        .unwrap()
        .push(json!({"number":2,"outcome":"approved","subject":"Rent a truck"}));
    put(root, VOTE, &v);
    assert_eq!(review(root, REVIEW)["vote"], "agenda_review");
    invalid(
        root,
        VOTE,
        "/items/1/number",
        json!(1),
        "distinct positive number",
    );
    let mut second = read(root, PAYOUT);
    let key = "entity/equity/dividends/second";
    second["id"] = json!(key);
    put(root, key, &second);
    let report = checked(&mut command(root, REVIEW), false);
    assert!(
        report["distributions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["vote"] == "shared_resolution")
    );
}

fn record_date_table(root: &Path) {
    let mut class = read(root, CLASS);
    class["authorized_shares"] = json!(125);
    class["reserved_shares"] = json!(25);
    put(root, CLASS, &class);
    let mut table = json!({"id":TABLE,"entity":COMPANY,"as_of":"2026-10-13","generated_at":"2026-10-14",
        "classes":[{"stock_class":CLASS,"authorized":125,"issued_basic":100,"issued_fd":125,"percent_basic":100,"percent_fd":100}],
        "total_basic":100,"total_fd":125,"option_pool_unallocated_pct":20,"option_pool_unallocated_shares":25,
        "stakeholder_positions":[{"stakeholder":HOLDER,"stock_class":CLASS,"shares_basic":100,"shares_fd":100,"pct_basic":100,"pct_fd":80}]});
    table["content_hash"] = json!(content_hash(&table).unwrap());
    put(root, TABLE, &table);
}
#[test]
fn require_basic_shares_on_record_date_excluding_the_unissued_pool() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    assert_eq!(review(root, "2026-10-13")["ownership"], "no_snapshot");
    assert_eq!(review(root, "2026-10-14")["ownership"], "matched_basic");
    let mut d = read(root, PAYOUT);
    d["lines"][0]["recipient"] = json!(PERSON);
    d.as_object_mut().unwrap().remove("share_class");
    put(root, PAYOUT, &d);
    let r = review(root, REVIEW);
    assert_eq!(r["scope"], "all_classes");
    assert_eq!(r["ownership"], "matched_basic");
    d["record_date"] = json!("2026-10-14");
    put(root, PAYOUT, &d);
    assert_eq!(review(root, REVIEW)["ownership"], "no_snapshot");
    d["record_date"] = json!("2026-10-13");
    d["share_class"] = json!(CLASS);
    d["lines"][0]["units_held"] = json!(125);
    for key in ["gross_amount", "net_amount"] {
        d["lines"][0][key] = json!(2500);
    }
    for key in ["total_gross", "total_net"] {
        d[key] = json!(2500);
    }
    put(root, PAYOUT, &d);
    let r = review(root, REVIEW);
    assert_eq!(r["above_current_limit"], true);
    assert_eq!(r["recipients"][0]["basic_units"], "100");
    assert_eq!(r["unlisted_holders"], 0);
    assert_eq!(r["ownership"], "conflict");
    assert_eq!(r["recipients"][0]["current_units"], "differs");
}

#[test]
fn filing_is_dated_and_scoped_but_does_not_demonstrate_settlement() {
    let dir = checkout();
    let root = dir.path();
    let tax = "financials/tax/returns/distributions";
    let mut t = json!({"id":tax,"entity":COMPANY,"jurisdiction":"US","tax_kind":"us_form1099",
        "period_start":"2026-10-01","period_end":"2026-10-31","status":"filed","currency":"USD",
        "gross_base":2000,"deductions":0,"taxable_base":2000,"effective_rate_pct":10,"tax_due":200,
        "tax_paid":0,"balance_outstanding":200,"statutory_due_date":"2026-12-01",
        "filed_on":"2026-11-07","internal_owner":PERSON,"retention_until":"2036-12-31"});
    put(root, tax, &t);
    paid(root);
    let mut d = read(root, PAYOUT);
    d["withholding_filing_ref"] = json!(tax);
    d["total_withholding"] = json!(200);
    d["total_net"] = json!(1800);
    d["lines"][0]["withholding_tax"] = json!(200);
    d["lines"][0]["net_amount"] = json!(1800);
    put(root, PAYOUT, &d);
    let r = review(root, REVIEW);
    assert_eq!(r["filing"], "not_filed_by_cutoff");
    assert_eq!(r["dated_net"], "1800");
    assert_eq!(r["confirmed_net"], "0");
    assert_eq!(review(root, "2026-11-07")["filing"], "reported");
    d["lines"][0]["paid_on"] = json!("2026-11-02");
    put(root, PAYOUT, &d);
    assert_eq!(review(root, "2026-11-07")["filing"], "review_scope");
    d["lines"][0]["paid_on"] = json!("2026-10-29");
    put(root, PAYOUT, &d);
    t["tax_kind"] = json!("us_sales_and_use_tax");
    put(root, tax, &t);
    assert_eq!(review(root, "2026-11-07")["filing"], "review_scope");
    invalid(
        root,
        tax,
        "/entity",
        json!(second_issuer(root)),
        "filing of the same issuer",
    );
}

#[test]
fn match_the_party_across_record_types_and_report_unlisted_or_unresolved_holders() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    let stake = "entity/equity/stakeholders/investor";
    let mut stakeholder =
        json!({"id":stake,"person":PERSON,"type":"investor","relationship_status":"active"});
    put(root, stake, &stakeholder);
    let mut table = read(root, TABLE);
    table["stakeholder_positions"][0]["stakeholder"] = json!(stake);
    table["content_hash"] = json!(content_hash(&table).unwrap());
    put(root, TABLE, &table);
    let r = review(root, REVIEW);
    assert_eq!(r["ownership"], "matched_basic");
    assert_eq!(r["recipients"][0]["basic_units"], "100");
    // All totals still agree but the recipient owns none of these units.
    stakeholder["person"] = json!("people/team/ada-wrenlow");
    put(root, stake, &stakeholder);
    let r = review(root, REVIEW);
    assert_eq!(r["ownership"], "conflict");
    assert_eq!(r["recipients"][0]["basic_units"], "0");
    assert_eq!(r["unlisted_holders"], 1);
    // An external display name can never identify a local party.
    stakeholder.as_object_mut().unwrap().remove("person");
    stakeholder["organization_name"] = json!("Example trust");
    put(root, stake, &stakeholder);
    let r = review(root, REVIEW);
    assert_eq!(r["ownership"], "unresolved");
    assert!(r["recipients"][0]["basic_units"].is_null());
    assert!(r["unlisted_holders"].is_null());
}

#[test]
fn all_aliases_respect_the_direct_holders_record_date() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    let stake = "entity/equity/stakeholders/investor";
    put(
        root,
        stake,
        &json!({"id":stake, "person":PERSON,"type":"investor","relationship_status":"active"}),
    );
    let mut table = read(root, TABLE);
    table["stakeholder_positions"][0]["stakeholder"] = json!(stake);
    snapshot(root, table);
    let mut distribution = read(root, PAYOUT);
    distribution["lines"][0]["recipient"] = json!(PERSON);
    put(root, PAYOUT, &distribution);
    assert_eq!(review(root, REVIEW)["ownership"], "matched_basic");
    invalid(
        root,
        HOLDER,
        "/onboarded_at",
        json!("2026-10-14"),
        "shareholder dates",
    );
    let mut direct = read(root, HOLDER);
    direct["exited_at"] = json!("2026-10-13");
    put(root, HOLDER, &direct);
    assert_eq!(review(root, REVIEW)["ownership"], "matched_basic");
    invalid(
        root,
        HOLDER,
        "/exited_at",
        json!("2026-10-12"),
        "shareholder dates",
    );
}

#[test]
fn treasury_is_neither_a_recipient_nor_an_unlisted_outstanding_holder() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    let treasury = "entity/shareholders/treasury";
    let mut direct = read(root, HOLDER);
    for (who, units) in [(HOLDER, 90), (treasury, 10)] {
        direct["id"] = json!(who);
        for field in ["units", "voting_units"] {
            direct["holdings"][0][field] = json!(units);
        }
        if who == treasury {
            direct["kind"] = json!("treasury");
            direct["party"] = json!(COMPANY);
        }
        put(root, who, &direct);
    }
    let mut table = read(root, TABLE);
    table["stakeholder_positions"] = json!([
        {"stakeholder":HOLDER,"stock_class":CLASS,"shares_basic":90,"shares_fd":90,"pct_basic":90,"pct_fd":72},
        {"stakeholder":treasury,"stock_class":CLASS,"shares_basic":10,"shares_fd":10,"pct_basic":10,"pct_fd":8}
    ]);
    snapshot(root, table);
    let mut declaration = read(root, PAYOUT);
    declaration["lines"][0]["units_held"] = json!(90);
    for field in ["gross", "net"] {
        declaration[format!("total_{field}")] = json!(1800);
        declaration["lines"][0][format!("{field}_amount")] = json!(1800);
    }
    put(root, PAYOUT, &declaration);
    let r = review(root, REVIEW);
    assert_eq!(r["ownership"], "matched_basic");
    assert_eq!(r["unlisted_holders"], 0);
    for recipient in [treasury, COMPANY] {
        invalid(
            root,
            PAYOUT,
            "/lines/0/recipient",
            json!(recipient),
            "treasury",
        );
    }
    // A different legal entity remains an eligible party.
    let other = second_issuer(root);
    direct["kind"] = json!("holding_company");
    direct["party"] = json!(other);
    put(root, treasury, &direct);
    assert_eq!(review(root, REVIEW)["unlisted_holders"], 1);
}

fn recorded_register(root: &Path) {
    snapshot(
        root,
        json!({"id":ISSUE,"entity":COMPANY,"tx_type":"stock_issuance","tx_date":"2020-07-14",
        "effective_date":"2020-07-14","stakeholder_ref":HOLDER,"stock_class_ref":CLASS,
        "quantity":100,"posted_by":PERSON,"status":"posted"}),
    );
    put(
        root,
        REGISTER,
        &json!({"id":REGISTER,"entity":COMPANY,"as_of":"2026-10-13","entries":[
            {"holder":HOLDER,"stock_class":CLASS,"quantity":100,"acquired_date":"2020-07-14","acquired_via":ISSUE}
        ]}),
    );
}

#[test]
fn register_alone_and_conflicting_record_date_positions_require_review() {
    let dir = checkout();
    let root = dir.path();
    recorded_register(root);
    let mut reg = read(root, REGISTER);
    let r = review(root, REVIEW);
    assert_eq!(r["ownership"], "register_only");
    assert!(r["recipients"][0]["basic_units"].is_null());
    record_date_table(root);
    assert_eq!(review(root, REVIEW)["ownership"], "matched_basic");
    reg["entries"][0]["quantity"] = json!(99);
    put(root, REGISTER, &reg);
    assert_eq!(review(root, REVIEW)["ownership"], "conflict");
    reg["entries"][0]["quantity"] = json!(100);
    reg["entries"][0]["acquired_date"] = json!("2026-10-14");
    put(root, REGISTER, &reg);
    assert_eq!(review(root, REVIEW)["ownership"], "unresolved");
}

#[test]
fn matching_balances_cannot_hide_a_contradictory_register_source() {
    let dir = checkout();
    let root = dir.path();
    recorded_register(root);
    record_date_table(root);
    let original = read(root, ISSUE);
    for (field, value) in [
        ("quantity", json!(10)),
        ("tx_type", json!("stock_cancellation")),
        ("effective_date", json!("2020-07-15")),
        ("tx_date", json!("2026-11-02")),
    ] {
        let mut tx = original.clone();
        tx[field] = value;
        snapshot(root, tx);
        assert_eq!(review(root, REVIEW)["ownership"], "unresolved", "{field}");
    }
    // The late decision also requires a fresh record-date table.
    assert_eq!(review(root, "2026-11-02")["ownership"], "unresolved");
    let mut table = read(root, TABLE);
    table["generated_at"] = json!("2026-11-02");
    snapshot(root, table);
    assert_eq!(review(root, "2026-11-02")["ownership"], "matched_basic");
    record_date_table(root);
    let mut tx = original;
    tx["certificate_no"] = json!("cert-1");
    snapshot(root, tx);
    let mut reg = read(root, REGISTER);
    for (serials, expected) in [
        (json!(["cert-2"]), "unresolved"),
        (json!(["cert-1", "cert-1"]), "unresolved"),
        (json!(["cert-1"]), "matched_basic"),
    ] {
        reg["entries"][0]["serial_numbers"] = serials;
        put(root, REGISTER, &reg);
        assert_eq!(review(root, REVIEW)["ownership"], expected);
    }
}

#[test]
fn corrections_are_cut_off_by_both_record_date_and_decision_date() {
    let dir = checkout();
    let root = dir.path();
    recorded_register(root);
    record_date_table(root);
    let mut tx = read(root, ISSUE);
    tx["status"] = json!("reversed");
    snapshot(root, tx.clone());
    tx["id"] = json!("entity/equity/transactions/correction");
    tx["status"] = json!("posted");
    tx["reversal_of"] = json!(ISSUE);
    tx["tx_type"] = json!("stock_cancellation");
    tx["tx_date"] = json!("2026-10-22");
    tx["effective_date"] = json!("2026-10-14");
    snapshot(root, tx.clone());
    assert_eq!(review(root, REVIEW)["ownership"], "matched_basic");
    tx["effective_date"] = json!("2026-10-13");
    snapshot(root, tx);
    assert_eq!(review(root, "2026-10-21")["ownership"], "matched_basic");
    assert_eq!(review(root, "2026-10-22")["ownership"], "unresolved");
    let mut table = read(root, TABLE);
    table["generated_at"] = json!("2026-10-22");
    snapshot(root, table);
    // Even a new cap table cannot make a reversed source a valid acquisition.
    assert_eq!(review(root, "2026-10-22")["ownership"], "unresolved");
}

#[test]
fn a_backdated_transfer_requires_a_new_snapshot_once_the_decision_is_visible() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    let other = "entity/equity/stakeholders/investor";
    put(
        root,
        other,
        &json!({"id":other,"person":"people/team/ada-wrenlow","type":"investor","relationship_status":"active"}),
    );
    snapshot(
        root,
        json!({"id":ISSUE,"entity":COMPANY,"tx_type":"stock_transfer","tx_date":"2026-10-22",
        "effective_date":"2026-10-13","from_stakeholder":HOLDER,"to_stakeholder":other,"stock_class_ref":CLASS,
        "quantity":10,"posted_by":PERSON,"status":"posted"}),
    );
    assert_eq!(review(root, "2026-10-21")["ownership"], "matched_basic");
    assert_eq!(review(root, "2026-10-22")["ownership"], "unresolved");
    let mut updated = read(root, TABLE);
    updated["id"] = json!("entity/equity/cap-tables/current");
    updated["generated_at"] = json!("2026-10-23");
    updated["stakeholder_positions"] = json!([
        {"stakeholder":HOLDER,"stock_class":CLASS,"shares_basic":90,"shares_fd":90,"pct_basic":90,"pct_fd":72},
        {"stakeholder":other,"stock_class":CLASS,"shares_basic":10,"shares_fd":10,"pct_basic":10,"pct_fd":8}
    ]);
    snapshot(root, updated);
    assert_eq!(review(root, "2026-10-22")["ownership"], "unresolved");
    let visible = review(root, "2026-10-23");
    assert_eq!(visible["ownership"], "conflict");
    assert_eq!(visible["unlisted_holders"], 1);
    assert_eq!(visible["recipients"][0]["basic_units"], "90");
}

#[test]
fn a_backdated_issuance_in_another_class_only_invalidates_the_broader_review() {
    let dir = checkout();
    let root = dir.path();
    record_date_table(root);
    let other = "entity/equity/stock-classes/second";
    put(
        root,
        other,
        &json!({
            "id":other,"entity":COMPANY,"name":"Other class","type":"common",
            "authorized_shares":10,"votes_per_share":1,"status":"active"
        }),
    );
    snapshot(
        root,
        json!({"id":ISSUE,"entity":COMPANY,"tx_type":"stock_issuance","tx_date":"2026-10-22",
        "effective_date":"2026-10-13","stakeholder_ref":HOLDER,"stock_class_ref":other,
        "quantity":10,"posted_by":PERSON,"status":"posted"}),
    );
    assert_eq!(review(root, REVIEW)["ownership"], "matched_basic");
    let mut distribution = read(root, PAYOUT);
    distribution.as_object_mut().unwrap().remove("share_class");
    put(root, PAYOUT, &distribution);
    assert_eq!(review(root, "2026-10-21")["ownership"], "matched_basic");
    assert_eq!(review(root, REVIEW)["ownership"], "unresolved");
}

#[test]
fn proposed_cancelled_and_reversed_records_stay_outside_payment_evidence() {
    let dir = checkout();
    let root = dir.path();
    paid(root);
    let mut d = read(root, PAYOUT);
    d["status"] = json!("reversed");
    put(root, PAYOUT, &d);
    let r = review(root, REVIEW);
    assert_eq!(r["dated_net"], "0");
    assert_eq!(r["recipients"][0]["timing"], "outside_scope");
    let mut vote = read(root, VOTE);
    vote["items"][0]["outcome"] = json!("deferred");
    put(root, VOTE, &vote);
    d["lines"][0].as_object_mut().unwrap().remove("paid_on");
    d["lines"][0]["paid"] = json!(false);
    for status in ["proposed", "cancelled"] {
        d["status"] = json!(status);
        put(root, PAYOUT, &d);
        let r = review(root, REVIEW);
        assert_eq!(r["vote"], "no_approval_claim");
        assert_eq!(r["approval_confirmation"], "outside_scope");
        assert_eq!(r["recipients"][0]["confirmation"], "outside_scope");
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::new();
    for b in bytes {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

// Construct both events from independent literal expectations. Never sign the
// inventory produced by the program under test.
fn expected(root: &Path) -> Value {
    let vote = content_hash(&json!({
        "version":"corpospec.distribution-approval/v1",
        "distribution":PAYOUT,"entity":COMPANY,"class":CLASS,"kind":"interim_dividend",
        "currency":"USD","per_unit":"20","declared_on":"2026-10-12","record_date":"2026-10-13",
        "payment_date":"2026-10-20","source_fiscal_year":2026,"resolution":read(root,VOTE),
        "allocations":[{"party":PERSON,"amounts":{"units":"100","gross":"2000","withholding":"0","net":"2000"}}]
    })).unwrap();
    let receipt = content_hash(&json!({
        "version":"corpospec.distribution-receipt/v1","approval":vote,
        "party":PERSON,"net":"2000","currency":"USD","paid_on":"2026-10-20",
    }))
    .unwrap();
    let id = |recipient: Option<&str>| {
        let hash=content_hash(&json!({"version":"corpospec.distribution-id/v1","distribution":PAYOUT,"recipient":recipient})).unwrap();
        format!("distribution-{}", &hash[7..])
    };
    json!([
        {"type":"activity","id":id(None),"entity":COMPANY,"date":"2026-10-09",
         "action":"approve-distribution","subject":format!("distribution/v1/{vote}"),"quantity":1,"unit":"decision"},
        {"type":"activity","id":id(Some(PERSON)),"entity":COMPANY,"date":"2026-10-20",
         "action":"receive-distribution","subject":format!("distribution/v1/{receipt}"),"quantity":1,"unit":"receipt"}
    ])
}

fn attestations(root: &Path, events: &Value) -> Value {
    let mut authorities = vec![];
    let mut envelopes = vec![];
    for name in ["first", "second"] {
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let signing = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
        authorities.push(json!({"id":name,"organization":format!("{name}-group"),
            "public_key_hex":hex(signing.public_key().as_ref()),
            "valid_from":"2026-01-01","valid_through":"2026-12-31"}));
        let observations = events
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, e)| json!({"reference":format!("{name}/record/{i}"),"event":e}))
            .collect::<Vec<_>>();
        let payload=json!({"version":"corpospec.observations/v1","source":name,"book":"distribution-review",
            "start":"2026-10-01","end":"2026-10-31","issued_on":REVIEW,"observations":observations}).to_string();
        envelopes.push(json!({"source":name,"signature_hex":hex(signing.sign(payload.as_bytes()).as_ref()),"payload":payload}));
    }
    save(
        &root.join("policy.json"),
        &json!({"version":"corpospec.trust/v1","book":"distribution-review",
        "start":"2026-10-01","end":"2026-10-31","entities":[COMPANY],"quorum":2,"maximum_age_days":14,
        "authorities":authorities}),
    );
    json!({"version":"corpospec.evidence/v1","envelopes":envelopes})
}

#[test]
fn signed_approval_and_each_receipt_require_independent_agreement_on_exact_terms() {
    let dir = checkout();
    let root = dir.path();
    paid(root);
    let mut vote = read(root, VOTE);
    vote["date"] = json!("2026-10-09");
    put(root, VOTE, &vote);
    let events = expected(root);
    let bundle = attestations(root, &events);
    let policy = root.join("policy.json");
    let file = root.join("inventory.json");
    let proof = root.join("observations.json");
    let verified = |pass| {
        checked(
            command(root, REVIEW)
                .arg("--policy")
                .arg(&policy)
                .arg("--evidence")
                .arg(&proof),
            pass,
        )
    };
    let no_evidence = checked(
        command(root, REVIEW)
            .arg("--policy")
            .arg(&policy)
            .arg("--inventory")
            .arg(&file),
        false,
    );
    assert_eq!(no_evidence["distributions"][0]["confirmed_net"], "0");
    let inventory: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(inventory["events"], events);
    assert!(!inventory.to_string().contains(PERSON));
    save(&proof, &bundle);
    let r = verified(false);
    assert_eq!(r["distributions"][0]["ownership"], "no_snapshot");
    assert_eq!(r["distributions"][0]["confirmed_net"], "2000");
    record_date_table(root);
    let r = verified(true);
    assert_eq!(r["quorum"], 2);
    assert_eq!(r["distributions"][0]["approval_confirmation"], "confirmed");
    assert_eq!(
        r["distributions"][0]["recipients"][0]["confirmation"],
        "confirmed"
    );
    assert_eq!(r["distributions"][0]["vote_date"], "2026-10-09");
    let original = vote.clone();
    vote["items"][0]["subject"] = json!("An unrelated purchase");
    put(root, VOTE, &vote);
    let r = verified(false);
    assert_eq!(
        r["distributions"][0]["approval_confirmation"],
        "contradicted"
    );
    assert_eq!(r["distributions"][0]["confirmed_net"], "0");
    put(root, VOTE, &original);
    let mut partial = bundle.clone();
    partial["envelopes"].as_array_mut().unwrap().pop();
    save(&proof, &partial);
    let r = verified(false);
    assert_eq!(r["distributions"][0]["approval_confirmation"], "partial");
    assert_eq!(r["distributions"][0]["confirmed_net"], "0");
    save(&proof, &bundle);
    let mut d = read(root, PAYOUT);
    d["lines"][0]["paid_on"] = json!("2026-10-21");
    put(root, PAYOUT, &d);
    let r = verified(false);
    assert_eq!(r["distributions"][0]["approval_confirmation"], "confirmed");
    assert_eq!(
        r["distributions"][0]["recipients"][0]["confirmation"],
        "contradicted"
    );
    d["lines"][0]["paid_on"] = json!("2026-10-20");
    d["per_unit_amount"] = json!(21);
    for key in ["gross_amount", "net_amount"] {
        d["lines"][0][key] = json!(2100);
    }
    for key in ["total_gross", "total_net"] {
        d[key] = json!(2100);
    }
    put(root, PAYOUT, &d);
    let r = verified(false);
    assert_eq!(
        r["distributions"][0]["approval_confirmation"],
        "contradicted"
    );
    assert_eq!(r["distributions"][0]["confirmed_net"], "0");
    d["kind"] = json!("stock_dividend");
    put(root, PAYOUT, &d);
    let r = verified(false);
    assert_eq!(r["unexpected"], 1);
    assert_eq!(
        r["distributions"][0]["recipients"][0]["confirmation"],
        "outside_scope"
    );
}
