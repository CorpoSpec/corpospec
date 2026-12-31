//! Exercise the public command and SDK with real evidence and deliberately
//! contradictory plans. Example data remains read-only in every test.
use assert_cmd::Command;
use corpospec_report::{inventory::Snapshot, measures::Plan};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::tempdir;

fn example(company: &str) -> PathBuf {
    std::env::var_os("CORPOSPEC_EXAMPLES_ROOT")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            PathBuf::from,
        )
        .join(company)
}

fn cli(company: &str, plan: &Path) -> Command {
    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("corpospec"));
    cmd.args(["report", "measures", ".", "--corpospec-dir"])
        .arg(example(company))
        .arg("--plan")
        .arg(plan)
        .args(["--format", "json"]);
    cmd
}

fn area() -> Value {
    json!({
        "version":"corpospec.measures/v1","title":"Measure restored area",
        "entity":"entity/fieldwork","start":"2026-01-01","end":"2026-03-31","as_of":"2026-04-07",
        "inputs":[
            {"id":"actual","label":"Planted","source":{"kind":"field",
                "schema":"impact-observation","record":"sustainability/observations/planted-area","pointer":"/value"}},
            {"id":"target","label":"Required","source":{"kind":"assumption","units":7,"scale":0,"unit":"acre"}}
        ],"steps":[],
        "checks":[{"label":"Planting","left":"actual","right":"target","comparison":"at_least"}]
    })
}

fn decode(input: &Value) -> Plan {
    Plan::decode(&serde_json::to_vec(input).unwrap()).unwrap()
}

fn invalid(snapshot: &Snapshot, input: &Value, message: &str) {
    let error = decode(input).evaluate(snapshot).unwrap_err();
    assert!(format!("{error:#}").contains(message), "{error:#}");
}

#[test]
fn tui_requires_an_explicit_valid_plan_before_entering_raw_terminal_mode() {
    let exe = assert_cmd::cargo::cargo_bin!("corpospec");
    let help = Command::new(exe).args(["tui", "--help"]).assert().success();
    assert!(String::from_utf8_lossy(&help.get_output().stdout).contains("--measure-plan"));
    let dir = tempdir().unwrap();
    let file = dir.path().join("bad.json");
    fs::write(&file, "invalid secret-marker\x1b[2J").unwrap();
    let failed = Command::new(exe)
        .arg("tui")
        .arg(example("fieldwork"))
        .arg("--measure-plan")
        .arg(&file)
        .assert()
        .failure();
    let output = failed.get_output();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("Measures unavailable") && !error.contains("secret-marker"),
        "{error}"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn command_preserves_the_variance_on_failure_and_never_replaces_an_existing_file() {
    let tmp = tempdir().unwrap();
    let input = tmp.path().join("input.json");
    let html = tmp.path().join("report.html");
    let mut plan = area();
    plan["title"] = json!("Plot </script><script>hidden</script> & target");
    fs::write(&input, serde_json::to_vec(&plan).unwrap()).unwrap();
    let result = cli("fieldwork", &input)
        .args(["--check", "--html"])
        .arg(&html)
        .assert()
        .failure();
    let report: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert_eq!(report["passed"], false);
    assert_eq!(report["checks"][0]["difference"], "-1");
    assert_eq!(report["values"][0]["value"], "6");
    assert_eq!(report["values"][1]["kind"], "assumption");
    let page = fs::read_to_string(&html).unwrap();
    assert!(!page.contains("</script><script>hidden"));
    assert!(page.contains(r"\u003c/script\u003e"));
    assert!(!page.contains("evidence/survey/signed-south-map"));
    let unchecked = cli("fieldwork", &input).assert().success();
    assert_eq!(unchecked.get_output().stdout, result.get_output().stdout);
    fs::write(&html, "existing").unwrap();
    cli("fieldwork", &input)
        .arg("--html")
        .arg(&html)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&html).unwrap(), "existing");
}

