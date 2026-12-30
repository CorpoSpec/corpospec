use assert_cmd::Command;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn cli() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("corpospec"))
}
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
fn published() -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT").map_or_else(root, PathBuf::from)
}
fn sample() -> PathBuf {
    root().join("flows/close")
}
fn value(p: &Path) -> Value {
    serde_yaml::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn save(p: &Path, v: &Value) {
    fs::write(p, serde_json::to_vec(v).unwrap()).unwrap();
}
fn report(cmd: &mut Command, pass: bool) -> Value {
    let result = cmd
        .args(["--format", "json"])
        .assert()
        .code(if pass { 0 } else { 1 });
    let data: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(data["passed"], pass);
    data
}
fn close(d: &Path) -> Command {
    let mut cmd = cli();
    cmd.arg("close").args(["--as-of", "2026-04-02"]);
    for (flag, name) in [
        ("financing", "financing"),
        ("expansion", "expansion"),
        ("consolidation", "consolidation"),
        ("policy", "trust"),
        ("evidence", "observations"),
    ] {
        cmd.arg(format!("--{flag}"))
            .arg(d.join(format!("{name}.json")));
    }
    cmd
}

#[test]
fn the_linked_report_is_offline_and_never_overwrites_a_file() {
    let tmp = tempdir().unwrap();
    let file = tmp.path().join("period.html");
    let r = report(close(&sample()).arg("--html").arg(&file), true);
    assert_eq!(r["consolidation"]["statements"]["cash"], 190419222);
    assert_eq!(r["evidence"]["checks"].as_array().unwrap().len(), 17);
    let html = fs::read_to_string(&file).unwrap();
    for token in [
        "17 of 17 confirmed",
        "finance-term-draw",
        "eu-q1-receipt",
        "190,419,222",
        "default-src 'none'",
    ] {
        assert!(html.contains(token), "{token}");
    }
    for token in [
        "<script",
        "signature_hex",
        "public_key_hex",
        "settlement/atlas",
    ] {
        assert!(!html.contains(token));
    }
    close(&sample())
        .arg("--html")
        .arg(&file)
        .assert()
        .failure()
        .stdout("");
    assert_eq!(fs::read_to_string(&file).unwrap(), html);
}

#[test]
fn verify_cash_and_delivery_separately_and_reject_tampering_before_output() {
    let d = sample();
    let tmp = tempdir().unwrap();
    let receipt = tmp.path().join("bundle.json");
    let mut b = value(&d.join("creator-observations.json"));
    let verify = || {
        let mut cmd = cli();
        cmd.arg("verify-events")
            .arg(d.join("creator-events.json"))
            .arg("--policy")
            .arg(d.join("creator-trust.json"))
            .arg("--evidence")
            .arg(&receipt)
            .args(["--as-of", "2026-10-14"]);
        cmd
    };
    save(&receipt, &b);
    let r = report(&mut verify(), true);
    assert_eq!(r["checks"][0]["id"], "pipeline-delivered");
    assert_eq!(r["checks"][1]["id"], "pipeline-paid");
    b["envelopes"].as_array_mut().unwrap().pop();
    save(&receipt, &b);
    report(&mut verify(), false);
    b["envelopes"][0]["payload"] = json!("do-not-echo");
    save(&receipt, &b);
    verify()
        .assert()
        .failure()
        .stdout("")
        .stderr(predicates::str::contains("signature verification failed"));
}

#[test]
fn schemas_and_strict_program_inputs_are_independently_usable() {
    for tool in ["ownership", "adjust"] {
        for flag in ["--events", "--html"] {
            cli()
                .args([tool, "--schema", flag, "unused"])
                .assert()
                .code(2)
                .stdout("");
        }
    }
    for tool in [
        "finance",
        "expand",
        "consolidate",
        "verify-events",
        "ownership",
        "adjust",
        "monitor",
    ] {
        let kinds: &[&str] = if tool == "verify-events" {
            &["expected", "statement", "policy", "evidence"]
        } else if tool == "monitor" {
            &["frame", "update"]
        } else {
            &[""]
        };
        for kind in kinds {
            let mut cmd = cli();
            cmd.args([tool, "--schema"]);
            if !kind.is_empty() {
                cmd.arg(kind);
            }
            let s: Value =
                serde_json::from_slice(&cmd.assert().success().get_output().stdout).unwrap();
            assert!(s["properties"]["version"].is_object());
        }
    }
    let tmp = tempdir().unwrap();
    let bad = tmp.path().join("bad.json");
    let src = fs::read_to_string(sample().join("financing.json")).unwrap();
    for prefix in [r#""currency":"USD","#, r#""injected":1,"#] {
        fs::write(&bad, src.replacen('{', &format!("{{{prefix}"), 1)).unwrap();
        cli().arg("finance").arg(&bad).assert().failure().stdout("");
    }
    let mut e = value(&sample().join("expansion.json"));
    e["selected"] = json!("slow");
    save(&bad, &e);
    assert_eq!(
        report(cli().arg("expand").arg(&bad), false)["postings"],
        json!([])
    );
}

#[test]
fn sales_copy_changes_only_when_the_selected_feature_is_live() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    fs::copy(
        published().join("acme/manifest.yaml"),
        d.join("manifest.yaml"),
    )
    .unwrap();
    let file = d.join("product/features/templates.yaml");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let source =
        fs::read_to_string(published().join("acme/product/features/templates.yaml")).unwrap();
    let mut cmd = cli();
    cmd.arg("lifecycle")
        .arg("--corpospec-dir")
        .arg(d)
        .arg("--plan")
        .arg(root().join("flows/lifecycle/sales.json"))
        .args(["--require", "sell"]);
    fs::write(&file, &source).unwrap();
    cmd.assert()
        .failure()
        .stdout(predicates::str::contains("0/1 matched"));
    fs::write(&file, source.replace("status: in-progress", "status: live")).unwrap();
    cmd.assert()
        .success()
        .stdout(predicates::str::contains("1/1 matched"));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, n| {
        write!(s, "{n:02x}").unwrap();
        s
    })
}

