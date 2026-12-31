//! Exact arithmetic for decoded legacy decimal records. New account keys
//! add traceability. An unkeyed book cannot establish a reconciliation.
mod asset;
mod cash;
mod schedules;
mod stream_breakdown;
#[cfg(test)]
mod tests;
pub mod trial;

use super::{commerce::decimal, foundation::Record};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use trial::SCALE;

type Check<T = ()> = Result<T, &'static str>;

fn require(ok: bool, message: &'static str) -> Check {
    if ok { Ok(()) } else { Err(message) }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.trim() == k && !k.chars().any(char::is_control)
}
fn active(v: &Value, start: &str, end: &str, date: &str) -> bool {
    text(v, start) <= date && v[end].as_str().is_none_or(|d| date <= d)
}

fn amount(v: &Value) -> Check<i128> {
    // Bound decimal inputs to the integer range shared with the JS clients.
    // Extra significant digits on a float cannot survive all format round trips.
    let bad = "use a finite amount with at most nine decimal places and safe numeric precision";
    let x = decimal(v, SCALE).ok_or(bad)?;
    require(
        x.unsigned_abs() <= 9_007_199_254_740_991_u128 * SCALE as u128,
        bad,
    )?;
    if v.is_f64() {
        let mut digits = x.unsigned_abs();
        while digits != 0 && digits % 10 == 0 {
            digits /= 10;
        }
        require(digits < 1_000_000_000_000_000, bad)?;
    }
    Ok(x)
}
fn add(a: i128, b: i128) -> Check<i128> {
    a.checked_add(b)
        .ok_or("ledger total exceeds supported precision")
}
fn converted(native: i128, rate: i128, reporting: i128) -> Check {
    require(
        rate > 0
            && native
                .checked_mul(rate)
                .is_some_and(|x| Some(x) == reporting.checked_mul(SCALE)),
        "amount times positive FX rate must exactly match the converted amount",
    )
}

struct Index<'a> {
    records: BTreeMap<&'a str, Option<Record<'a>>>,
    journals: Vec<&'a Value>,
    reversals: BTreeMap<&'a str, usize>,
    duplicate_periods: BTreeSet<&'a str>,
    codes: BTreeMap<(&'a str, &'a str), Option<&'a Value>>,
}
impl<'a> Index<'a> {
    fn new(records: &[Record<'a>]) -> Self {
        let mut result = Self {
            records: BTreeMap::new(),
            journals: Vec::new(),
            reversals: BTreeMap::new(),
            duplicate_periods: BTreeSet::new(),
            codes: BTreeMap::new(),
        };
        for &r in records {
            if r.slug == "journal" {
                result.journals.push(r.value);
            }
            if r.slug == "coa" {
                for a in list(r.value, "accounts") {
                    result
                        .codes
                        .entry((text(r.value, "id"), text(a, "code")))
                        .and_modify(|a| *a = None)
                        .or_insert(Some(a));
                }
            }
            let path = r
                .path
                .strip_suffix(".yaml")
                .or_else(|| r.path.strip_suffix(".md"));
            let id = r.value["id"].as_str();
            for key in [path, id.filter(|key| Some(*key) != path)]
                .into_iter()
                .flatten()
            {
                result
                    .records
                    .entry(key)
                    .and_modify(|r| *r = None)
                    .or_insert(Some(r));
            }
        }
        // A second ID for the same period could hide postings from the
        // declared trial range. Parallel charts share a period. Months,
        // quarters and other reporting windows may legitimately overlap.
        let mut periods = BTreeMap::new();
        for r in records.iter().filter(|r| r.slug == "accounting-period") {
            let p = r.value;
            let key = (
                result.canonical(p, "entity"),
                text(p, "kind"),
                text(p, "start"),
                text(p, "end"),
            );
            let id = text(p, "id");
            if let Some(other) = periods.insert(key, id) {
                result.duplicate_periods.extend([id, other]);
            }
        }
        for &j in &result.journals {
            if j["status"] != "draft"
                && !j["reversal_of"].is_null()
                && let Ok(original) = result.target(j, "reversal_of", "journal")
            {
                *result.reversals.entry(text(original, "id")).or_default() += 1;
            }
        }
        result
    }
    fn lookup(&self, key: &str, slug: &str) -> Check<&'a Value> {
        self.records
            .get(key)
            .copied()
            .flatten()
            .filter(|r| r.slug == slug)
            .map(|r| r.value)
            .ok_or("ledger reference must identify one local record of the expected type")
    }
    fn account(&self, chart: &Value, code: &str) -> Check<&'a Value> {
        self.codes
            .get(&(text(chart, "id"), code))
            .copied()
            .flatten()
            .ok_or("account_code must identify one account in the referenced chart")
    }
    fn target(&self, v: &Value, key: &str, slug: &str) -> Check<&'a Value> {
        self.lookup(text(v, key), slug)
    }
    fn canonical<'b>(&self, v: &'b Value, key: &str) -> &'b str
    where
        'a: 'b,
    {
        let raw = text(v, key);
        self.records
            .get(raw)
            .copied()
            .flatten()
            .and_then(|r| r.value["id"].as_str())
            .unwrap_or(raw)
    }
    fn same_entity(&self, v: &Value, other: &Value) -> bool {
        self.canonical(v, "entity") == self.canonical(other, "entity")
    }
    fn period(&self, v: &Value, date: &str) -> Check<&'a Value> {
        let period = self.target(v, "period", "accounting-period")?;
        require(
            self.same_entity(v, period)
                && text(period, "start") <= date
                && date <= text(period, "end"),
            "accounting period must cover the date and belong to this entity",
        )?;
        Ok(period)
    }
    fn chart(&self, v: &Value, line: &Value, date: &str) -> Check<&'a Value> {
        let chart = self.target(line, "account", "coa")?;
        require(
            self.same_entity(v, chart) && active(chart, "effective_from", "effective_to", date),
            "account must reference this entity's chart in effect on the entry date",
        )?;
        Ok(chart)
    }
}