#[test]
fn ambiguous_plan_shapes_and_duplicate_keys_do_not_reach_evidence_lookup() {
    let text = area().to_string();
    for (from, to) in [
        (r#""title":"#, r#""title":"duplicate","title":"#),
        (r#""kind":"field""#, r#""kind":"field","kind":"field""#),
        (
            r#""pointer":"/value""#,
            r#""pointer":"/target/value","pointer":"/value""#,
        ),
        (
            r#""kind":"field""#,
            r#""kind":"field","unit":null,"unit":"acre""#,
        ),
        (
            r#""kind":"field""#,
            r#""kind":"field","execute":"not-an-option""#,
        ),
        (r#""scale":0"#, r#""scale":10"#),
        ("corpospec.measures/v1", "corpospec.measures/v2"),
    ] {
        assert!(text.contains(from));
        assert!(
            Plan::decode(text.replace(from, to).as_bytes()).is_err(),
            "{to}"
        );
    }
    let mut too_big = text;
    too_big.push_str(&" ".repeat(1024 * 1024));
    assert!(Plan::decode(too_big.as_bytes()).is_err());
    let mut data = area();
    data["inputs"][1]["source"] = json!(["assumption", 7, 0, "acre"]);
    assert!(Plan::decode(&serde_json::to_vec(&data).unwrap()).is_err());
    let dir = tempdir().unwrap();
    let file = dir.path().join("invalid.json");
    let out = dir.path().join("bad.html");
    fs::write(&file, b"{\"private-marker\":true}").unwrap();
    let run = cli("fieldwork", &file)
        .arg("--html")
        .arg(&out)
        .assert()
        .failure();
    assert!(run.get_output().stdout.is_empty());
    assert!(!String::from_utf8_lossy(&run.get_output().stderr).contains("private-marker"));
    assert!(!out.exists());
}

#[test]
fn a_missing_unregistered_or_incompatible_reading_cannot_pass_as_zero() {
    let snapshot = Snapshot::load(&example("fieldwork")).unwrap();
    for (path, bad, reason) in [
        ("/inputs/0/id", "bad--id", "lowercase IDs"),
        ("/inputs/1/id", "actual", "Duplicate input"),
        ("/start", "0000-01-01", "calendar date"),
        ("/as_of", "2026-03-01", "measurement interval"),
        ("/inputs/0/source/record", "remote:other", "bounded local"),
        (
            "/inputs/0/source/schema",
            "metric-observation",
            "Source type",
        ),
        (
            "/inputs/0/source/pointer",
            "/custom/value",
            "registered fields",
        ),
        ("/inputs/0/source/pointer", "/baseline", "Missing field"),
        (
            "/inputs/0/source/pointer",
            "/value/units",
            "Unsupported scalar",
        ),
        (
            "/inputs/0/source/pointer",
            "/value/scale",
            "Unsupported scalar",
        ),
        ("/inputs/1/source/unit", "kg", "Incompatible comparison"),
        ("/checks/0/left", "target", "depend on recorded"),
        ("/checks/0/right", "actual", "distinct evidence"),
    ] {
        let mut plan = area();
        *plan.pointer_mut(path).unwrap() = json!(bad);
        invalid(&snapshot, &plan, reason);
    }
    let mut plan = area();
    plan["inputs"][1]["source"] = plan["inputs"][0]["source"].clone();
    invalid(&snapshot, &plan, "already bound");
}

#[test]
fn cyclic_unused_and_self_cancelling_recipes_do_not_prove_a_measurement() {
    let snapshot = Snapshot::load(&example("fieldwork")).unwrap();
    let mut plan = area();
    plan["steps"] =
        json!([{"id":"net","label":"Net","op":"subtract","left":"actual","right":"net"}]);
    invalid(&snapshot, &plan, "earlier value");
    plan["steps"][0]["right"] = json!("target");
    invalid(&snapshot, &plan, "unused inputs");
    plan["checks"][0]["left"] = json!("net");
    plan["steps"][0]["right"] = json!("actual");
    invalid(&snapshot, &plan, "distinct evidence");
    plan["steps"][0]["op"] = json!("divide");
    invalid(&snapshot, &plan, "distinct evidence");
    plan["inputs"].as_array_mut().unwrap().push(json!({
        "id":"nothing","label":"No output","source":{"kind":"assumption","units":0,"scale":0,"unit":"1"}
    }));
    plan["steps"][0]["right"] = json!("nothing");
    plan["steps"][0]["op"] = json!("multiply");
    invalid(&snapshot, &plan, "zero assumption");
}

#[test]
fn foreign_amounts_belong_to_their_own_row_and_currency() {
    let snapshot = Snapshot::load(&example("acme")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/acme-corp");
    plan["start"] = json!("2026-03-01");
    plan["inputs"][0]["source"] = json!({
        "kind":"field","schema":"journal","record":"financials/journal/2026-03/03-berlin",
        "pointer":"/lines/1/original_amount","currency":"/lines/1/original_currency",
        "during":"/effective_date"
    });
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":3000,"scale":0,"unit":"EUR"});
    plan["checks"][0]["comparison"] = json!("equals");
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    for code in ["/currency", "/lines/0/original_currency"] {
        plan["inputs"][0]["source"]["currency"] = json!(code);
        invalid(&snapshot, &plan, "declared currency");
    }
    plan["inputs"][0]["source"]["pointer"] = json!("/lines/01/original_amount");
    invalid(&snapshot, &plan, "canonical numeric array index");
    plan["entity"] = json!("entity/acme-eu-gmbh");
    plan["start"] = json!("2026-07-01");
    plan["end"] = plan["start"].clone();
    plan["as_of"] = plan["start"].clone();
    plan["inputs"][0]["source"] = json!({
        "kind":"field","schema":"cash-position","record":"financials/cash-positions/berlin-2026-07-01",
        "pointer":"/balances/0/ledger_balance","currency":"/balances/0/reporting_currency"
    });
    invalid(&snapshot, &plan, "declared currency");
    plan["inputs"][0]["source"]["currency"] = json!("/balances/0/ledger_currency");
    plan["inputs"][1]["source"]["units"] = json!(100000);
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
}

#[test]
fn a_seat_is_not_a_currency_and_a_total_is_not_a_count() {
    let snapshot = Snapshot::load(&example("swim")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/company");
    plan["inputs"][0]["source"] = json!({
        "kind":"field","schema":"invoice-issued",
        "record":"financials/subledger/invoices-issued/spring-guardian-17",
        "pointer":"/lines/0/quantity","unit":"place"
    });
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":1,"scale":0,"unit":"place"});
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    let mut altered = plan.clone();
    let source = &mut altered["inputs"][0]["source"];
    source.as_object_mut().unwrap().remove("unit");
    source["currency"] = json!("/currency");
    altered["inputs"][1]["source"]["unit"] = json!("EUR");
    invalid(&snapshot, &altered, "non-monetary unit");
    plan["inputs"][0]["source"]["pointer"] = json!("/total_gross");
    invalid(&snapshot, &plan, "declared currency");
}

#[test]
fn review_cutoff_is_independent_of_the_effective_date() {
    let snapshot = Snapshot::load(&example("acme")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/acme-corp");
    plan["as_of"] = json!("2026-03-31");
    plan["inputs"][0]["source"] = json!({
        "kind":"field","schema":"journal","record":"financials/journal/2026-03/03-berlin",
        "pointer":"/lines/1/credit","currency":"/currency","during":"/effective_date"
    });
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":3300,"scale":0,"unit":"USD"});
    invalid(&snapshot, &plan, "predates");
    plan["as_of"] = json!("2026-04-01");
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    plan["entity"] = json!("entity/acme-eu-gmbh");
    invalid(&snapshot, &plan, "another entity");
}

#[test]
fn an_omitted_date_selector_cannot_admit_future_earned_revenue() {
    let snapshot = Snapshot::load(&example("creator-acme")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/creator-acme");
    plan["inputs"][0]["source"] = json!({
        "kind":"field","schema":"revenue-stream","record":"creator/revenue-streams/course-revenue",
        "pointer":"/monthly_amounts/8/amount","company_scope":true
    });
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":61250,"scale":0,"unit":"USD"});
    assert!(decode(&plan).evaluate(&snapshot).is_err());
    plan["start"] = json!("2026-10-01");
    plan["end"] = json!("2026-10-31");
    plan["as_of"] = plan["end"].clone();
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    plan["inputs"][0]["source"]["during"] = json!("/monthly_amounts/7/month");
    invalid(&snapshot, &plan, "same source row");
    plan["inputs"][0]["source"]["company_scope"] = json!(false);
    invalid(&snapshot, &plan, "company_scope");
}

#[test]
fn acquisition_and_retention_have_different_observation_dates() {
    let snapshot = Snapshot::load(&example("acme")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/acme-corp");
    plan["start"] = json!("2025-08-01");
    plan["end"] = json!("2025-08-31");
    plan["inputs"][0]["source"] = json!({"kind":"field", "schema":"cohort",
        "record":"metrics/cohorts/early-adopters","pointer":"/size","unit":"count","company_scope":true});
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":126,"scale":0,"unit":"count"});
    invalid(&snapshot, &plan, "acquired after");
    plan["end"] = json!("2025-09-30");
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    plan["inputs"][0]["source"]["pointer"] = json!("/retention/6/retained");
    invalid(&snapshot, &plan, "cohort observation");
    plan["end"] = json!("2026-03-15");
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
}

#[test]
fn a_condition_cannot_borrow_a_milestone_or_payment_from_the_future() {
    let mut plan = area();
    plan["entity"] = json!("entity/studio");
    plan["end"] = json!("2026-01-31");
    plan["as_of"] = plan["end"].clone();
    plan["inputs"][0]["source"] = json!({"kind":"field","schema":"roadmap-initiative",
        "record":"product/roadmap/mill-house","pointer":"/budget_amount","currency":"/budget_currency",
        "require":[{"pointer":"/milestones/1/status","equals":"achieved"}]});
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":18500,"scale":0,"unit":"USD"});
    let studio = Snapshot::load(&example("studio")).unwrap();
    invalid(&studio, &plan, "predates");
    plan["as_of"] = json!("2026-03-24");
    assert!(decode(&plan).evaluate(&studio).unwrap().passed);

    plan["entity"] = json!("entity/creator-acme");
    plan["end"] = json!("2026-09-30");
    plan["as_of"] = plan["end"].clone();
    plan["inputs"][0]["source"] = json!({"kind":"field","schema":"invoice-issued",
        "record":"financials/subledger/invoices-issued/pipelineco-q3","pointer":"/total_gross",
        "currency":"/currency","require":[{"pointer":"/status","equals":"paid"}]});
    let creator = Snapshot::load(&example("creator-acme")).unwrap();
    invalid(&creator, &plan, "predates");
    plan["as_of"] = json!("2026-10-12");
    assert!(decode(&plan).evaluate(&creator).unwrap().passed);
}

#[test]
fn a_ledger_balance_cannot_independently_confirm_its_own_opening_movement() {
    let snapshot = Snapshot::load(&example("forge")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/company");
    for key in ["start", "end", "as_of"] {
        plan[key] = json!("2026-05-01");
    }
    plan["inputs"][0]["source"] = json!({"kind":"field","schema":"stock-movement",
        "record":"operations/stock-movements/opening","pointer":"/quantity"});
    plan["inputs"][1]["source"] = json!({"kind":"stock","item":"product/revisions/wr80",
        "location":"operations/locations/dispatch","lot":"WR-0418"});
    invalid(&snapshot, &plan, "distinct evidence");
    plan["inputs"].as_array_mut().unwrap().reverse();
    invalid(&snapshot, &plan, "distinct evidence");
}

#[test]
fn a_flat_bag_price_cannot_be_read_as_the_price_per_kilogram() {
    let snapshot = Snapshot::load(&example("roastery")).unwrap();
    let mut plan = area();
    plan["entity"] = json!("entity/company");
    plan["start"] = json!("2026-09-01");
    plan["end"] = json!("2026-09-30");
    plan["as_of"] = json!("2026-10-05");
    plan["inputs"][0]["source"] = json!({"kind":"field","schema":"pricing-plan",
        "record":"commercial/plans/pier-retail","pointer":"/base_price_per_period",
        "currency":"/currency","per":"kg"});
    plan["inputs"][1]["source"] = json!({"kind":"assumption","units":16,"scale":0,"unit":"USD"});
    invalid(&snapshot, &plan, "plan denominator");
    plan["inputs"][0]["source"]["per"] = json!("count");
    plan["inputs"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"bags","label":"One bag",
        "source":{"kind":"assumption","units":1,"scale":0,"unit":"count"}}));
    plan["steps"] = json!([{"id":"total","label":"One bag sale","op":"multiply","left":"actual","right":"bags"}]);
    plan["checks"][0]["left"] = json!("total");
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
}

#[test]
fn closing_stock_and_its_own_return_postings_are_the_same_evidence() {
    let snapshot = Snapshot::load(&example("forge")).unwrap();
    let mut plan = json!({
        "version":"corpospec.measures/v1","title":"Return custody",
        "entity":"entity/company","start":"2026-05-01","end":"2026-06-12","as_of":"2026-06-12",
        "inputs":[
            {"id":"physical","label":"Physical stock","source":{"kind":"stock",
                "item":"product/revisions/m42","location":"operations/locations/dispatch","lot":"FF-0507"}},
            {"id":"transfer","label":"Moved to dispatch","source":{"kind":"field",
                "schema":"stock-movement","record":"operations/stock-movements/transfer","pointer":"/quantity"}},
            {"id":"shipment","label":"Dispatched","source":{"kind":"field",
                "schema":"stock-movement","record":"operations/stock-movements/sleeves","pointer":"/quantity"}},
            {"id":"receipt","label":"Received on hold","source":{"kind":"field",
                "schema":"customer-return","record":"operations/returns/cedar-bend","pointer":"/events/0/quantity"}},
            {"id":"scrap","label":"Scrapped","source":{"kind":"field",
                "schema":"customer-return","record":"operations/returns/cedar-bend","pointer":"/events/2/quantity"}}
        ],
        "steps":[
            {"id":"may","label":"After delivery","op":"subtract","left":"transfer","right":"shipment"},
            {"id":"onsite","label":"After receipt","op":"add","left":"may","right":"receipt"},
            {"id":"after","label":"After inspection","op":"subtract","left":"onsite","right":"scrap"}
        ],
        "checks":[{"label":"Stock","left":"after","right":"physical","comparison":"equals"}]
    });
    invalid(&snapshot, &plan, "distinct evidence");
    plan["inputs"].as_array_mut().unwrap().reverse();
    invalid(&snapshot, &plan, "distinct evidence");
    plan["inputs"][4]["source"] = json!({"kind":"assumption","units":40,"scale":0,"unit":"piece"});
    assert!(decode(&plan).evaluate(&snapshot).unwrap().passed);
    plan["end"] = json!("2026-06-11");
    invalid(&snapshot, &plan, "falls outside");
}