// Two ephemeral fixture producers exercise JSON transport and matching. They cannot establish real organizational independence.
fn observe(directory: &Path, book: &Value, entity: &str, currency: &str) {
    let mut policy = value(&sample().join("trust.json"));
    policy["book"] = book["id"].clone();
    policy["entities"][0] = json!(entity);
    let mut receipts = value(&sample().join("observations.json"));
    for i in 0..2 {
        let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let signing = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
        policy["authorities"][i]["public_key_hex"] = json!(hex(signing.public_key().as_ref()));
        let envelope = &mut receipts["envelopes"][i];
        let mut statement: Value =
            serde_json::from_str(envelope["payload"].as_str().unwrap()).unwrap();
        statement["book"] = book["id"].clone();
        for row in statement["observations"].as_array_mut().unwrap() {
            let p = &mut row["event"]["posting"];
            if p["entity"] == "entity/atlas" {
                p["entity"] = json!(entity);
                p["currency"] = json!(currency);
                p["account"] = json!(format!("operating-{}", currency.to_ascii_lowercase()));
            } else if currency == "EUR" {
                p["currency"] = json!("USD");
                p["account"] = json!("operating-usd");
            }
        }
        let payload = serde_json::to_string(&statement).unwrap();
        envelope["signature_hex"] = json!(hex(signing.sign(payload.as_bytes()).as_ref()));
        envelope["payload"] = json!(payload);
    }
    save(&directory.join("trust.json"), &policy);
    save(&directory.join("observations.json"), &receipts);
}