fn period(index: &Index<'_>, v: &Value) -> Check {
    let (start, end) = (text(v, "start"), text(v, "end"));
    require(
        !index.duplicate_periods.contains(text(v, "id")),
        "use one period per entity, kind and date range",
    )?;
    require(start <= end, "accounting period ends before it starts")?;
    if v["status"] == "reopened" {
        require(
            !text(v, "reopened_reason").trim().is_empty(),
            "explain why the period reopened",
        )?;
    }
    if !v["parent_period"].is_null() {
        let p = index.target(v, "parent_period", "accounting-period")?;
        require(
            index.same_entity(p, v)
                && text(p, "start") <= start
                && end <= text(p, "end")
                && (text(p, "start") < start || end < text(p, "end")),
            "parent period must strictly contain this period for the same entity",
        )?;
    }
    for id in list(v, "adjusting_entries") {
        let entry = index.lookup(id.as_str().unwrap_or_default(), "journal")?;
        require(
            index.same_entity(entry, v)
                && index.canonical(entry, "period") == text(v, "id")
                && entry["status"] != "draft",
            "adjusting entries must be posted to this entity and period",
        )?;
    }
    Ok(())
}

fn chart(v: &Value) -> Check {
    require(
        v["effective_to"]
            .as_str()
            .is_none_or(|end| text(v, "effective_from") <= end),
        "chart effective dates are reversed",
    )?;
    let mut parents = BTreeMap::new();
    for a in list(v, "accounts") {
        let code = text(a, "code");
        require(
            valid_key(code) && parents.insert(code, a["parent"].as_str()).is_none(),
            "chart codes must be nonblank and unique",
        )?;
        require(
            a["closed"].as_str().is_none_or(|d| text(a, "opened") <= d),
            "account closes before it opens",
        )?;
        require(
            a["cash_classification"].is_null() || a["account_type"] == "asset",
            "only asset accounts can be classified as cash",
        )?;
        let expected = match text(a, "account_type") {
            "asset" | "expense" | "contra_liability" | "contra_equity" | "contra_income" => "debit",
            "liability" | "equity" | "income" | "contra_asset" | "contra_expense" => "credit",
            "memo" => continue,
            _ => return Err("unknown account type"),
        };
        require(
            a["normal_balance"] == expected,
            "normal balance must match the chart account type",
        )?;
    }
    let mut done = BTreeSet::new();
    for &code in parents.keys() {
        let mut seen = BTreeSet::new();
        let mut cursor = Some(code);
        while let Some(k) = cursor {
            if done.contains(k) {
                break;
            }
            require(seen.insert(k), "chart parent hierarchy contains a cycle")?;
            cursor = *parents
                .get(k)
                .ok_or("chart parent must identify another account in this chart")?;
        }
        done.extend(seen);
    }
    Ok(())
}

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    let mut keys = BTreeSet::new();
    let mut allocated = BTreeMap::new();
    let mut asset_postings = BTreeMap::new();
    let mut streams = stream_breakdown::Streams::new(&index, records);
    for r in records {
        let outcome = match r.slug {
            "financial-model" => streams.check(&index, r.value),
            "coa" => chart(r.value),
            "accounting-period" => period(&index, r.value),
            "journal" => trial::journal(&index, r.value).map(|_| ()),
            "trial-balance" => trial::check(&index, r.value).map(|_| ()),
            "cash-position" => cash::position(&index, r.value),
            "fx-rate-table" => cash::rates(r.value),
            "cash-forecast" => schedules::forecast(&index, r.value),
            "accrual-schedule" => schedules::accrual(&index, r.value, &mut allocated),
            "fixed-asset" => asset::check(&index, r.value, &mut asset_postings),
            "bank-account" => cash::registry(r.value),
            "bank-transaction" => cash::transaction(&index, r.value),
            "cash-account" => cash::account(&index, r.value).and_then(|_| {
                let v = r.value;
                require(
                    v["account_key"].is_null()
                        || keys.insert((index.canonical(v, "registry"), text(v, "account_key"))),
                    "a bank registry key cannot back multiple cash accounts",
                )
            }),
            _ => continue,
        };
        if let Err(message) = outcome {
            errors.push(format!("Layer 4: {}: {message}.", r.path));
        }
    }
}
