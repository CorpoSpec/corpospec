use super::*;
use serde_json::json;
use trial::{SCALE, reconstruct};

struct Books(Vec<(&'static str, Value)>);
impl Books {
    fn new() -> Self {
        let debit =
            json!({"account":"financials/chart-of-accounts","account_code":"1000","debit":0.3});
        let credit =
            json!({"account":"financials/chart-of-accounts","account_code":"2000","credit":0.3});
        let chart = json!({"id":"financials/chart-of-accounts","entity":"entity/company","currency":"USD","effective_from":"2026-01-01",
            "accounts":[
                {"code":"1000","account_type":"asset","normal_balance":"debit","opened":"2026-01-01","status":"active","currency_scope":"any"},
                {"code":"2000","account_type":"liability","normal_balance":"credit","opened":"2026-01-01","status":"active","currency_scope":"any"}]});
        let j = json!({"id":"financials/journal/a","entity":"entity/seller","currency":"USD","status":"posted","source":"opening","effective_date":"2026-01-01",
            "posted_at":"2026-01-02","period":"financials/accounting-periods/jan","lines":[debit, credit]});
        let t = json!({"id":"financials/trial-balances/jan","entity":"entity/company","period":"financials/accounting-periods/jan",
            "derived_from_journal_range":{"first_entry":"financials/journal/start","last_entry":"financials/journal/a"},"as_of":"2026-01-31","generated_at":"2026-02-01",
            "lines":[
                {"account":"financials/chart-of-accounts","account_code":"1000","debit_total":0.3,"credit_total":0,"ending_balance":0.3},
                {"account":"financials/chart-of-accounts","account_code":"2000","debit_total":0,"credit_total":0.3,"ending_balance":-0.3}]});
        Self(vec![
            (
                "entity/company.yaml",
                json!({"id":"entity/seller","functional_currency":"USD"}),
            ),
            (
                "entity/company-other.yaml",
                json!({"id":"entity/other","functional_currency":"USD"}),
            ),
            (
                "financials/accounting-periods/jan.yaml",
                json!({"id":"financials/accounting-periods/jan","entity":"entity/company","start":"2026-01-01",
                "end":"2026-01-31","status":"hard_close","closed_at":"2026-02-01"}),
            ),
            ("financials/chart-of-accounts.yaml", chart),
            ("financials/journal/start.yaml", j),
            ("financials/trial-balances/jan.yaml", t),
        ])
    }
    fn docs(&self) -> Vec<(&str, &Value)> {
        self.0.iter().map(|(p, v)| (*p, v)).collect()
    }
    fn errors(&self) -> Vec<String> {
        let records: Vec<_> = self
            .docs()
            .into_iter()
            .map(|(path, value)| Record {
                path,
                value,
                slug: crate::schemas::schema_for_path(path).unwrap(),
            })
            .collect();
        let mut errors = vec![];
        validate(&records, &mut errors);
        errors
    }
    fn at(&mut self, slug: &str) -> &mut Value {
        &mut self
            .0
            .iter_mut()
            .find(|(path, _)| crate::schemas::schema_for_path(path) == Some(slug))
            .unwrap()
            .1
    }
    fn reject(&self, slug: &str, ptr: &str, change: Value) {
        let mut b = Books(self.0.clone());
        *b.at(slug).pointer_mut(ptr).unwrap() = change;
        assert!(!b.errors().is_empty(), "accepted {slug}{ptr}");
    }
    fn cash(&mut self) {
        self.0.extend([
          ("financials/bank-accounts.yaml",json!({"id":"financials/bank-accounts","entity":"entity/company","accounts":[
            {"key":"bank","type":"operating","currency":"USD","status":"active"},
            {"key":"held","type":"tax-reserve","currency":"EUR","status":"active"}]})),
          ("financials/cash-positions/jan.yaml",json!({"id":"financials/cash-positions/jan","entity":"entity/seller","as_of":"2026-01-31","generated_at":"2026-02-01",
            "reporting_currency":"USD","balances":[
                {"account_ref":"financials/bank-accounts","account_key":"bank","ledger_currency":"USD","ledger_balance":0.1,"reporting_currency":"USD","reporting_balance":0.1,"classification":"operating","fx_rate":1},
                {"account_ref":"financials/bank-accounts","account_key":"held","ledger_currency":"EUR","ledger_balance":0.2,"reporting_currency":"USD","reporting_balance":0.22,"classification":"tax_reserve","fx_rate":1.1}],
            "total_by_currency":[{"currency":"USD","amount":0.1},{"currency":"EUR","amount":0.2}],
            "total_reporting_currency":{"amount":0.32,"currency":"USD"},"restricted_cash_total":{"amount":0.22,"currency":"USD"}}))
        ]);
    }
}

#[test]
fn keyed_range_reconstructs_through_aliases_and_is_order_independent() {
    let mut b = Books::new();
    b.0.reverse();
    let t = b.at("trial-balance").clone();
    assert_eq!(b.errors(), Vec::<String>::new());
    let result = reconstruct(&t, &b.docs()).unwrap().unwrap();
    assert_eq!(result.entries, 1);
    assert_eq!(result.currency, "USD");
    assert!(result.has_opening);
    assert_eq!(result.total.debit, 3 * SCALE / 10);
    assert_eq!(result.accounts["2000"].credit, 3 * SCALE / 10);
}

#[test]
fn reject_tampering_even_when_gross_and_net_still_balance() {
    let mut b = Books::new();
    for (field, change) in [
        ("/lines/0/ending_balance", json!(0.31)),
        ("/lines/0/debit_total", json!(0.31)),
        ("/lines/1/account_code", json!("1000")),
        ("/lines/1/account_code", json!(null)),
        (
            "/derived_from_journal_range/first_entry",
            json!("financials/journal/missing"),
        ),
        ("/as_of", json!("2026-02-03")),
        ("/generated_at", json!("2026-01-01")),
    ] {
        b.reject("trial-balance", field, change);
    }
    let trial = &mut b.at("trial-balance")["lines"];
    trial[0]["debit_total"] = json!(0.4);
    trial[0]["credit_total"] = json!(0.1);
    assert!(!b.errors().is_empty());
}

#[test]
fn other_periods_and_drafts_do_not_substitute_for_posted_entries() {
    let mut b = Books::new();
    let mut j = b.at("journal").clone();
    j["id"] = json!("financials/journal/b");
    j["source"] = json!("manual");
    j["status"] = json!("draft");
    b.0.push(("financials/journal/b.yaml", j));
    assert_eq!(b.errors(), Vec::<String>::new());
    b.0.last_mut().unwrap().1["status"] = json!("posted");
    assert!(!b.errors().is_empty());
    b.at("trial-balance")["derived_from_journal_range"]["last_entry"] =
        json!("financials/journal/b");
    assert!(!b.errors().is_empty());
}

#[test]
fn invalid_leg_scope_period_and_chart_fail_closed() {
    let mut b = Books::new();
    for (slug, field, change) in [
        ("coa", "/accounts/1/code", json!("1000")),
        ("coa", "/accounts/1/normal_balance", json!("debit")),
        ("coa", "/accounts/0/opened", json!("2026-01-02")),
        ("coa", "/entity", json!("entity/other")),
        ("journal", "/currency", json!("EUR")),
        ("journal", "/status", json!("draft")),
        ("journal", "/lines/0/debit", json!(0.300000001)),
        ("journal", "/lines/0/debit", json!(-0.3)),
        ("journal", "/lines/0/account_code", json!("missing")),
        ("journal", "/lines/0/account_code", Value::Null),
        ("journal", "/posted_at", json!("2026-02-02")),
        ("journal", "/effective_date", json!("2025-12-31")),
        ("accounting-period", "/end", json!("2025-12-31")),
        ("accounting-period", "/entity", json!("entity/other")),
    ] {
        b.reject(slug, field, change);
    }
    b.at("journal")["lines"][0]["credit"] = json!(0);
    assert!(!b.errors().is_empty());
}

#[test]
fn legacy_books_are_not_evidence_of_reconstruction() {
    let mut b = Books::new();
    for slug in ["trial-balance", "journal"] {
        for line in b.at(slug)["lines"].as_array_mut().unwrap() {
            line.as_object_mut().unwrap().remove("account_code");
        }
    }
    let t = b.at("trial-balance").clone();
    assert_eq!(b.errors(), Vec::<String>::new());
    assert!(reconstruct(&t, &b.docs()).unwrap().is_none());
    b.reject("journal", "/lines/0/debit", json!(0.301));
}

#[test]
fn foreign_amounts_convert_exactly_and_allow_currency_exchanges() {
    let mut b = Books::new();
    for l in b.at("journal")["lines"].as_array_mut().unwrap() {
        l["original_currency"] = json!("EUR");
        l["original_amount"] = json!(0.25);
        l["fx_rate"] = json!(1.2);
    }
    assert_eq!(b.errors(), Vec::<String>::new());
    let mut exchange = Books(b.0.clone());
    for k in ["original_currency", "original_amount", "fx_rate"] {
        exchange.at("journal")["lines"][1]
            .as_object_mut()
            .unwrap()
            .remove(k);
    }
    assert_eq!(exchange.errors(), Vec::<String>::new());
    b.reject("journal", "/lines/1/original_amount", json!(0.250000001));
    b.reject("journal", "/lines/1/fx_rate", Value::Null);
    b.reject(
        "coa",
        "/accounts/1/currency_scope",
        json!("functional_only"),
    );
}

#[test]
fn cash_checks_expose_currency_account_and_reserve_errors() {
    let mut b = Books::new();
    b.cash();
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("bank-account", "/accounts/0/key", json!("held"));
    for (field, change) in [
        ("/balances/1/account_key", json!("bank")),
        ("/balances/1/account_key", Value::Null),
        ("/balances/0/fx_rate", json!(1.1)),
        ("/balances/1/ledger_balance", json!(0.21)),
        ("/balances/1/fx_rate", json!(1.2)),
        ("/balances/0/reporting_currency", json!("GBP")),
        ("/total_by_currency/1/amount", json!(0.19)),
        ("/total_by_currency/0/currency", json!("EUR")),
        ("/restricted_cash_total/amount", json!(0.2)),
        ("/total_reporting_currency/amount", json!(0.33)),
    ] {
        b.reject("cash-position", field, change);
    }
}

#[test]
fn legacy_precision_limits_and_nano_amounts() {
    assert_eq!(amount(&json!(1e-9)), Ok(1));
    assert_eq!(amount(&json!(-0.29)), Ok(-290_000_000));
    for bad in [
        json!(1e-10),
        json!(1e90),
        json!(0.1 + 0.2),
        json!(9_007_199_254_740_992_u64),
        json!(1_234_567_890_123_456.0),
    ] {
        assert!(amount(&bad).is_err(), "{bad}");
    }
    assert!(add(i128::MAX, 1).is_err());
    assert!(converted(i128::MAX, 2, i128::MAX).is_err());
    let mut b = Books::new();
    let lines = &mut b.at("journal")["lines"];
    lines[0]["debit"] = json!(0.1);
    let mut debit = lines[0].clone();
    debit["debit"] = json!(0.2);
    lines.as_array_mut().unwrap().push(debit);
    assert_eq!(b.errors(), Vec::<String>::new());
}

#[test]
fn full_trial_needs_a_declared_opening_to_verify_ending_balances() {
    let mut b = Books::new();
    b.at("journal")["source"] = json!("manual");
    let t = b.at("trial-balance").clone();
    assert!(!reconstruct(&t, &b.docs()).unwrap().unwrap().has_opening);
    let mut standalone = t;
    standalone["derived_from_journal_range"] = Value::Null;
    assert!(reconstruct(&standalone, &b.docs()).unwrap().is_none());
}

#[test]
fn opening_order_only_uses_known_posting_days() {
    let mut b = march_books();
    let opening = b.at("journal");
    opening["posted_at"] = json!("2026-04-01");
    opening["id"] = json!("financials/journal/2026-03/zz-opening");
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("journal", "/posted_at", json!("2026-04-02"));
}

#[test]
fn a_tied_range_boundary_must_still_identify_a_contributing_journal() {
    let mut b = Books::new();
    let mut next = b.at("journal").clone();
    next["id"] = json!("financials/journal/b");
    b.0.push(("financials/journal/b.yaml", next.clone()));
    next["id"] = json!("financials/journal/c");
    next["status"] = json!("draft");
    b.0.push(("financials/journal/c.yaml", next));
    let trial = b.at("trial-balance");
    trial["derived_from_journal_range"]["first_entry"] = json!("financials/journal/b");
    trial["lines"][0]["debit_total"] = json!(0.6);
    trial["lines"][0]["ending_balance"] = json!(0.6);
    trial["lines"][1]["credit_total"] = json!(0.6);
    trial["lines"][1]["ending_balance"] = json!(-0.6);
    assert_eq!(b.errors(), Vec::<String>::new());
    let field = "/derived_from_journal_range/first_entry";
    b.reject("trial-balance", field, json!("financials/journal/c"));
    b.reject("trial-balance", field, json!("financials/journal/start"));
    // Both endpoints must still cover the appropriate posting dates.
    b.reject("journal", "/posted_at", json!("2026-01-01"));
}

#[test]
fn opening_cannot_be_a_later_posting_or_earned_income() {
    let mut b = Books::new();
    b.reject("coa", "/accounts/1/account_type", json!("income"));
    let mut entry = b.at("journal").clone();
    entry["id"] = json!("financials/journal/b");
    entry["posted_at"] = json!("2026-01-03");
    b.0.push(("financials/journal/b.yaml", entry));
    let trial = b.at("trial-balance");
    trial["derived_from_journal_range"]["last_entry"] = json!("financials/journal/b");
    trial["lines"][0]["debit_total"] = json!(0.6);
    trial["lines"][0]["ending_balance"] = json!(0.6);
    trial["lines"][1]["credit_total"] = json!(0.6);
    trial["lines"][1]["ending_balance"] = json!(-0.6);
    assert_eq!(b.errors(), Vec::<String>::new());
    b.at("journal")["source"] = json!("manual");
    assert!(
        b.errors()
            .iter()
            .any(|e| e.contains("before regular activity"))
    );
}

#[test]
fn cycles_in_periods_or_accounts_cannot_be_hidden_by_aliases() {
    let mut b = Books::new();
    b.at("accounting-period")["parent_period"] = json!("financials/accounting-periods/jan");
    assert!(!b.errors().is_empty());
    let mut b = Books::new();
    let a = &mut b.at("coa")["accounts"];
    a[0]["parent"] = json!("2000");
    a[1]["parent"] = json!("1000");
    assert!(!b.errors().is_empty());
}

#[test]
fn keyed_reversal_must_cancel_the_original_posting_once() {
    let mut b = Books::new();
    b.0.retain(|(path, _)| !path.contains("trial-balances"));
    let original = b.at("journal");
    original["source"] = json!("manual");
    original["status"] = json!("reversed");
    let mut r = original.clone();
    r["id"] = json!("financials/journal/b");
    r["source"] = json!("reversal");
    r["status"] = json!("posted");
    r["reversal_of"] = json!("financials/journal/start");
    r["lines"][0]["account_code"] = json!("2000");
    r["lines"][1]["account_code"] = json!("1000");
    assert!(!b.errors().is_empty());
    b.0.push(("financials/journal/b.yaml", r.clone()));
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("journal", "/lines/0/account_code", json!("2000"));
    r["id"] = json!("financials/journal/c");
    r["reversal_of"] = json!("financials/journal/a");
    b.0.push(("financials/journal/c.yaml", r));
    assert!(!b.errors().is_empty());
}

#[test]
fn cash_account_and_value_date_must_belong_to_the_selected_bank_key() {
    let mut b = Books::new();
    b.cash();
    b.0.extend([
       ("financials/subledger/bank-transactions/one.yaml",json!({"id":"financials/subledger/bank-transactions/one",
         "bank_account":"financials/bank-accounts","account_key":"bank","currency":"USD","value_date":"2026-01-03","booking_date":"2026-01-02"})),
       ("financials/cash-accounts/local.yaml",json!({"id":"financials/cash-accounts/local","entity":"entity/company",
         "registry":"financials/bank-accounts","account_key":"bank","currency":"USD","opened":"2026-01-01"})),
    ]);
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("cash-account", "/account_key", json!("held"));
    b.reject("cash-account", "/registry", Value::Null);
    b.reject("cash-account", "/entity", json!("entity/other"));
    b.reject("bank-transaction", "/account_key", Value::Null);
    b.reject("bank-transaction", "/currency", json!("EUR"));
    b.at("bank-account")["accounts"][0]["opened"] = json!("2026-01-01");
    b.reject("bank-transaction", "/value_date", json!("2025-12-01"));
}

#[test]
fn policy_floor_must_be_in_the_currency_of_the_cash_comparison() {
    let mut b = march_books();
    b.at("cash-position")["minimum_cash_policy_floor"] =
        json!({"currency":"USD","amount":7_500_000});
    // Breaching a cash policy is a legitimate reported state.
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject(
        "cash-position",
        "/minimum_cash_policy_floor/currency",
        json!("EUR"),
    );
}

fn march_books() -> Books {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/acme");
    let docs = [
        "entity/company.yaml",
        "financials/accounting-periods/2026-03.yaml",
        "financials/bank-accounts.yaml",
        "financials/chart-of-accounts.yaml",
        "financials/journal/2026-03/01-opening.yaml",
        "financials/journal/2026-03/02-receipts.yaml",
        "financials/journal/2026-03/03-berlin.yaml",
        "financials/journal/2026-03/04-payments.yaml",
        "financials/journal/2026-03/05-use-tax.yaml",
        "financials/trial-balances/2026-03.yaml",
        "financials/cash-positions/2026-03-31.yaml",
        "financials/cash-forecasts/2026-q2.yaml",
        "financials/accruals/berlin-pilot.yaml",
    ];
    Books(
        docs.iter()
            .map(|&name| {
                let value = crate::yaml::Budget::default()
                    .parse(&std::fs::read(root.join(name)).unwrap())
                    .unwrap();
                (name, value)
            })
            .collect(),
    )
}

#[test]
fn cash_positions_require_a_trial_current_through_their_own_cutoff() {
    let mut b = march_books();
    b.at("trial-balance")["generated_at"] = json!("2026-04-02");
    let mut late =
        b.0.iter()
            .find(|(_, j)| text(j, "id").ends_with("/02-receipts"))
            .unwrap()
            .1
            .clone();
    late["id"] = json!("financials/journal/2026-03/06-late");
    late["posted_at"] = json!("2026-04-03");
    b.0.push(("financials/journal/2026-03/06-late.yaml", late.clone()));
    assert!(b.errors().iter().any(|e| e.contains("cash postings")));
    b.at("cash-position")["journal_entries"]
        .as_array_mut()
        .unwrap()
        .push(late["id"].clone());
    assert!(b.errors().iter().any(|e| e.contains("cash postings")));
    b.at("cash-position")["journal_entries"]
        .as_array_mut()
        .unwrap()
        .pop();
    b.at("cash-position")["generated_at"] = json!("2026-04-02");
    assert_eq!(b.errors(), Vec::<String>::new());
    // A noncash adjustment does not change the evidence for the cash position.
    b.at("cash-position")["generated_at"] = json!("2026-04-03");
    b.0.last_mut().unwrap().1["lines"][0]["account_code"] = json!("1100");
    assert_eq!(b.errors(), Vec::<String>::new());
}

#[test]
fn march_books_match_cash_by_class_and_fail_when_reallocated() {
    let mut b = march_books();
    assert_eq!(b.errors(), Vec::<String>::new());
    let t = b.at("trial-balance").clone();
    let posted = reconstruct(&t, &b.docs()).unwrap().unwrap();
    assert_eq!(posted.entries, 5);
    assert_eq!(posted.total.debit, 9_765_300 * SCALE);
    assert_eq!(posted.accounts["1000"].net(), 6_200_000 * SCALE);
    b.reject(
        "coa",
        "/accounts/0/cash_classification",
        json!("restricted"),
    );
    b.reject(
        "cash-position",
        "/trial_balance",
        json!("financials/missing"),
    );
    b.reject("journal", "/source", json!("manual"));
    b.reject("cash-forecast", "/periods/1/opening_cash", json!(6_940_001));
    b.reject(
        "cash-forecast",
        "/periods/2/inflows/0/amount",
        json!(755_000.01),
    );
    b.reject("cash-forecast", "/periods/2/date", json!("2026-04-30"));
    b.reject("cash-forecast", "/currency", json!("EUR"));
    b.reject("accrual-schedule", "/current_balance", json!(0.01));
    b.reject(
        "accrual-schedule",
        "/release_periods/0/gl_entry",
        json!("financials/journal/2026-03/02-receipts"),
    );
    b.reject(
        "accrual-schedule",
        "/release_periods/0/amount",
        json!(3300.01),
    );
    let mut duplicated = Books(b.0.clone());
    let mut accrual = duplicated.at("accrual-schedule").clone();
    accrual["id"] = json!("financials/accruals/duplicate");
    duplicated
        .0
        .push(("financials/accruals/duplicate.yaml", accrual));
    assert!(
        duplicated
            .errors()
            .iter()
            .any(|e| e.contains("allocations exceed"))
    );
    let cash = b.at("cash-position");
    cash["balances"][0]["ledger_balance"] = json!(4_199_999.99);
    cash["balances"][0]["reporting_balance"] = json!(4_199_999.99);
    cash["balances"][1]["ledger_balance"] = json!(1_100_000.01);
    cash["balances"][1]["reporting_balance"] = json!(1_100_000.01);
    cash["restricted_cash_total"]["amount"] = json!(1_100_000.01);
    assert!(b.errors().iter().any(|e| e.contains("cash classification")));
}

#[test]
fn parallel_books_do_not_mix_postings_with_identical_account_codes() {
    let mut b = Books::new();
    let mut chart = b.at("coa").clone();
    chart["id"] = json!("financials/chart-of-accounts/second");
    let mut other = b.at("journal").clone();
    other["id"] = json!("financials/journal/other");
    for line in other["lines"].as_array_mut().unwrap() {
        line["account"] = chart["id"].clone();
    }
    b.0.push(("financials/chart-of-accounts/second.yaml", chart));
    b.0.push(("financials/journal/other.yaml", other));
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject(
        "journal",
        "/lines/1/account",
        json!("financials/chart-of-accounts/second"),
    );
    b.reject(
        "trial-balance",
        "/lines/0/account",
        json!("financials/chart-of-accounts/second"),
    );
}

#[test]
fn fx_quote_rejects_stale_or_reversed_rates() {
    let mut b = Books::new();
    b.cash();
    b.at("cash-position")["balances"][1]["fx_rate_source"] = json!("financials/fx/rate-tables/eur");
    b.0.push((
        "financials/fx/rate-tables/eur.yaml",
        json!({
            "id":"financials/fx/rate-tables/eur","base_currency":"EUR","quote_basis":"direct",
            "rates":[{"date":"2026-01-01","currency":"USD","rate":1.2,"rate_type":"mid"},
                     {"date":"2026-01-30","currency":"USD","rate":1.1,"rate_type":"mid"},
                     {"date":"2026-02-01","currency":"USD","rate":1.3,"rate_type":"mid"}]
        }),
    ));
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("fx-rate-table", "/rates/1/rate", json!(1.10001));
    b.reject("fx-rate-table", "/rates/1/date", json!("2026-02-01"));
    b.reject("fx-rate-table", "/quote_basis", json!("indirect"));
}

#[test]
fn same_entity_period_cannot_be_duplicated_under_a_second_id() {
    let mut b = Books::new();
    let mut p = b.at("accounting-period").clone();
    p["id"] = json!("financials/accounting-periods/other");
    p["entity"] = json!("entity/seller"); // alias for entity/company
    b.0.push(("financials/accounting-periods/other.yaml", p));
    assert!(!b.errors().is_empty());
    b.0.last_mut().unwrap().1["entity"] = json!("entity/other");
    assert_eq!(b.errors(), Vec::<String>::new());
    let p = &mut b.0.last_mut().unwrap().1;
    p["entity"] = json!("entity/company");
    p["kind"] = json!("quarter");
    p["end"] = json!("2026-03-31");
    assert_eq!(b.errors(), Vec::<String>::new());
}

#[test]
fn memo_balances_cannot_substitute_for_financial_legs() {
    let mut b = Books::new();
    b.0.retain(|(path, _)| !path.contains("trial-balances"));
    b.at("journal")["source"] = json!("manual");
    b.at("coa")["accounts"][1]["account_type"] = json!("memo");
    assert!(!b.errors().is_empty());
    b.at("coa")["accounts"][0]["account_type"] = json!("memo");
    assert_eq!(b.errors(), Vec::<String>::new());
}

#[test]
fn closed_accounts_cannot_carry_balances_beyond_their_close() {
    let mut b = march_books();
    let reserve = &mut b.at("coa")["accounts"][1];
    reserve["status"] = json!("archived");
    reserve["closed"] = json!("2026-04-02");
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("coa", "/accounts/1/closed", json!("2026-03-15"));
}

#[test]
fn fx_quote_uniqueness_and_positivity_apply_to_unconsumed_dates() {
    let mut b = Books::new();
    b.0.push((
        "financials/fx/rate-tables/eur.yaml",
        json!({
            "id":"financials/fx/rate-tables/eur","base_currency":"EUR","quote_basis":"direct",
            "rates":[{"date":"2026-01-01","currency":"USD","rate":1.1,"rate_type":"bid"},
                     {"date":"2026-01-01","currency":"USD","rate":1.2,"rate_type":"ask"}]
        }),
    ));
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("fx-rate-table", "/rates/1/rate_type", json!("bid"));
    b.reject("fx-rate-table", "/rates/0/rate", json!(-1));
    b.reject("fx-rate-table", "/rates/0/currency", json!("EUR"));
}

#[test]
fn a_reversed_release_cannot_support_a_live_accrual() {
    let mut b = march_books();
    let id = "financials/journal/2026-03/03-berlin";
    let mut undo = b.0.iter().find(|(_, v)| v["id"] == id).unwrap().1.clone();
    undo["id"] = json!("financials/journal/2026-03/06-cancel");
    undo["source"] = json!("reversal");
    undo["reversal_of"] = json!(id);
    for line in undo["lines"].as_array_mut().unwrap() {
        let (from, to) = if line["debit"].is_null() {
            ("credit", "debit")
        } else {
            ("debit", "credit")
        };
        line[to] = line.as_object_mut().unwrap().remove(from).unwrap();
    }
    // A later reversal leaves an earlier trial valid. The schedule itself
    // describes the current outstanding amount, without an as-of date.
    undo["posted_at"] = json!("2026-04-04");
    undo["effective_date"] = json!("2026-04-04");
    undo["period"] = json!("financials/accounting-periods/apr");
    b.0.push((
        "financials/accounting-periods/apr.yaml",
        json!({
            "id":"financials/accounting-periods/apr","entity":"entity/acme-corp",
            "start":"2026-04-01","end":"2026-04-30","status":"open"
        }),
    ));
    b.0.push(("financials/journal/2026-03/06-cancel.yaml", undo));
    assert!(!b.errors().is_empty());
    b.at("accrual-schedule")["status"] = json!("reversed");
    assert_eq!(b.errors(), Vec::<String>::new());
    b.reject("accrual-schedule", "/current_balance", json!(-1));
    b.reject("accrual-schedule", "/current_balance", json!(4000));
}

#[test]
fn release_needs_real_account_activity_in_the_scheduled_direction() {
    let mut b = march_books();
    b.reject("accrual-schedule", "/kind", json!("prepaid_expense"));
    b.0.retain(|(path, _)| {
        !path.contains("trial-balances")
            && !path.contains("cash-positions")
            && !path.contains("cash-forecasts")
    });
    let j =
        b.0.iter_mut()
            .find(|(_, v)| v["source"] == "accrual_release")
            .unwrap();
    j.1["lines"][1]["account_code"] = json!("2100");
    assert!(!b.errors().is_empty());
}

#[test]
fn keyed_postings_need_a_cutoff_only_when_the_period_is_hard_closed() {
    let mut b = Books::new();
    b.at("accounting-period")
        .as_object_mut()
        .unwrap()
        .remove("closed_at");
    assert!(!b.errors().is_empty());
    b.at("accounting-period")["status"] = json!("open");
    assert_eq!(b.errors(), Vec::<String>::new());
    b.at("accounting-period")["status"] = json!("hard_close");
    for slug in ["trial-balance", "journal"] {
        for line in b.at(slug)["lines"].as_array_mut().unwrap() {
            line.as_object_mut().unwrap().remove("account_code");
        }
    }
    assert_eq!(b.errors(), Vec::<String>::new());
}

fn opening_evidence(b: &mut Books) -> bool {
    assert_eq!(b.errors(), Vec::<String>::new());
    let trial = b.at("trial-balance").clone();
    reconstruct(&trial, &b.docs()).unwrap().unwrap().has_opening
}

#[test]
fn same_account_offset_reports_activity_only() {
    let mut b = Books::new();
    b.at("journal")["lines"][1]["account_code"] = json!("1000");
    let rows = b.at("trial-balance")["lines"].as_array_mut().unwrap();
    rows.pop();
    rows[0]["credit_total"] = json!(0.3);
    rows[0]["ending_balance"] = json!(0);
    assert!(!opening_evidence(&mut b));
}

#[test]
fn opening_evidence_tracks_only_remaining_balances_at_the_generation_cutoff() {
    let mut b = Books::new();
    // Two batches establish balances on different posting dates.
    let mut extra = b.at("journal").clone();
    extra["id"] = json!("financials/journal/b");
    extra["posted_at"] = json!("2026-01-03");
    b.0.push(("financials/journal/b.yaml", extra));
    let mut cancel = b.at("journal").clone();
    cancel["source"] = json!("reversal");
    cancel["posted_at"] = json!("2026-01-05");
    cancel["id"] = json!("financials/journal/c");
    cancel["reversal_of"] = json!("financials/journal/start");
    cancel["lines"][0]["account_code"] = json!("2000");
    cancel["lines"][1]["account_code"] = json!("1000");
    b.0.push(("financials/journal/c.yaml", cancel.clone()));
    cancel["id"] = json!("financials/journal/d");
    cancel["reversal_of"] = json!("financials/journal/b");
    cancel["posted_at"] = json!("2026-02-01");
    b.0.push(("financials/journal/d.yaml", cancel));
    let t = b.at("trial-balance");
    t["generated_at"] = json!("2026-01-31");
    t["derived_from_journal_range"]["last_entry"] = json!("financials/journal/c");
    t["lines"][0]["debit_total"] = json!(0.6);
    t["lines"][0]["credit_total"] = json!(0.3);
    t["lines"][1]["debit_total"] = json!(0.3);
    t["lines"][1]["credit_total"] = json!(0.6);
    assert!(opening_evidence(&mut b));
    let t = b.at("trial-balance");
    t["generated_at"] = json!("2026-02-01");
    t["derived_from_journal_range"]["last_entry"] = json!("financials/journal/d");
    t["lines"][0]["credit_total"] = json!(0.6);
    t["lines"][1]["debit_total"] = json!(0.6);
    for line in t["lines"].as_array_mut().unwrap() {
        line["ending_balance"] = json!(0);
    }
    assert!(!opening_evidence(&mut b));
}