#[test]
fn run_group_commands_with_each_published_company() {
    // Hypothetical stress tests, never a claim that a nonprofit issues shares
    // or a marketplace owns an affiliate. Isolate a reserve equal to one
    // recorded receipt (ACME uses its operating cash) as the opening amount.
    // Fixed Atlas business assumptions allow comparison across data sources.
    for (company, receipt) in [
        ("acme", ""),
        ("creator-acme", "pipelineco-q3"),
        ("fieldwork", "springwater-award"),
        ("forge", "ff-0521"),
        ("relay", "may-reed-quay"),
        ("roastery", "hr-0923"),
        ("studio", "mill-survey"),
        ("swim", "spring-quay-trust"),
    ] {
        let source = published().join(company);
        let info = value(&source.join("entity/company.yaml"));
        let entity = info["id"].as_str().unwrap();
        let currency = info["functional_currency"].as_str().unwrap();
        let (money, amount) = if receipt.is_empty() {
            let row = value(&source.join("financials/actuals/2026-03.yaml"));
            (
                row["currency"].clone(),
                row["custom"]["cash_split"]["operating"].clone(),
            )
        } else {
            let row = value(&source.join(format!(
                "financials/subledger/bank-transactions/{receipt}.yaml"
            )));
            (row["currency"].clone(), row["amount"].clone())
        };
        assert_eq!(money, currency);
        let opening = amount.as_i64().unwrap() * 100;
        assert!(opening > 0);
        let tmp = tempdir().unwrap();
        let d = tmp.path();
        for name in ["financing", "consolidation", "expansion"] {
            let raw = fs::read_to_string(sample().join(format!("{name}.json"))).unwrap();
            let raw = raw.replace("\"entity/atlas\"", &format!("\"{entity}\""));
            let raw = if currency == "EUR" {
                raw.replace("USD", "XXX")
                    .replace("EUR", "USD")
                    .replace("XXX", "EUR")
                    .replace("operating-usd", "operating-swap")
                    .replace("operating-eur", "operating-usd")
                    .replace("operating-swap", "operating-eur")
            } else {
                raw
            };
            let mut data: Value = serde_json::from_str(&raw).unwrap();
            match name {
                "financing" => {
                    data["opening_cash"] = json!(opening);
                    data["covenants"]["minimum_cash"] = json!(0);
                    data["covenants"]["minimum_runway_months"] = json!(0);
                }
                "expansion" => {
                    data["parent"]["country"] = info["jurisdiction"].clone();
                    if currency == "EUR" {
                        data["local"]["country"] = json!("US");
                    }
                }
                _ => {
                    data["id"] = json!(format!("{company}-scenario"));
                    for acc in data["books"][0]["accounts"].as_array_mut().unwrap() {
                        let shift = match acc["id"].as_str().unwrap() {
                            "operating-usd" | "operating-eur" => opening - 20_000_000,
                            "paid-in-capital" => 20_000_000 - opening,
                            _ => continue,
                        };
                        for side in ["opening", "closing"] {
                            acc[side] = json!(acc[side].as_i64().unwrap() + shift);
                        }
                    }
                    observe(d, &data, entity, currency);
                }
            }
            save(&d.join(format!("{name}.json")), &data);
        }
        for (command, file) in [
            ("finance", "financing"),
            ("expand", "expansion"),
            ("consolidate", "consolidation"),
        ] {
            report(cli().arg(command).arg(d.join(format!("{file}.json"))), true);
        }
        let r = report(&mut close(d), true);
        let b = &r["consolidation"];
        assert_eq!(b["statements"]["cash"], opening + 170_419_222, "{company}");
        assert_eq!(b["reporting_currency"], currency);
        let expected = d.join("events.json");
        let events: Vec<_> = b["postings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| json!({"type":"cash","posting":p}))
            .collect();
        save(
            &expected,
            &json!({"version":"corpospec.events/v1","book":b["id"],"start":b["start"],"end":b["end"],"events":events}),
        );
        report(
            cli()
                .arg("verify-events")
                .arg(&expected)
                .arg("--policy")
                .arg(d.join("trust.json"))
                .arg("--evidence")
                .arg(d.join("observations.json"))
                .args(["--as-of", "2026-04-02"]),
            true,
        );
        group_programs(d, entity, currency, opening);
        let mut policy = value(&d.join("trust.json"));
        policy["book"] = json!("wrong-book");
        save(&d.join("trust.json"), &policy);
        close(d).assert().failure().stdout("");
    }
}

fn add(amount: &mut Value, delta: i64) {
    *amount = json!(amount.as_i64().unwrap() + delta);
}

// Add the same observed reserve as parent capital in both hypothetical
// groups. Compare the independent controls, then feed the actual export
// into two disposable signers to exercise the wire contract.
fn group_programs(d: &Path, entity: &str, currency: &str, opening: i64) {
    for (cmd, stem, parent, equity) in [
        ("ownership", "ownership", "ridge", "opening-equity"),
        ("adjust", "adjustments", "northstar", "retained"),
    ] {
        let raw = fs::read_to_string(root().join(format!("flows/group-close/{stem}.json")))
            .unwrap()
            .replace(&format!("\"entity/{parent}\""), &format!("\"{entity}\""));
        let raw = if currency == "EUR" {
            raw.replace("\"EUR\"", "\"XXX\"")
                .replace("\"USD\"", "\"EUR\"")
                .replace("\"XXX\"", "\"USD\"")
        } else {
            raw
        };
        let mut program: Value = serde_json::from_str(&raw).unwrap();
        let own = cmd == "ownership";
        let book = if own {
            &mut program
        } else {
            &mut program["book"]
        };
        for row in book["books"][0]["accounts"].as_array_mut().unwrap() {
            let delta = match row["id"].as_str().unwrap() {
                "bank" => opening,
                id if id == equity => -opening,
                _ => continue,
            };
            for side in ["opening", "closing"] {
                add(&mut row[side], delta);
            }
        }
        if own {
            for field in ["cash", "assets", "parent_equity"] {
                add(&mut program["reported"][field], opening);
            }
        } else {
            for row in program["trials"][0]["balances"].as_array_mut().unwrap() {
                let delta = match row["account"].as_str().unwrap() {
                    "bank" => opening,
                    id if id == equity => -opening,
                    _ => continue,
                };
                add(&mut row["amount"], delta);
            }
        }
        let plan = d.join(format!("{stem}.json"));
        let events = d.join(format!("{stem}-events.json"));
        let html = d.join(format!("{stem}.html"));
        save(&plan, &program);
        let r = report(
            cli()
                .arg(cmd)
                .arg(&plan)
                .arg("--events")
                .arg(&events)
                .arg("--html")
                .arg(&html),
            true,
        );
        let view = fs::read_to_string(&html).unwrap();
        assert!(
            view.contains("default-src 'none'")
                && !view.contains("<script")
                && view.contains(entity)
        );
        if own {
            assert_eq!(r["statements"]["cash"], 5800000 + opening);
            assert_eq!(r["statements"]["nci_income"], 154000);
            assert_eq!(r["statements"]["parent_income"], 556000);
            assert!(view.contains("556,000"));
        } else {
            assert_eq!(r["after"]["statements"]["cash"], 660000 + opening);
            assert_eq!(r["after"]["statements"]["net_income"], 14400);
            assert!(view.contains("14,400"));
            let adjusted = d.join("rerun.json");
            save(&adjusted, &r["adjusted"]);
            assert_eq!(
                report(cli().arg("consolidate").arg(&adjusted), true),
                r["after"]
            );
        }
        let inventory = value(&events);
        let rows = inventory["events"].as_array().unwrap();
        assert_eq!(rows.len(), if own { 6 } else { 3 });
        assert!(
            rows.iter()
                .any(|v| v["posting"]["entity"] == entity && v["posting"]["currency"] == currency)
        );
        let entities: std::collections::BTreeSet<_> = rows
            .iter()
            .map(|v| v["posting"]["entity"].as_str().unwrap())
            .collect();
        let mut policy = value(&sample().join("trust.json"));
        for field in ["book", "start", "end"] {
            policy[field] = inventory[field].clone();
        }
        policy["entities"] = json!(entities);
        let mut envelopes = vec![];
        for a in policy["authorities"].as_array_mut().unwrap() {
            let key = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
            let signing = Ed25519KeyPair::from_pkcs8(key.as_ref()).unwrap();
            a["public_key_hex"] = json!(hex(signing.public_key().as_ref()));
            let observations: Vec<_> = rows
                .iter()
                .enumerate()
                .map(|(i, e)| json!({"reference":format!("receipt/{i}"),"event":e}))
                .collect();
            let payload=json!({"version":"corpospec.feed/v1","source":a["id"],"book":inventory["book"],"start":inventory["start"],"end":inventory["end"],"through":inventory["end"],"issued_on":inventory["end"],"sequence":1,"observations":observations}).to_string();
            envelopes.push(json!({"source":a["id"],"signature_hex":hex(signing.sign(payload.as_bytes()).as_ref()),"payload":payload}));
        }
        let trust = d.join("feeds.json");
        let update = d.join("update.json");
        save(&trust, &policy);
        save(
            &update,
            &json!({"version":"corpospec.evidence/v1","envelopes":envelopes}),
        );
        let result = report(
            cli()
                .arg("monitor")
                .arg(&events)
                .arg("--policy")
                .arg(&trust)
                .arg("--initialize")
                .arg("--state")
                .arg(d.join(format!("{stem}.state")))
                .arg("--update")
                .arg(&update)
                .arg("--as-of")
                .arg(inventory["end"].as_str().unwrap()),
            true,
        );
        assert_eq!(result["complete"], true);
        assert_eq!(
            result["reconciliation"]["checks"].as_array().unwrap().len(),
            rows.len()
        );
    }
}

fn monitor(state: &Path, as_of: &str) -> Command {
    let mut c = cli();
    c.arg("monitor")
        .arg(sample().join("creator-events.json"))
        .arg("--policy")
        .arg(root().join("flows/group-close/trust.json"))
        .arg("--state")
        .arg(state)
        .args(["--as-of", as_of]);
    c
}

#[test]
fn checkpoints_survive_restarts_reject_gaps_and_keep_real_holds() {
    let tmp = tempdir().unwrap();
    let state = tmp.path().join("monitor");
    let d = root().join("flows/group-close");
    let start = d.join("initial.json");
    let revised = d.join("revised.json");
    let corrected = d.join("corrected.json");
    let cmd = || monitor(&state, "2026-10-14");
    cmd()
        .arg("--update")
        .arg(&start)
        .assert()
        .failure()
        .stdout("");
    let first = report(cmd().args(["--initialize", "--update"]).arg(&start), true);
    assert_eq!(first["complete"], true);
    let initial = fs::read(&state).unwrap();
    cmd()
        .args(["--initialize", "--update"])
        .arg(&start)
        .assert()
        .failure()
        .stdout("");
    let again = report(cmd().arg("--update").arg(&start), true);
    assert_eq!(again["feeds"][0]["advanced"], false);
    cmd()
        .arg("--update")
        .arg(&corrected)
        .assert()
        .failure()
        .stdout("");
    let mut fake = value(&revised);
    fake["envelopes"][0]["payload"] = json!("sensitive-customer-data");
    let invalid = tmp.path().join("bad");
    save(&invalid, &fake);
    let failure = cmd()
        .arg("--update")
        .arg(&invalid)
        .assert()
        .failure()
        .stdout("");
    assert!(
        !String::from_utf8_lossy(&failure.get_output().stderr).contains("sensitive-customer-data")
    );
    assert_eq!(initial, fs::read(&state).unwrap());
    let held = report(cmd().arg("--update").arg(revised), false);
    assert_eq!(
        held["reconciliation"]["checks"][1]["contradicted_by"],
        json!(["counterparty"])
    );
    cmd()
        .arg("--update")
        .arg(&start)
        .assert()
        .failure()
        .stdout("");
    report(cmd().arg("--tick"), false);
    let recovered = report(cmd().arg("--update").arg(corrected), true);
    assert_eq!(recovered["feeds"][1]["sequence"], 3);
    let stale = report(monitor(&state, "2026-10-22").arg("--tick"), false);
    assert_eq!(stale["feeds"][0]["holds"], json!(["stale"]));
    cmd().arg("--tick").assert().failure().stdout("");
    let mut restored = value(&state);
    restored["latest"][0]["payload"] = json!("invalid");
    save(&state, &restored);
    monitor(&state, "2026-10-22")
        .arg("--tick")
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn stream_emits_a_redacted_result_per_update_and_fails_on_any_hold() {
    let tmp = tempdir().unwrap();
    let state = tmp.path().join("state");
    let lines = ["initial", "revised", "corrected"]
        .map(|name| value(&root().join(format!("flows/group-close/{name}.json"))).to_string())
        .join("\n");
    let cmd = || monitor(&state, "2026-10-14");
    let result = cmd()
        .args(["--format", "json", "--initialize", "--update", "-"])
        .write_stdin(lines)
        .assert()
        .failure();
    let data = std::str::from_utf8(&result.get_output().stdout).unwrap();
    for token in [
        "payload",
        "signature_hex",
        "public_key_hex",
        "settlement/",
        "creator/sponsorships",
    ] {
        assert!(!data.contains(token));
    }
    let passes: Vec<_> = data
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["passed"]
                .as_bool()
                .unwrap()
        })
        .collect();
    assert_eq!(passes, [true, false, true]);
    let committed = fs::read(&state).unwrap();
    for input in [
        "",
        "[]",
        r#"{"version":"corpospec.evidence/v1","envelopes":[],"envelopes":[]}"#,
    ] {
        cmd()
            .args(["--update", "-"])
            .write_stdin(input)
            .assert()
            .failure()
            .stdout("");
        assert_eq!(committed, fs::read(&state).unwrap());
    }
    fs::write(tmp.path().join("state.lock"), "owned").unwrap();
    cmd().arg("--tick").assert().failure().stdout("");
    assert_eq!(committed, fs::read(&state).unwrap());
}

#[test]
fn failed_controls_leave_a_review_but_no_inventory() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    for (cmd, name, pointer) in [
        ("ownership", "ownership", "/reported/parent_income"),
        ("adjust", "adjustments", "/trials/0/balances/0/amount"),
    ] {
        let mut plan = value(&root().join(format!("flows/group-close/{name}.json")));
        add(plan.pointer_mut(pointer).unwrap(), 1);
        let path = d.join("bad.json");
        save(&path, &plan);
        let out = d.join("events.json");
        let html = d.join(format!("{name}.html"));
        report(
            cli()
                .arg(cmd)
                .arg(&path)
                .arg("--events")
                .arg(&out)
                .arg("--html")
                .arg(&html),
            false,
        );
        assert!(!out.exists());
        assert!(fs::read_to_string(html).unwrap().contains(">Hold<"));
    }
}
